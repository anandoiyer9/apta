# Synthetic fixtures only

Every fixture in this directory must be invented and non-identifying.

Never add:

- A real name paired with financial or identity information.
- A real or plausibly issued SSN/TIN, account number, routing number, driver license, passport, or credit report identifier.
- A production document, screenshot, log, prompt, trace, or vendor response.
- Data copied from a real application and merely relabeled.

Use clearly reserved patterns such as `000-00-0000` only where a schema requires display-like content, and prefer opaque references such as `app_demo_001` in program logic. Automated tests should seed fake canary identifiers and fail if redaction permits them into logs, events, prompts, or URLs.
