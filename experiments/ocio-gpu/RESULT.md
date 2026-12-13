# M0-EXP-001: OpenColorIO GPU transforms in wgpu

**Result: PASS.** The worst error across all six transforms is ΔE2000 0.0029, against a limit of 0.5.

- **Date:** 2026-12-13
- **Machine:** Apple M5 Pro, macOS 27.2.1, wgpu 31.0.1 on Metal
- **Libraries:** OpenColorIO 2.6.0, built-in config `ocio://studio-config-latest` (ACES 2.0 views)
- **Reproduce:** `./run.sh`

## Question

Can OpenColorIO's GPU shader code run in Reelwright's wgpu pipeline with the same results as OpenColorIO itself? WGSL is the only shading language wgpu accepts on every platform, and OCIO cannot generate WGSL.

## Method

1. `ref/ocio_ref.cpp` calls OpenColorIO directly. For each transform it writes the test inputs, OCIO's own 32-bit CPU results (the independent truth), OCIO's GLSL 4.0 shader, and every lookup table the shader needs.
   - Inputs: a 9×9×9 grid of RGB values from 0 to 1.
   - Scene-linear sources also get 16 highlight values from 2 to 16.
2. `src/main.rs` runs OCIO's shader on the GPU:
   - Wraps the GLSL in a compute shader.
   - Splits OCIO's combined texture samplers into the separate texture and sampler that WGSL requires.
   - Sets an explicit level of detail, because compute shaders can't choose one automatically.
   - Moves constant tables into storage buffers (see the performance finding below).
   - Translates the shader to WGSL with naga. The output is in `out/*.wgsl`.
   - Runs it with wgpu, using 32-bit float textures with hardware linear filtering.
3. Compares GPU and CPU results for every value. ΔE2000 is measured in CIELAB after decoding each output encoding:
   - linear AP1
   - ACEScct to AP1
   - BT.1886 2.4 gamma with Rec.709 primaries
   - PQ with Rec.2020 primaries, where 100 nits is L 100
4. Checks that the measurement itself is trustworthy:
   - The ΔE2000 code reproduces 16 published pairs from Sharma, Wu & Dalal (2005) within 4.1e-5.
   - A negative control adds a known error to the GPU output. The check catches it (next section).

## Results

| Transform | Values | Max abs error | Mean ΔE2000 | Max ΔE2000 | Result |
| --- | --- | --- | --- | --- | --- |
| S-Log3 S-Gamut3 → ACEScg | 729 | 1.14e-4 | 0.00006 | 0.00121 | pass |
| Apple Log → ACEScg (1D LUT texture) | 729 | 9.54e-7 | 0.00000 | 0.00003 | pass |
| ARRI LogC4 → ACEScct | 729 | 2.90e-3 | 0.00030 | 0.00294 | pass |
| ACEScg → ACES 2.0 SDR 100 nits, Rec.709 (BT.1886) | 745 | 2.26e-5 | 0.00023 | 0.00107 | pass |
| S-Log3 → ACES 2.0 SDR 100 nits, Rec.709 (BT.1886) | 729 | 8.17e-6 | 0.00039 | 0.00128 | pass |
| ACEScg → ACES 2.0 HDR 1000 nits P3-D65, Rec.2100 PQ | 745 | 7.15e-7 | 0.00006 | 0.00058 | pass |

The largest absolute error, 2.9e-3, is in ACEScct output for extreme LogC4 inputs. ACEScct is a log encoding, so that error is a tiny relative difference, as the ΔE shows.

**Negative control.** A known error was added to every GPU output value:

| Error added | Worst ΔE2000 in the SDR cases | Overall check |
| --- | --- | --- |
| 0.001 (about ¼ of an 8-bit step) | 0.17 | fails (caught in the scene-linear cases) |
| 0.004 (about 1 step) | 0.67 | fails |
| 0.01 | 1.67 | fails |

So the check is sensitive at levels far smaller than any visible difference.

## Performance finding

On its first run, the ACES 2.0 view took **283 ms** for one 3840×2160 frame. That's unusable.

- **Cause:** OCIO's ACES 2.0 shader has a 363-entry constant hue table. naga's WGSL output copies the whole table into local memory every time the shader looks up a value, inside a search loop.
- **Fix:** move every constant table into a read-only storage buffer. The same frame now takes **1.1 to 1.6 ms** across runs, with identical results.
- Timing is the median of 20 runs, measuring GPU compute only, without upload or readback. Run with `KEEP_CONST_ARRAYS=1` to see the slow version.

## Decision

- **Keep the plan:** run OpenColorIO's own shader code, translated GLSL → naga → WGSL. The fallback of pre-baking 3D LUTs isn't needed.
- **Carry into M1 (`engine-color`):**
  1. The GLSL rewrite steps above become a tested translator with unit tests, including a guard that rejects constant arrays reaching WGSL.
  2. Request the `FLOAT32_FILTERABLE` GPU feature. Every target GPU class must support it; if a Linux or Windows GPU lacks it, use nearest sampling plus manual interpolation.
  3. Handle OCIO's dynamic uniforms (exposure, gamma and similar controls). None of the transforms tested here use them.
  4. This becomes an M1 acceptance check: OCIO GPU vs CPU, max ΔE2000 ≤ 0.5 (already in `tests/thresholds/m1.toml`). The blind test writer writes that test.
- **Not covered:** fragment shaders, 3D LUT textures (none of these transforms produced one) and other GPUs. Recheck these on Linux and Windows hardware in their milestones.
