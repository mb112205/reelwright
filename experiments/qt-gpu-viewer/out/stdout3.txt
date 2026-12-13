# M0-EXP-003 measurements

- Qt 6.12.1, Metal, render loop: default
- Screen: Built-in Retina Display, 3472x2266 px, DPR 2, refresh 120 Hz
- Same MTLDevice for Qt and wgpu: yes
- Source frames: 3840x2160 RGBA16F rendered by wgpu each frame
- Mean CPU time in rw_viewer_frame: 254.8 us

| Phase | Item size (px) | Qt frames | Seconds | Frames/s | Median interval ms | p99 ms | Max ms | > 1.5 refresh | > 2.5 refresh | Repeated wgpu frames | Skipped wgpu frames |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| steady | 3332x2000 | 1485 | 12.37 | 120.0 | 8.33 | 9.62 | 9.99 | 0 | 0 | 0 | 0 |
| resize | varying | 1388 | 8.00 | 173.5 | 6.77 | 11.68 | 14.04 | 10 | 0 | 39 | 14 |

## Captured frames (decoded from the image, not the log)

| Capture | Image size | Frame logged as shown | Frame decoded from pixels | Corners filled | Result |
| --- | --- | --- | --- | --- | --- |
| `out/capture0.png` | 3332x2000 | 3117 | 3117 | yes | ok |
| `out/capture1.png` | 1666x1000 | 3166 | 3166 | yes | ok |
| `out/capture2.png` | 3332x2000 | 3215 | 3215 | yes | ok |

Capture failures: 0
