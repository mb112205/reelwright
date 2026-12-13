# QA roles

| Role | May | May not |
| --- | --- | --- |
| Builder (main coding agent) | write `crates/`, `sdk/`, unit tests inside crates, experiments | write, delete, skip or loosen anything in `tests/acceptance/`, `tests/golden/`, `tests/thresholds/`; close findings |
| Test writer (`.claude/agents/test-writer.md`) | read `docs/requirements/`, the architecture and spec docs, `reference/`; add tests in `tests/acceptance/` | read `crates/*/src` to decide expected values; change existing protected tests without owner approval |
| QA agent (`.claude/agents/qa-agent.md`) | read everything; run tests, fuzzers, mutation testing, benchmarks; write reports in `docs/qa/` | edit product code or protected tests; close findings |
| Owner | approve golden frames, approve protected changes (CI label `owner-approved-tests`), close findings, accept milestones | — |

## Why

A test written by the code's author checks the author's understanding, not the requirement. Separating roles, using external truth sources and keeping the owner as the only approver is what makes a passing suite mean something.

## Known limit

The test writer and QA agent are AI models too and may share blind spots with the builder. Prefer running them on a different model where possible. External truth sources, real-world media and the owner's judgment rank above all agents.
