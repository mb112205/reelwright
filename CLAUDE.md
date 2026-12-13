# CLAUDE.md

Guidance for AI agents (and humans) working in this repository. Read this before changing anything.

## What this is

Reelwright: a FOSS video editor and compositor (Rust core, Qt 6 / QML GUI via CXX-Qt, wgpu GPU pipeline, OpenColorIO color, FFmpeg + OS codecs). Mac (Apple Silicon) first, then Linux, then Windows. The full design lives in the architecture doc: https://claude.ai/artifact/7NNRJ1HjwMupny9RagVwwX

## Design principles (do not violate)

1. **Every action is a command.** GUI, scripts, plugins and the AI operator all go through the command bus. Nothing edits the project document directly.
2. **The project is plain, inspectable data** with stable IDs and rational time. Never floating-point seconds.
3. **Float, linear-light, color-managed pipeline** via OpenColorIO. Never 8-bit inside the engine.
4. **One GPU node graph for everything.**
5. **Every parameter can be keyframed** and evaluated at any sub-frame time.
6. **Deterministic rendering.** No unseeded randomness.
7. **Measure, don't guess.** Report checks as numbers.
8. **Platform specifics live only in `crates/platform`.** Nothing else names Metal, VideoToolbox, Core ML, etc.
9. **The app is fully usable without AI.**

## Rules for changes

- **Architecture changes need a decision record** in `docs/decisions/` (copy `TEMPLATE.md`). New feature ideas go to `docs/parking-lot.md`, not into the current milestone.
- **Scope is set by the milestone spec and the north-star videos.** If a change isn't needed for either, it waits.
- **Licensing:** the app is GPL-3.0-or-later, `sdk/` is MIT. Never add a dependency with a non-free or GPL-incompatible license to the core. Proprietary SDKs (BRAW, R3D, DeckLink, Tangent, Dolby) are optional plugins only. Flag any new dependency's license in the PR.
- **Commits are signed off** (`git commit -s`, Developer Certificate of Origin).

## Quality assurance (see `.claude/skills/qa/`)

- **Protected paths:** `tests/acceptance/`, `tests/golden/`, `tests/thresholds/`. The agent writing product code must not create, edit, delete, skip or loosen anything there. Only the blind test-writer agent writes acceptance tests, and only the owner approves changes to protected paths.
- Acceptance tests are written from requirement IDs in `docs/requirements/`, without reading the implementation.
- "Correct" always comes from an independent source of truth (see `.claude/skills/qa/reference/truth-sources.md`), never from the code's own output.
- Never report work as done without the check that proves it, with its numbers.

## Layout

| Path | Contents |
| --- | --- |
| `crates/` | Rust crates, one per architecture boundary (`reelwright-*`) |
| `sdk/` | MIT-licensed plugin SDK |
| `experiments/` | M0 throwaway risk experiments; never imported by crates |
| `docs/decisions/` | decision records |
| `docs/requirements/` | requirements with IDs, per milestone |
| `tests/` | acceptance, golden frames, thresholds (protected), media corpus notes |
| `.claude/skills/qa/` | the QA skill |
| `.claude/agents/` | test-writer and QA agent definitions |

## Commands

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```
