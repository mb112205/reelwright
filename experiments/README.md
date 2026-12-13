# M0 experiments

Throwaway code that answers one risky question each. Nothing in `crates/` may depend on this folder. Each experiment gets its own subfolder with a `RESULT.md` stating the question, what was measured, pass/fail against its requirement in `docs/requirements/m0.md`, and the decision it leads to.

| Folder | Requirement | Question |
| --- | --- | --- |
| `ocio-gpu/` | M0-EXP-001 | Do OCIO's GPU transforms translate to WGSL accurately? |
| `zero-copy-decode/` | M0-EXP-002 | Can VideoToolbox frames reach wgpu without CPU copies? |
| `qt-gpu-viewer/` | M0-EXP-003 | Can a wgpu viewer be embedded smoothly in Qt 6 / QML? |
| `mcp-round-trip/` | M0-EXP-004 | Can an MCP client get a rendered frame back in under 500 ms? |

## Tools needed (macOS)

Rust, CMake, FFmpeg, OpenColorIO, Qt 6. See the root README for setup.
