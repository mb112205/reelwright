// M0-EXP-001 reference tool (throwaway).
//
// Uses OpenColorIO directly to produce the independent truth for the experiment:
//   list                          print color spaces, displays and views of the config
//   cs   <src> <dst>              color space conversion
//   view <src> <display> <view>   display/view transform
//
// For cs/view it writes JSON to stdout with: test inputs, OCIO CPU outputs,
// OCIO-generated GLSL 4.0 shader code and every LUT texture the shader needs.

#include <OpenColorIO/OpenColorIO.h>

#include <cmath>
#include <cstdio>
#include <iostream>
#include <string>
#include <vector>

namespace OCIO = OCIO_NAMESPACE;

static const char* kConfig = "ocio://studio-config-latest";

static void jsonString(std::ostream& os, const std::string& s) {
    os << '"';
    for (char c : s) {
        switch (c) {
            case '"': os << "\\\""; break;
            case '\\': os << "\\\\"; break;
            case '\n': os << "\\n"; break;
            case '\r': break;
            case '\t': os << "\\t"; break;
            default: os << c;
        }
    }
    os << '"';
}

static void jsonFloats(std::ostream& os, const float* v, size_t n) {
    os << '[';
    char buf[48];
    for (size_t i = 0; i < n; ++i) {
        if (std::isfinite(v[i])) std::snprintf(buf, sizeof buf, "%.9g", v[i]);
        else std::snprintf(buf, sizeof buf, "null");
        os << (i ? "," : "") << buf;
    }
    os << ']';
}

// Test patches: a 9x9x9 grid over [0,1], plus scene-linear values above 1
// (highlights) for inputs that are scene-linear.
static std::vector<float> makeInputs(bool sceneLinear) {
    std::vector<float> rgba;
    const int n = 9;
    for (int b = 0; b < n; ++b)
        for (int g = 0; g < n; ++g)
            for (int r = 0; r < n; ++r) {
                rgba.push_back(r / float(n - 1));
                rgba.push_back(g / float(n - 1));
                rgba.push_back(b / float(n - 1));
                rgba.push_back(1.0f);
            }
    const float hi[] = {2.0f, 4.0f, 8.0f, 16.0f};
    if (sceneLinear) for (float h : hi) {
        float rows[][3] = {{h, h, h}, {h, 0.1f, 0.1f}, {0.1f, h, 0.1f}, {0.1f, 0.1f, h}};
        for (auto& c : rows) {
            rgba.push_back(c[0]);
            rgba.push_back(c[1]);
            rgba.push_back(c[2]);
            rgba.push_back(1.0f);
        }
    }
    return rgba;
}

