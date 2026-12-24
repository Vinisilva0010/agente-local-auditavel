# Feature map

Update at every milestone. Every row needs executable proof.

| Feature | Status | Proof |
|---|---|---|
| Validate design before code | done (hypotheses labeled) | docs/decisoes/0001-validacao-desenho.md |
| Open the local demo with one command | done | ./scripts/dev.sh + local URL |
| Read a synthetic document with a source per field | done | tests in src/reader.rs + screenshot |
| Block a forbidden folder/tool | done | tests/integration.rs + startup self-test |
| Approve/refuse a state-changing action | done | tests/integration.rs + screenshot |
| Verify the signed log and detect tampering | done | scripts/verify.py + tests/integration.rs + Audit screen |
| Turn a human correction into an eval | done | src/evals.rs + tests/integration.rs + Audit screen |
| Balloon guide on the first screen | done | screenshots/*-1-guide.png via scripts/gate-visual.mjs |
| 90-second demo and pilot package | done (not rehearsed with a person) | docs/demo-90s.md, docs/pilot.md |
