// M0-EXP-003 (throwaway): a wgpu-rendered 4K viewer inside a Qt 6 Quick window.
//
// The Rust renderer (renderer/) draws 3840x2160 RGBA16F frames with wgpu on
// Metal. ViewerItem hands each finished frame's MTLTexture to the Qt Quick scene
// graph with QNativeInterface::QSGMetalTexture::fromNative: no copy, same
// MTLDevice. A QML overlay is composited on top, as real panels will be.
//
// The app measures itself and exits:
//   steady  12 s at a large window size
//   resize   8 s of continuous programmatic resizing
//   grabs   captured window images, decoded independently of the frame log
// Results go to out/results.md and out/*.png.

#import <Metal/Metal.h>

#include <QtCore/QElapsedTimer>
#include <QtCore/QFile>
#include <QtCore/QTimer>
#include <QtCore/QDir>
#include <QtGui/QGuiApplication>
#include <QtGui/QScreen>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/qqml.h>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QSGSimpleTextureNode>
#include <QtQuick/QSGRendererInterface>
#include <QtQuick/qsgtexture_platform.h>

#include <algorithm>
#include <atomic>
#include <cmath>
#include <map>
#include <mutex>
#include <vector>

extern "C" {
struct RwViewer;
struct RwFrame { void *texture; uint64_t frame; uint64_t submitted; uint64_t completed; };
struct RwInfo { void *device; uint32_t width; uint32_t height; };
RwViewer *rw_viewer_new();
RwInfo rw_viewer_info(RwViewer *);
RwFrame rw_viewer_frame(RwViewer *);
double rw_viewer_mean_call_us(RwViewer *);
}

struct Sample {
    qint64 t_ns;      // frameSwapped time
    uint64_t frame;   // wgpu frame number shown in that Qt frame
    int phase;        // 0 warmup, 1 steady, 2 resize, 3 grabs
    int w, h;         // item size in device pixels
};

static std::mutex g_mutex;
static std::vector<Sample> g_samples;
static QElapsedTimer g_clock;
static std::atomic<int> g_phase{0};
static std::atomic<uint64_t> g_shown{UINT64_MAX};
static std::atomic<bool> g_same_device{false};
static std::atomic<double> g_call_us{0};

class ViewerItem : public QQuickItem {
    Q_OBJECT
public:
    ViewerItem() { setFlag(ItemHasContents, true); }

protected:
    QSGNode *updatePaintNode(QSGNode *old, UpdatePaintNodeData *) override {
        // Render thread, GUI thread blocked.
        if (!m_viewer) {
            m_viewer = rw_viewer_new();
            RwInfo info = rw_viewer_info(m_viewer);
            void *qtDevice = window()->rendererInterface()->getResource(
                window(), QSGRendererInterface::DeviceResource);
            // Compare as raw pointers (no retain): Qt documents the Metal DeviceResource as
            // the MTLDevice; accept either the handle itself or a pointer to it.
            void *direct = qtDevice;
            void *indirect = qtDevice ? *reinterpret_cast<void **>(qtDevice) : nullptr;
            g_same_device = (direct == info.device) || (indirect == info.device);
            id<MTLDevice> rw = (__bridge id<MTLDevice>)info.device;
            qInfo("Qt DeviceResource %p (-> %p), wgpu MTLDevice %p '%s': %s", direct, indirect, info.device,
                  [[rw name] UTF8String], g_same_device ? "same object" : "DIFFERENT");
            if (!g_same_device)
                qFatal("devices differ: this experiment needs the IOSurface sharing fallback");
        }
        RwFrame f = rw_viewer_frame(m_viewer);
        g_call_us = rw_viewer_mean_call_us(m_viewer);
        auto *node = static_cast<QSGSimpleTextureNode *>(old);
        if (!f.texture) {
            delete node;
            return nullptr;
        }
        if (!node) {
            node = new QSGSimpleTextureNode;
            node->setOwnsTexture(false);
            node->setFiltering(QSGTexture::Linear);
        }
        QSGTexture *&tex = m_textures[f.texture];
        if (!tex) {
            tex = QNativeInterface::QSGMetalTexture::fromNative(
                (__bridge id<MTLTexture>)f.texture, window(), QSize(3840, 2160));
        }
        node->setTexture(tex);
        node->setRect(boundingRect());
        node->markDirty(QSGNode::DirtyMaterial);
        g_shown = f.frame;
        return node;
    }

private:
    RwViewer *m_viewer = nullptr;
    std::map<void *, QSGTexture *> m_textures;
};

