# ADR 0002: Receipt issuance and failure policy

- Status: Accepted
- Date: 2026-08-04

## Context

Apta needs provider-independent receipts for material actions. Some mortgage actions must stop when execution evidence cannot be issued, while ordinary high-volume work should not become unavailable solely because a receipt provider is temporarily unreachable. Treating every action identically would either weaken high-risk controls or make low-risk processing unnecessarily brittle.

The first integrated action is `mortgage.workflow.replay_requested.v1`. It is an operator-requested replay of a synthetic case, not a credit determination, override, disclosure, funding release, or privileged evidence disclosure.

## Decision

Receipt contracts live in the Apta domain and provider interface; provider implementation is injected into the application service. The local `MockReceiptProvider` is deterministic and is explicitly labeled `mock-local` with algorithm `mock_sha256_not_a_signature`. It must never be described as a production signature, external finality, or legal non-repudiation.

The replay request uses synchronous issuance because it is low-volume and this makes the first integration observable and testable. Its failure policy is `commit_then_reconcile`:

1. Persist a canonical request with status `pending`.
2. Ask the configured provider synchronously.
3. Persist `issued`, `verification_failed`, or `issuance_failed` explicitly.
4. Continue the replay after provider issuance failure because the replay is not a regulated determination or release of value.
5. Retain failed records for a later reconciliation worker; never convert a failure to success silently.

This first slice does not add that background worker. The application-submission slice will add a transactional outbox and reconciliation path before asynchronous receipt handling is used for domain transitions.

Use `fail_closed` for funding release, a human override of a denial, and privileged evidence disclosure. Those actions must not take effect until the required receipt policy succeeds. Use `commit_then_reconcile` for ordinary case updates and other explicitly approved actions where a bounded backlog is acceptable. Use `not_required` for nonmaterial reads.

## Consequences

- Mortgage workflows depend on a stable `ReceiptProvider` contract, not provider-specific APIs.
- Receipt records have explicit lifecycle state and can distinguish issuance from verification.
- Canonical requests contain opaque references and digests, not applicant values or document contents.
- The mock provider supports deterministic tests, idempotency conflict detection, tamper detection, signer mismatch detection, and broken predecessor detection.
- Synchronous provider latency currently affects the replay request.
- Until the application-submission slice adds the outbox/reconciler, failed replay receipts remain visible for manual inspection rather than being retried automatically.
