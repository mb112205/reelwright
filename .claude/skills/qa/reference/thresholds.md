# Thresholds

Initial values from the M1 spec. The machine-readable copy lives in `tests/thresholds/` (protected); changing any value needs the owner's approval.

| Check | Threshold | Requirement |
| --- | --- | --- |
| Rec.709 round trip | mean ΔE2000 < 0.5 | M1-COLOR-001 |
| Log to Rec.709 vs OCIO CPU | max ΔE2000 ≤ 1.0 | M1-COLOR-002 |
| OCIO GPU vs CPU (M0 experiment) | max ΔE2000 ≤ 0.5 on test patches | M0-EXP-001 |
| Export loudness vs source | integrated within 0.1 LU | M1-AUDIO-001 |
| Golden frames | SSIM ≥ 0.995 and max per-pixel error below the per-test value | M1-RENDER-001 |
| Frame accuracy | exact frame number at every cut and seek | M1-MEDIA-001 |
| Determinism | two renders bit-identical | M1-RENDER-002 |