static double percentile(std::vector<double> v, double p) {
    if (v.empty()) return 0;
    std::sort(v.begin(), v.end());
    return v[std::min(v.size() - 1, size_t(p * (v.size() - 1) + 0.5))];
}

struct PhaseStats {
    int frames = 0;
    double seconds = 0, fps = 0, p50 = 0, p99 = 0, max = 0;
    int long1_5 = 0;   // intervals > 1.5x the display's refresh interval
    int long2_5 = 0;   // intervals > 2.5x (at least two refreshes missed)
    int repeats = 0;   // Qt frames that showed the same wgpu frame as the previous one
    int skips = 0;     // wgpu frames finished but never shown
};

static PhaseStats stats(const std::vector<Sample> &s, int phase, double refresh_ms) {
    PhaseStats r;
    std::vector<double> iv;
    const Sample *prev = nullptr;
    for (const auto &x : s) {
        if (x.phase != phase) { prev = nullptr; continue; }
        if (prev) {
            double d = (x.t_ns - prev->t_ns) / 1e6;
            iv.push_back(d);
            if (d > 1.5 * refresh_ms) r.long1_5++;
            if (d > 2.5 * refresh_ms) r.long2_5++;
            if (x.frame == prev->frame) r.repeats++;
            else if (x.frame > prev->frame + 1) r.skips += int(x.frame - prev->frame - 1);
            r.seconds += d / 1e3;
        }
        prev = &x;
        r.frames++;
    }
    r.fps = r.seconds > 0 ? (r.frames - 1) / r.seconds : 0;
    r.p50 = percentile(iv, 0.5);
    r.p99 = percentile(iv, 0.99);
    r.max = iv.empty() ? 0 : *std::max_element(iv.begin(), iv.end());
    return r;
}

/// Reads the 24-bit frame number from the top row of a captured image.
static int64_t decodeFrame(const QImage &img) {
    int64_t n = 0;
    for (int bit = 0; bit < 24; ++bit) {
        // Block centre in source-texture coordinates, scaled to the image.
        int x = int((bit * 160 + 90) / 3840.0 * img.width());
        int y = int(40 / 2160.0 * img.height());
        QColor c = img.pixelColor(x, y);
        bool red = c.redF() > 0.8 && c.greenF() < 0.2;
        if (red) return -1;  // landed on a separator: scaling broke the layout
        if (c.lightnessF() > 0.5) n |= (int64_t(1) << bit);
    }
    return n;
}

