Output "artifacts/videos/apta-product-proof-2026-08-28/terminal-conventional.mp4"
Set Shell zsh
Set Width 960
Set Height 1034
Set FontSize 19
Set TypingSpeed 14ms
Set Theme "Catppuccin Mocha"

Type "clear"
Enter
Type "echo 'APTA · CONVENTIONAL MAIN BRANCH'"
Enter
Type "scripts/start-proof-api.sh conventional 8410"
Enter
Sleep 8s
Type `psql -d apta_conventional_demo_20260828 -P pager=off -c "SELECT (SELECT count(*) FROM apta_core.applications) AS applications, (SELECT count(*) FROM apta_agent.workflow_steps ws JOIN apta_agent.workflow_instances wi USING (workflow_id) WHERE wi.application_id='app_demo_001' AND ws.step_status='completed') AS completed_steps, (SELECT count(*) FROM apta_agent.agent_handoffs h JOIN apta_agent.workflow_instances wi USING (workflow_id) WHERE wi.application_id='app_demo_001') AS handoffs;"`
Enter
Sleep 4s
Type "echo 'Conventional evidence: readable handoffs + institution-controlled logs'"
Enter
Sleep 4s
Type "scripts/stop-proof-api.sh conventional 8410"
Enter
Sleep 2s
