# Contributing to Reelwright

Thank you for helping. Reelwright is free software, and contributions are accepted under the **Developer Certificate of Origin (DCO)**: there is no contributor license agreement.

## Sign off your commits

Every commit must carry a `Signed-off-by` line certifying that you wrote the change or have the right to submit it under the project's license (see [`DCO`](DCO)):

```bash
git commit -s
```

## Before you open a pull request

1. Read [`CLAUDE.md`](CLAUDE.md): the design principles and change rules apply to everyone.
2. Run `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
3. Name the license of any new dependency in the pull request description.
4. Architecture changes need a decision record in `docs/decisions/`.

## Protected tests

Files under `tests/acceptance/`, `tests/golden/` and `tests/thresholds/` define what "correct" means. Changes there need the project owner's review, and CI fails if a protected test is removed, skipped or loosened without approval.

## Licenses

- Application code: GPL-3.0-or-later.
- `sdk/`: MIT.
