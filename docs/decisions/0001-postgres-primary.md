# ADR 0001: PostgreSQL is the primary transactional store

- Status: Proposed
- Date: 2026-07-28

## Context

The platform must persist long-running workflows, approvals, deadlines, typed mortgage facts, evidence relationships, access events, and an event/outbox stream. It must update related records atomically and support strict access control and replay.

Ganak demonstrates that MongoDB can hold jobs, traces, evidence, reviewer decisions, encrypted receipts, and artifacts effectively for a focused agent workflow. Mortgage origination adds more relational invariants, timing state, approval authority, and cross-record consistency.

## Decision

Use PostgreSQL as the primary system of record and transactional outbox. Store immutable document bytes in an encrypted, versioned S3-compatible object store and retain their hashes, encryption context, object versions, classification, and retention metadata in PostgreSQL.

Keep repository traits narrow enough to add a MongoDB/GridFS demo adapter if direct continuity with Ganak is valuable.

## Consequences

- Workflow transition, approval, audit event, deadline, and outbox write can share one transaction.
- SQL constraints and row-level security can enforce important invariants close to the data.
- Document storage is optimized for immutable blobs and lifecycle controls.
- Local development needs PostgreSQL plus an object-store emulator.
- A strict database-only deployment would require PostgreSQL large objects or GridFS and a separate operational assessment.
