---
name: qa
description: Reelwright quality assurance. Use before calling any feature or milestone done, when writing acceptance tests, when auditing a milestone, or when a check fails. Covers the separated roles, protected tests, independent truth sources, thresholds and the milestone report.
---

# Reelwright QA

QA here exists to stop one failure: code that passes tests written by the same mind that wrote the code. Every rule below serves that.

## Non-negotiable rules

1. **"Correct" comes from outside the code.** Every acceptance check compares output to an independent source of truth listed in `reference/truth-sources.md`. Never use the editor's own earlier output as the expected value, except golden frames the owner approved.
2. **Roles are separate** (`reference/roles.md`):
   - The **builder** writes product code and unit tests in `crates/`. It never writes in protected paths.
   - The **test writer** (`.claude/agents/test-writer.md`) writes acceptance tests from requirement IDs in `docs/requirements/`, without reading `crates/`.
   - The **QA agent** (`.claude/agents/qa-agent.md`) is read-only on code and tries to break it.
   - The **owner** approves golden frames, approves any change to protected paths, and closes findings.
3. **Protected paths:** `tests/acceptance/`, `tests/golden/`, `tests/thresholds/`. Adding tests is fine; modifying, deleting, skipping (`#[ignore]`) or loosening a threshold needs the owner's approval (CI label `owner-approved-tests`).
4. **No done without numbers.** Report each check as measured value vs threshold, with the requirement ID.
5. **Findings are closed by the owner only.**

## Per change (builder)

1. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
2. If any protected test fails: fix the code, never the test. If you believe the test or requirement is wrong, stop and raise it with the owner with evidence.

## Per feature

1. Confirm the feature's requirement IDs exist in `docs/requirements/`. If a requirement is ambiguous, ask the owner; do not resolve it yourself.
2. Have the test-writer agent write acceptance tests for those IDs (blind to implementation), using truth sources and thresholds from `reference/`.
3. Run them. Then have the QA agent do a short break-it pass on the feature (malformed inputs, boundary values, undo after every command).
4. Report: requirement ID, check, measured value, threshold, pass/fail.

## Per milestone (QA agent produces, owner signs off)

Produce `docs/qa/<milestone>-report.md` with:

- Requirement coverage: every requirement ID and its independent tests; list IDs with none.
- Mutation score from `cargo mutants` for core crates; list surviving mutants in core crates as findings.
- Fuzzing: targets run, duration, crashes found, crashes still open.
- Differential checks against FFmpeg / OCIO / other tools, with differences.
- Golden frames awaiting owner approval.
- Performance benchmarks vs targets, and the trend since the last milestone.
- North-star videos attempted at this gate and what blocked them.

## References

- `reference/roles.md`: who may do what.
- `reference/truth-sources.md`: independent sources of truth per domain.
- `reference/thresholds.md`: numeric tolerances (owner-approved; changing them is a protected change).
