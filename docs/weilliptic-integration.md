# Weilliptic comparison architecture

The `weilliptic` branch runs the same Apta mortgage control path as `main` and adds a portable proof layer around material handoffs. It does not change the credit outcome or grant an AI agent decision authority.

## Implemented in the branch

- A Rust `rina-weilliptic` adapter crate with an explicit receipt client and TCrypt protection boundary.
- SHA-256 content commitments linked in workflow order.
- Ed25519 workload-wallet signatures and local verification.
- Authenticated XChaCha20-Poly1305 envelopes for the restricted portion of a receipt, including associated-data and reveal-integrity checks.
- A Cerebrum-compatible context reference that enters `Pending` at the human underwriting checkpoint.
- A WeilChain anchor state that remains `ReadyForWeilChain` until a real transaction succeeds. The demo never fabricates a transaction hash.
- Rust API endpoints for integration status and application-specific receipt comparisons.
- A UI that shows the baseline and Weilliptic lanes side by side.

## Deliberate integration boundary

The public Weilliptic documentation currently describes Rust wallet loading, `audit(payload)`, generated WIDL clients, receipt commitments, and the Cerebrum StepAgent lifecycle. It does not currently publish an authoritative TCrypt Rust package or callable TCrypt API.

For that reason, `SandboxTcrypt` is a real authenticated-encryption implementation behind the `TcryptProtector` trait, but it is not represented as the official TCrypt implementation. Likewise, `SandboxWeillipticClient` creates and verifies local receipt artifacts but does not claim on-chain submission.

Live enablement requires:

1. Generate Rust client bindings from `interfaces/apta_step_agent.widl` with `widl generate`.
2. Load an approved Weilliptic account export outside the repository.
3. Configure deployed receipt and StepAgent contract identifiers.
4. Replace `SandboxWeillipticClient` with the generated `WeilContractClient` adapter and call the documented `audit(payload)` path.
5. Implement `TcryptProtector` using the authoritative TCrypt SDK/API when supplied by Weilliptic.
6. Persist the returned transaction hash and change the anchor state only after submission confirmation.
7. Add key custody, rotation, retry/idempotency, reconciliation, retention, and bank control-owner approval.

Never commit an `account.wc` wallet export, private key, production applicant data, or decrypted restricted receipt payload.

## Public contract references

- [Agent Framework receipts](https://docs.weilliptic.ai/docs/explainers/receipts-1-agent-frameworks/)
- [Cerebrum StepAgent with human in the loop](https://docs.weilliptic.ai/docs/tutorials/step-agent-human-in-the-loop/)
- [Rust client bindings generated from WIDL](https://docs.weilliptic.ai/docs/explainers/client-sdk/)
- [Weilliptic account-file prerequisites](https://docs.weilliptic.ai/docs/codensics/prerequisites/)
