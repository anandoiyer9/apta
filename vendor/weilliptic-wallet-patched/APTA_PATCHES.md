# Apta's bounded WADK wallet patch

This crate is copied from `weilliptic-public/wadk` at commit
`d9783cc53fe41ecfd1685bb9dadd7f15684a5e94`. The full upstream repository is
pinned to the same revision as the `vendor/weilliptic-wadk` submodule.

Apta carries four deliberately narrow changes while the upstream Rust wallet
SDK does not expose all of the proof data needed by this application:

1. `Wallet::from_account_export_file` retains support for the platform's
   single-account `.wc` export, including its sentinel-minted address and active
   organization/subgroup. The current upstream Rust wallet loader accepts only
   the multi-account wallet container.
2. HTTP submission failures retain the response status and body so an operator
   can distinguish authentication, validation, and platform failures.
3. The additive `persist_audit_receipt_with_result` and
   `persist_audit_receipt_at_contract_with_result` methods invoke the auditor's
   documented `validate_and_persist_receipt` interface with the official
   wallet's organization and subgroup, while retaining the platform's complete
   `TransactionResult`. The normal service-discovered method and an explicit
   contract-id variant share the same wallet-identity semantics.
4. FlowRegistry persistence and deletion have additive `*_with_result` methods
   that validate the same contract result as upstream while returning the
   already-received `TransactionResult` for durable-control evidence.

`Cargo.toml` also replaces upstream workspace dependency inheritance with the
same concrete dependency versions and a relative path to the pinned `weil_rs`
submodule so this bounded copy can compile inside Apta's workspace.

No signing algorithm, organization protocol, receipt schema, or chain protocol
is reimplemented here. Remove this copy when the account-export and
result-envelope APIs are available upstream.