static int dump(OCIO::ConstConfigRcPtr config, OCIO::ConstProcessorRcPtr proc, const std::string& label,
                const std::string& src) {
    // CPU reference, 32-bit float.
    auto srcCs = config->getColorSpace(src.c_str());
    const bool sceneLinear = srcCs && srcCs->getEncoding() == std::string("scene-linear");
    std::vector<float> in = makeInputs(sceneLinear);
    std::vector<float> out = in;
    const long count = long(out.size() / 4);
    auto cpu = proc->getOptimizedCPUProcessor(OCIO::BIT_DEPTH_F32, OCIO::BIT_DEPTH_F32,
                                               OCIO::OPTIMIZATION_DEFAULT);
    OCIO::PackedImageDesc img(out.data(), count, 1, 4);
    cpu->apply(img);

    // GPU shader, GLSL 4.0, LUTs as 2D/3D textures.
    auto desc = OCIO::GpuShaderDesc::CreateShaderDesc();
    desc->setLanguage(OCIO::GPU_LANGUAGE_GLSL_4_0);
    desc->setFunctionName("OCIOMain");
    desc->setResourcePrefix("ocio_");
    desc->setAllowTexture1D(false);
    auto gpu = proc->getOptimizedGPUProcessor(OCIO::OPTIMIZATION_DEFAULT);
    gpu->extractGpuShaderInfo(desc);

    std::ostream& os = std::cout;
    os << "{\"label\":";
    jsonString(os, label);
    os << ",\"ocio_version\":";
    jsonString(os, OCIO::GetVersion());
    os << ",\"config\":";
    jsonString(os, kConfig);
    os << ",\"inputs\":";
    jsonFloats(os, in.data(), in.size());
    os << ",\"cpu\":";
    jsonFloats(os, out.data(), out.size());
    os << ",\"glsl\":";
    jsonString(os, desc->getShaderText());
    os << ",\"num_uniforms\":" << desc->getNumUniforms();

    os << ",\"textures\":[";
    for (unsigned i = 0; i < desc->getNumTextures(); ++i) {
        const char* texName = nullptr;
        const char* samplerName = nullptr;
        unsigned w = 0, h = 0;
        OCIO::GpuShaderDesc::TextureType channel;
        OCIO::GpuShaderDesc::TextureDimensions dims;
        OCIO::Interpolation interp;
        desc->getTexture(i, texName, samplerName, w, h, channel, dims, interp);
        const float* values = nullptr;
        desc->getTextureValues(i, values);
        const unsigned ch = channel == OCIO::GpuShaderDesc::TEXTURE_RGB_CHANNEL ? 3 : 1;
        os << (i ? "," : "") << "{\"name\":";
        jsonString(os, texName);
        os << ",\"sampler\":";
        jsonString(os, samplerName);
        os << ",\"width\":" << w << ",\"height\":" << h << ",\"channels\":" << ch
           << ",\"linear\":" << (interp == OCIO::INTERP_NEAREST ? "false" : "true") << ",\"values\":";
        jsonFloats(os, values, size_t(w) * h * ch);
        os << '}';
    }
    os << "],\"textures3d\":[";
    for (unsigned i = 0; i < desc->getNum3DTextures(); ++i) {
        const char* texName = nullptr;
        const char* samplerName = nullptr;
        unsigned edge = 0;
        OCIO::Interpolation interp;
        desc->get3DTexture(i, texName, samplerName, edge, interp);
        const float* values = nullptr;
        desc->get3DTextureValues(i, values);
        os << (i ? "," : "") << "{\"name\":";
        jsonString(os, texName);
        os << ",\"sampler\":";
        jsonString(os, samplerName);
        os << ",\"edge\":" << edge << ",\"linear\":" << (interp == OCIO::INTERP_NEAREST ? "false" : "true")
           << ",\"values\":";
        jsonFloats(os, values, size_t(edge) * edge * edge * 3);
        os << '}';
    }
    os << "]}\n";
    return 0;
}

int main(int argc, char** argv) {
    try {
        auto config = OCIO::Config::CreateFromFile(kConfig);
        std::string mode = argc > 1 ? argv[1] : "list";
        if (mode == "list") {
            std::cout << "OCIO " << OCIO::GetVersion() << ", config " << kConfig << "\n\nColor spaces:\n";
            for (int i = 0; i < config->getNumColorSpaces(); ++i)
                std::cout << "  " << config->getColorSpaceNameByIndex(i) << "\n";
            std::cout << "\nDisplays and views:\n";
            for (int d = 0; d < config->getNumDisplays(); ++d) {
                const char* disp = config->getDisplay(d);
                std::cout << "  " << disp << "\n";
                for (int v = 0; v < config->getNumViews(disp); ++v)
                    std::cout << "      " << config->getView(disp, v) << "\n";
            }
            return 0;
        }
        if (mode == "cs" && argc == 4) {
            return dump(config, config->getProcessor(argv[2], argv[3]),
                        std::string(argv[2]) + " -> " + argv[3], argv[2]);
        }
        if (mode == "view" && argc == 5) {
            auto t = OCIO::DisplayViewTransform::Create();
            t->setSrc(argv[2]);
            t->setDisplay(argv[3]);
            t->setView(argv[4]);
            return dump(config, config->getProcessor(t),
                        std::string(argv[2]) + " -> " + argv[3] + " / " + argv[4], argv[2]);
        }
        std::cerr << "usage: ocio_ref list | cs <src> <dst> | view <src> <display> <view>\n";
        return 2;
    } catch (const std::exception& e) {
        std::cerr << "OCIO error: " << e.what() << "\n";
        return 1;
    }
}
