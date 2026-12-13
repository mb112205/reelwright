# 0001: Initial decisions

- **Status:** accepted
- **Date:** 2026-12-13
- **Decided by:** project owner

## Decisions

| Decision | Choice |
| --- | --- |
| Name | Reelwright (formal trademark search before first public release) |
| Code home | public GitHub repository; local folder `~/code/reelwright` |
| Platforms | macOS on Apple Silicon first, then Linux, then Windows; Intel Macs not supported |
| License | app GPL-3.0-or-later; plugin SDK MIT |
| Contributions | Developer Certificate of Origin sign-off; no CLA |
| Default color setup | ACES 2.0 color-managed projects, plus a one-click "Rec.709 simple" preset |
| GUI toolkit | Qt 6 / QML through CXX-Qt (verified by the M0 Qt + GPU viewer experiment) |
| North-star videos | the five in the architecture doc, all confirmed |
| QA | independent truth sources, blind test writer, protected tests, owner-only approval |

## Context

Recorded from the planning sessions captured in the architecture doc (https://claude.ai/artifact/7NNRJ1HjwMupny9RagVwwX) and the M1 spec (https://claude.ai/artifact/Sdw5dTCR2QXQpWftwATcRZ).

## Consequences

- No Mac App Store distribution (GPLv3); distribution by signed download and Homebrew.
- Relicensing later would need contributors' agreement.
- If the Qt experiment fails, a new decision record replaces the GUI toolkit choice.
