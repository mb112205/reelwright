# Tests

| Folder | Contents | Protected |
| --- | --- | --- |
| `acceptance/` | acceptance tests written blind from `docs/requirements/` by the test-writer agent | yes |
| `golden/` | reference frames approved by the project owner | yes |
| `thresholds/` | numeric tolerances for acceptance checks | yes |
| `media/` | notes and generation commands for test media (large files live outside Git) | no |

Protected folders: adding files is allowed; modifying, deleting, skipping or loosening needs the owner's approval (CI label `owner-approved-tests`). See `.claude/skills/qa/SKILL.md`.
