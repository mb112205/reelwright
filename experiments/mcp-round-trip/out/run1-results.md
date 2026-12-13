| Configuration | Round trips | Image size | p50 ms | p95 ms | Max ms | Command ms (p50) | Render call ms (p50) | Server render ms (p50) | Server encode ms (p50) | Client decode ms (p50) | Pixel checks |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1920x1080 PNG, flat | 60 | 42 KiB | 6.6 | 6.9 | 7.0 | 0.22 | 3.1 | 1.6 | 1.2 | 3.4 | 60/60 |
| 1920x1080 JPEG q90, flat | 60 | 58 KiB | 12.1 | 12.3 | 12.7 | 0.22 | 10.2 | 1.6 | 8.2 | 1.7 | 60/60 |
| 960x540 JPEG q85, flat | 60 | 16 KiB | 4.0 | 4.1 | 4.3 | 0.20 | 3.3 | 1.0 | 2.1 | 0.4 | 60/60 |
| 1920x1080 PNG, detailed | 60 | 7409 KiB | 248.3 | 254.8 | 275.4 | 0.36 | 206.0 | 1.7 | 8.0 | 41.8 | 60/60 |
| 1920x1080 JPEG q90, detailed | 60 | 2355 KiB | 74.1 | 75.7 | 77.4 | 0.32 | 58.0 | 1.7 | 33.6 | 15.7 | 60/60 |
| 960x540 JPEG q85, detailed | 60 | 285 KiB | 9.9 | 10.2 | 10.3 | 0.23 | 7.2 | 1.2 | 5.1 | 2.5 | 60/60 |

Cold first round trip: 30.1 ms

Pixel/revision check failures: 0
