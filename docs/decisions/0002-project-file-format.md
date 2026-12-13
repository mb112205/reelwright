# 0002: Project file format v1

- **Status:** proposed
- **Date:** 2026-12-13
- **Decided by:** project owner

## Decision

Projects are saved as one canonical JSON file, specified in `docs/format/project-v1.md`. The encoding is defined as Python's `json.dumps(indent=2, ensure_ascii=False)` output for a fixed key order, so an independent tool can produce the expected bytes. IDs are integers from one counter per project (`next_id`), unique across all object kinds and never reused. Times are rational strings. Loading is strict: unknown keys, non-canonical rationals and broken invariants are errors.

## Context

The project must be plain, inspectable data with stable IDs and rational time (principles 2 and 6), M1 requires a byte-identical save/load round trip, and undo history must survive save and reopen. The blind acceptance tests need a byte-level truth source that does not come from Reelwright.

## Consequences

- Counter IDs make scripted sessions reproducible and diffs readable. Merging projects or collaborating live later needs ID remapping; random IDs (UUIDs) would avoid that but make saves non-deterministic.
- Strict loading means hand-edited files fail loudly instead of being silently changed; every new field needs a schema version and a migration.
- The schema-v1 extras in the M1 spec (caption tracks, output framings, owner and lock fields, snapshots, delivery profiles, drawing layers, stepped timing) are not in this first version of the page; they are added before M1 ends, each with its requirement.
