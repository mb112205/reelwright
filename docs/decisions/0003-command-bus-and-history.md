# 0003: Command bus and undo history as JSON patches

- **Status:** proposed
- **Date:** 2026-12-13
- **Decided by:** project owner

## Decision

Commands are named, take JSON parameters described by a JSON Schema generated from their Rust parameter types (`schemars`, MIT), and change the document only through the bus in `reelwright-core-commands`. The bus applies each command or transaction to a copy of the document, checks every rule of the file format on the result, and keeps it only if the check passes. The undo step is the difference between the document's canonical JSON before and after, stored as forward and backward JSON Patch (RFC 6902) lists, matched by object ID inside lists. The history persists in the project file and labels each step with its author (user, script, AI). Undo never rolls back `next_id`.

## Context

The architecture asks for inverse deltas, persistent labelled history, transactions that undo as one step, and do/undo/redo tests for every command (M1-CMD-001, M1-CMD-002). Writing an inverse by hand for each of about 30 commands invites mistakes the tests would have to catch one by one; deriving it from the document itself makes undo correct for every command by construction, including commands added by later milestones and plugins.

## Consequences

- Undo and redo are exact for any command, and the history is plain JSON anyone can inspect.
- Each command serializes the document twice to diff it. Fine for M1 project sizes; it is measured, and interactive drags (M2) coalesce into one step.
- Patches address list positions, so they stay valid only when replayed in order, which the history guarantees.
- New dependencies: `serde` (MIT OR Apache-2.0) and `schemars` (MIT).
