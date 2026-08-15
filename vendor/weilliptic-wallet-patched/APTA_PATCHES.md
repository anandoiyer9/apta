# Apta's bounded WADK wallet patch

This crate is copied from `weilliptic-public/wadk` at commit
`f919974d94ada6f42c30b14f87fb5c3827741afd` (tag `0.1.4`). The full upstream
repository remains pinned next to it as the `vendor/weilliptic-wadk` submodule.

Apta carries four deliberately narrow changes while the upstream Rust wallet
SDK does not expose the proof data needed by this demo:

1. Transaction headers use the address minted in the wallet export. The
   upstream code derives a different 32-byte SHA-256 address from the public
   key, which WeilChain rejects for this wallet.
2. HTTP submission failures retain the response status and body so an operator
   can distinguish authentication, validation, and platform failures.
3. `WeilClient::audit_with_result` performs a blocking audit submission and
   returns the SDK's `TransactionResult`. The additive
   `persist_audit_receipt_with_result` invokes the auditor's documented
   `validate_and_persist_receipt` interface and preserves the returned receipt
   ID and location in the transaction result. The existing non-blocking
   `audit` method is unchanged.
4. FlowRegistry persistence and deletion have additive `*_with_result` methods
   that validate the same contract result as upstream while returning the
   already-received `TransactionResult` for durable-control evidence.

No signing algorithm, wallet parser, contract payload, or chain protocol is
reimplemented here. Remove this copy when those fixes are available upstream.
