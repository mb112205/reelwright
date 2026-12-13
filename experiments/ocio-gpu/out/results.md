| Case | Transform | Patches | Max abs error | Mean ΔE2000 | Max ΔE2000 | Result |
| --- | --- | --- | --- | --- | --- | --- |
| `slog3_to_acescg` | S-Log3 S-Gamut3 -> ACEScg | 729 | 1.14e-4 | 0.00006 | 0.00121 | pass |
| `applelog_to_acescg` | Apple Log -> ACEScg | 729 | 9.54e-7 | 0.00000 | 0.00003 | pass |
| `logc4_to_acescct` | ARRI LogC4 -> ACEScct | 729 | 2.90e-3 | 0.00030 | 0.00294 | pass |
| `acescg_sdr709` | ACEScg -> Rec.1886 Rec.709 - Display / ACES 2.0 - SDR 100 nits (Rec.709) | 745 | 2.26e-5 | 0.00023 | 0.00107 | pass |
| `slog3_sdr709` | S-Log3 S-Gamut3 -> Rec.1886 Rec.709 - Display / ACES 2.0 - SDR 100 nits (Rec.709) | 729 | 8.17e-6 | 0.00039 | 0.00128 | pass |
| `acescg_hdr1000pq` | ACEScg -> Rec.2100-PQ - Display / ACES 2.0 - HDR 1000 nits (P3 D65) | 745 | 7.15e-7 | 0.00006 | 0.00058 | pass |
