Output "artifacts/videos/apta-product-proof-2026-08-28/terminal-weilliptic.mp4"
Set Shell zsh
Set Width 960
Set Height 1034
Set FontSize 19
Set TypingSpeed 14ms
Set Theme "Catppuccin Mocha"
Env WEILLIPTIC_ACCOUNT_FILE "/Users/anandr/Downloads/Vistara-Wallets/Manu-EngineeringDirector-Vistara.wc"
Env WEILLIPTIC_WALLET_FORMAT "account_export"
Env WEILLIPTIC_CEREBRUM_NAMESPACE "apta-mortgage"
Env WEILLIPTIC_STEP_AGENT_CONTRACT_ID "aaaaaa2d2dmrhohkngsi7fxwecbpiwmdflfants552ltuvuytnd3y7xaou"
Env WEILLIPTIC_FLOW_REGISTRY_CONTRACT_ID "aaaaaa7mlyzggthb3qcbqpwf34b6idzsi75stiezfkq26nsyqtvpbpj3ui"
Env APTA_HANDOFF_PROTECTION_MODE "secure_envelope"
Env APTA_ENVELOPE_MASTER_KEY_FILE "/Users/anandr/Downloads/apta-secure-envelope.key"

Type "clear"
Enter
Type "echo 'APTA · WEILLIPTIC BRANCH'"
Enter
Type "scripts/start-proof-api.sh weilliptic 8411"
Enter
Sleep 28s
Type `psql -d apta -P pager=off -c "SELECT (SELECT count(*) FROM apta_evidence.protected_handoffs ph JOIN apta_agent.agent_handoffs h USING (handoff_id) JOIN apta_agent.workflow_instances wi USING (workflow_id) WHERE wi.application_id='app_demo_001') AS protected_handoffs, (SELECT count(*) FROM apta_evidence.execution_records WHERE application_id='app_demo_001' AND external_receipt_id IS NOT NULL) AS auditor_receipts, (SELECT count(*) FROM apta_evidence.handoff_field_protections fp JOIN apta_agent.agent_handoffs h USING (handoff_id) JOIN apta_agent.workflow_instances wi USING (workflow_id) WHERE wi.application_id='app_demo_001' AND fp.roundtrip_verified) AS verified_fields;"`
Enter
Sleep 4s
Type "echo 'Weilliptic evidence: protected handoffs + Auditor receipts + Cerebrum gate'"
Enter
Sleep 4s
Type "scripts/stop-proof-api.sh weilliptic 8411"
Enter
Sleep 2s