int main(int argc, char **argv) {
    QQuickWindow::setGraphicsApi(QSGRendererInterface::Metal);
    QGuiApplication app(argc, argv);
    qmlRegisterType<ViewerItem>("Reelwright", 1, 0, "Viewer");

    QQmlApplicationEngine engine;
    engine.loadData(R"(
import QtQuick
import Reelwright
Window {
    id: win
    visible: true
    color: "black"
    title: "Reelwright M0-EXP-003"
    property string status: ""
    Viewer { anchors.fill: parent }
    Rectangle {
        anchors { left: parent.left; bottom: parent.bottom; margins: 16 }
        width: label.implicitWidth + 24; height: label.implicitHeight + 16
        radius: 6; color: "#c0000000"
        Text { id: label; anchors.centerIn: parent; color: "white"; font.pixelSize: 18; text: win.status }
    }
}
)");
    auto *win = qobject_cast<QQuickWindow *>(engine.rootObjects().value(0));
    if (!win) qFatal("no window");

    QScreen *screen = win->screen();
    const QRect avail = screen->availableGeometry();
    const QSize big(int(avail.width() * 0.96), int(avail.height() * 0.92));
    const double dpr = screen->devicePixelRatio();
    const double refresh = screen->refreshRate();
    const double refresh_ms = 1000.0 / refresh;
    win->setGeometry(QRect(avail.topLeft() + QPoint(avail.width() * 0.02, avail.height() * 0.04), big));
    win->requestActivate();

    g_clock.start();
    QObject::connect(win, &QQuickWindow::frameSwapped, win, [win] {
        // Render thread.
        std::lock_guard<std::mutex> lock(g_mutex);
        QSize px = win->size() * win->effectiveDevicePixelRatio();
        g_samples.push_back({g_clock.nsecsElapsed(), g_shown.load(), g_phase.load(), px.width(), px.height()});
    }, Qt::DirectConnection);
    // Keep rendering continuously: every swap schedules the next frame.
    QObject::connect(win, &QQuickWindow::frameSwapped, win, [win] { win->update(); }, Qt::QueuedConnection);
    QObject::connect(win, &QQuickWindow::frameSwapped, win, [] {}, Qt::QueuedConnection);
    // The Viewer item must be re-rendered each frame, not just the window.
    auto *viewer = win->contentItem()->childItems().value(0);
    QObject::connect(win, &QQuickWindow::frameSwapped, viewer, [viewer] { viewer->update(); }, Qt::QueuedConnection);

    QDir().mkpath("out");
    std::vector<QString> grabs;
    std::vector<QString> grabNotes;
    int grabFailures = 0;

    // Status overlay.
    auto *statusTimer = new QTimer(&app);
    QObject::connect(statusTimer, &QTimer::timeout, [win] {
        static size_t last = 0;
        static qint64 lastT = 0;
        size_t n; qint64 t;
        { std::lock_guard<std::mutex> lock(g_mutex); n = g_samples.size(); t = g_clock.nsecsElapsed(); }
        double fps = lastT ? (n - last) / ((t - lastT) / 1e9) : 0;
        last = n; lastT = t;
        QSize px = win->size() * win->effectiveDevicePixelRatio();
        const char *phase[] = {"warm-up", "steady", "resize", "captures"};
        win->setProperty("status", QString("phase %1 | %2 fps | window %3x%4 px | wgpu frame %5 | 4K source 3840x2160")
            .arg(phase[std::min(3, g_phase.load())]).arg(fps, 0, 'f', 1).arg(px.width()).arg(px.height()).arg(g_shown.load()));
    });
    statusTimer->start(500);

    // Resize driver: smooth continuous resizing between 45% and 100% of the big size.
    auto *resizeTimer = new QTimer(&app);
    resizeTimer->setTimerType(Qt::PreciseTimer);
    QElapsedTimer resizeClock;
    QObject::connect(resizeTimer, &QTimer::timeout, [&] {
        double t = resizeClock.elapsed() / 1000.0;
        double k = 0.725 + 0.275 * std::cos(t * 2 * M_PI / 2.0);  // 2 s period
        win->resize(int(big.width() * k), int(big.height() * (0.45 + 0.55 * (0.5 + 0.5 * std::cos(t * 2 * M_PI / 3.0)))));
    });

    auto finish = [&] {
        std::vector<Sample> s;
        { std::lock_guard<std::mutex> lock(g_mutex); s = g_samples; }
        PhaseStats st = stats(s, 1, refresh_ms), rs = stats(s, 2, refresh_ms);
        int sw = 0, sh = 0;
        for (auto &x : s) if (x.phase == 1) { sw = x.w; sh = x.h; break; }
        QString md;
        QTextStream o(&md);
        o << "# M0-EXP-003 measurements\n\n";
        o << "- Qt " << qVersion() << ", Metal, render loop: " << (qEnvironmentVariable("QSG_RENDER_LOOP").isEmpty() ? "default" : qEnvironmentVariable("QSG_RENDER_LOOP")) << "\n";
        o << "- Screen: " << screen->name() << ", " << screen->size().width() * dpr << "x" << screen->size().height() * dpr
          << " px, DPR " << dpr << ", refresh " << refresh << " Hz\n";
        o << "- Same MTLDevice for Qt and wgpu: " << (g_same_device ? "yes" : "no") << "\n";
        o << "- Source frames: 3840x2160 RGBA16F rendered by wgpu each frame\n";
        o << "- Mean CPU time in rw_viewer_frame: " << QString::number(g_call_us.load(), 'f', 1) << " us\n\n";
        o << "| Phase | Item size (px) | Qt frames | Seconds | Frames/s | Median interval ms | p99 ms | Max ms | > 1.5 refresh | > 2.5 refresh | Repeated wgpu frames | Skipped wgpu frames |\n";
        o << "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n";
        auto row = [&](const char *name, const PhaseStats &p, QString size) {
            o << "| " << name << " | " << size << " | " << p.frames << " | " << QString::number(p.seconds, 'f', 2) << " | "
              << QString::number(p.fps, 'f', 1) << " | " << QString::number(p.p50, 'f', 2) << " | " << QString::number(p.p99, 'f', 2)
              << " | " << QString::number(p.max, 'f', 2) << " | " << p.long1_5 << " | " << p.long2_5 << " | " << p.repeats << " | " << p.skips << " |\n";
        };
        row("steady", st, QString("%1x%2").arg(sw).arg(sh));
        row("resize", rs, "varying");
        o << "\n## Captured frames (decoded from the image, not the log)\n\n| Capture | Image size | Frame logged as shown | Frame decoded from pixels | Corners filled | Result |\n| --- | --- | --- | --- | --- | --- |\n";
        for (auto &g : grabNotes) o << g << "\n";
        o << "\nCapture failures: " << grabFailures << "\n";
        {
            QFile csv("out/frames.csv");
            if (csv.open(QIODevice::WriteOnly)) {
                QTextStream c(&csv);
                c << "t_ms,phase,wgpu_frame,width,height\n";
                for (auto &x : s) c << QString::number(x.t_ns / 1e6, 'f', 3) << "," << x.phase << "," << x.frame << "," << x.w << "," << x.h << "\n";
            }
        }
        QFile f("out/results.md");
        if (!f.open(QIODevice::WriteOnly)) qWarning("cannot write results");
        f.write(md.toUtf8());
        printf("%s", md.toUtf8().constData());
        fflush(stdout);
        app.exit(0);
    };

    auto doGrabs = [&] {
        g_phase = 3;
        // Captures at the big size and at a small size.
        const QSize sizes[] = {big, QSize(big.width() / 2, big.height() / 2), big};
        for (int i = 0; i < 3; ++i) {
            win->resize(sizes[i]);
            // Let a few frames render at the new size.
            QElapsedTimer t; t.start();
            while (t.elapsed() < 400) app.processEvents(QEventLoop::AllEvents, 20);
            QImage img = win->grabWindow();
            uint64_t logged = g_shown.load();
            int64_t decoded = decodeFrame(img);
            // Bottom corners of the gradient are bright (uv.x, uv.y high on the right/bottom).
            QColor br = img.pixelColor(img.width() - 3, img.height() - 3);
            QColor bl = img.pixelColor(2, img.height() - 3);
            bool filled = br.lightnessF() > 0.3 && bl.greenF() > 0.3;  // not black = viewer covers the window
            bool ok = decoded == int64_t(logged) && filled;
            if (!ok) grabFailures++;
            QString path = QString("out/capture%1.png").arg(i);
            img.save(path);
            grabNotes.push_back(QString("| `%1` | %2x%3 | %4 | %5 | %6 | %7 |").arg(path).arg(img.width()).arg(img.height())
                .arg(logged).arg(decoded).arg(filled ? "yes" : "no").arg(ok ? "ok" : "FAIL"));
        }
        finish();
    };

    // --interactive: no measurement script; resize the window by hand and judge it.
    if (app.arguments().contains("--interactive")) {
        win->update();
        return app.exec();
    }
    QTimer::singleShot(2000, [&] { g_phase = 1; });
    QTimer::singleShot(14000, [&] { g_phase = 2; resizeClock.start(); resizeTimer->start(8); });
    QTimer::singleShot(22000, [&] { resizeTimer->stop(); doGrabs(); });

    win->update();
    return app.exec();
}

#include "main.moc"
