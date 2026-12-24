# Final prototype report (2026-12-24)

## Delivered
One command, `./scripts/dev.sh`. A Rust binary with an embedded local web interface; a separate Python verifier.

| Phase | Delivery | Proof |
|---|---|---|
| 0 | design with labeled hypotheses and contracts | docs/decisoes/0001-validacao-desenho.md |
| 1 | label-based extraction with source line, synthetic fixtures | src/reader.rs |
| 2 | Landlock + seccomp, manifest, approval bound to the hash | src/sandbox.rs, src/gate.rs, tests/integration.rs |
| 3 | signed chained log, verifier, receipt, audit screen | src/proof.rs, scripts/verify.py |
| 4 | corrections become evals, promotion without regression, contrast and minimum font | src/evals.rs, scripts/gate-visual.mjs |
| 5 | 90-second demo, pilot package | docs/demo-90s.md, docs/pilot.md |

`./scripts/check.sh`: 9 unit tests and 13 integration tests pass with no clippy warnings. The same 22 tests also
pass in a network namespace with only loopback.

## Visual gate
Desktop 1440×900 and mobile 390×844, no console error, no external request, no horizontal clipping, AA contrast.
Local files (PNGs are not committed): `screenshots/{desktop,mobile}-` followed by `1-guide`, `2-guide-gate`,
`3-uncertain`, `4-attack`, `5-approval`, `6-approved`, `7-chain`, `8-audit`, `9-tamper-eval`, with `.png`.

## Independent reviews
Architecture (before code), security (two rounds), and adversarial. Main findings, fixed with tests: entries and
manifest could be edited undetected; correction accepted garbage; reading left no proof; simulation was
indistinguishable from an attack on the chain; an older log read as tampered; another file could be truncated
through a symbolic link.
The second-round security fixes and the English translation pass the tests but were not re-reviewed.

No automated test: absence of core dumps (checked by hand in dmesg) and the reader time limit.

## Translation to English
Done after merging origin/main. Behavior is unchanged. Module names, API routes, event fields, data files,
environment variables, and the key folder were renamed, so data written by the earlier Portuguese build is not
read by this one (it was never released). Amounts stay `R$ 1.234,56` and dates `dd/mm/yyyy`: changing them is a
market decision. File names that main itself uses (docs/validacao-desenho.md and others) are unchanged.
Commit messages before the merge are in Portuguese; rewriting them would need a force push.

## Not done
- No customer conversation. Pain, price, and payer are hypotheses.
- No AI model, PDF, OCR, or spreadsheets.
- Approver is not authenticated; service and key run as the same Linux user.
- Not tested on a clean Ubuntu machine or outside WSL2.
- `dev.sh` does not install Rust or a compiler (it would need sudo); it prints the command.
- From the adversarial review: the chain stays verbose (two records per document opened).

## Environment incident
During review, executions from `/tmp` were killed by the machine's EDR ("execution in a temporary directory").
Before the fix, readers killed by seccomp produced WSL crash captures; they held synthetic data only.
