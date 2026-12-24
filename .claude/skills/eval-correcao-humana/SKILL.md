---
name: eval-correcao-humana
description: How to turn a human correction into an eval case, measure false OK / false alert, and block regressions before a new version.
---

# eval-correcao-humana

How to turn a human correction into an eval case, measure false OK / false alert, and block regressions before a new version.

Rules:
- Read only what the phase needs and record state in PROGRESS.md or docs/decisoes.
- Do not invent customers, revenue, validation, or proof. Anything simulated needs a label.
- No secrets, real data, or external calls by default.
- Deliver short evidence: file, test, screenshot, or local transaction when applicable.
- If the same failure happens twice, turn it into a checklist/test before spending more credit.
