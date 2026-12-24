# Auditable Local Agent

A local agent that reads a document without sending it to a third party, prepares an entry, records it only after a
person approves, and leaves signed proof of each step.

> **Prototype, not production software.** It runs on synthetic documents only, has no AI model yet, and no customer
> has validated the problem it is meant to solve.

![Desktop: a synthetic payment request on the left, the permission gate in the center, the signed proof chain on the right](docs/images/desktop-desk.png)

<p>
  <img src="docs/images/mobile-guide.png" width="300" alt="Mobile: what the agent can and cannot do, with the guide balloon open">
  <img src="docs/images/mobile-approval.png" width="300" alt="Mobile: each field with its source line and the approve and refuse buttons">
</p>

Screenshots of the real interface, taken by [`scripts/gate-visual.mjs`](scripts/gate-visual.mjs).

## Run it

On Ubuntu 24.04 (Linux 6.2 or newer), from the repository folder:

```bash
./scripts/dev.sh
```

Open the link it prints. `Ctrl+C` stops it; `./scripts/dev.sh --reset` archives the data folder and starts over.

It needs Rust 1.81+ and `build-essential` already installed. If one is missing, the script prints the command to
install it. The first run downloads the dependencies pinned in `Cargo.lock`; the running program makes no outbound
connections. It has been run under WSL2, **not yet on a clean Ubuntu machine**.

## What is real

- **Kernel limit.** A separate reader process can read only the inbox folder (Landlock) and is killed if it makes a
  system call outside its allow list, networking included (seccomp). The server cannot open outbound connections.
  Both are checked at every start; if the kernel cannot enforce them, the program does not start.
- **Approval gate.** An approval is bound to a hash of exactly what was on screen and works once. It is refused if the
  permission expired or was revoked, or the document changed. Uncertain and missing fields block it.
- **Signed proof.** Reads, proposals, corrections, approvals, and refusals are signed (Ed25519) and hash-chained.
  Document content is not written to the log.
- **Independent check.** [`scripts/verify.py`](scripts/verify.py) verifies the chain without using product code.
- **Extraction.** Deterministic rules over `Label: value` lines, showing the source line of each value. It is real
  code, but it is **not AI**.
- **Corrections as tests.** A human correction becomes a local eval case; a candidate rule that does worse on any
  case cannot be promoted.

## What is mock or simulated

| In the demo | What it actually is |
|---|---|
| Payment requests, suppliers, amounts | Invented fixtures in `fixtures/` |
| "Marina Example", the approver | A fictional name chosen from a list; **no authentication** |
| "Record entry" | A line in a local file; no accounting or payment system is connected |
| "Simulate compromised agent" | A scripted attempt, not a real attacker. The kernel denials it triggers are real, and the chain marks them as simulated |
| "Pay" and "send email" being refused | Those tools do not exist; the gate refuses names that are not in the permission manifest |
| The two candidate rules on the Audit screen | Fixed examples, not learned from your corrections |

![Desktop: a malicious instruction marked as ignored, and the simulated attempts blocked and recorded](docs/images/desktop-blocked.png)

## Proof and tests

```bash
./scripts/check.sh    # secret scan, clippy, 9 unit and 13 integration tests, release build, evals
```

The integration tests start the real binary and attack it over HTTP. All 22 tests also passed in a network namespace
with only loopback.

| Claim | Where it is tested |
|---|---|
| The reader cannot reach the forbidden folder or the network | startup self-test; `malicious_document_reaches_nothing_even_with_a_compromised_agent` |
| No approval, no state change; no replay or swapped proposal | `approval_works_once_and_only_for_what_was_shown` |
| Doubtful or invalid values do not pass | `uncertain_field_blocks_until_a_human_confirms`, `invalid_correction_is_refused_and_reading_leaves_proof` |
| Revocation and tampering are caught | `revoked_tampered_or_changed_document_does_not_run`, `rewritten_manifest_does_not_restore_a_revoked_permission` |
| Edited logs and entries are detected | `independent_verifier_passes_and_fails_on_tampering_and_truncation`, `edited_or_deleted_entry_is_detected_and_blocks` |
| A regression is not promoted | `correction_becomes_an_eval_and_a_regression_is_not_promoted` |

To verify a log yourself after using the demo (needs `python3-cryptography`), with the key fingerprint printed at
startup:

```bash
python3 scripts/verify.py .data/state/proof.jsonl \
  --key .data/state/public-key.hex \
  --fingerprint <fingerprint> \
  --entries .data/state/entries.jsonl
```

## Limits

- Another process running as the same Linux user can read the signing key, forge an approval, or rewrite history. The
  key lives in `~/.local/share/auditable-local-agent/`.
- Cutting records off the end of the log while the program is stopped is only detected by comparing with a receipt you
  kept elsewhere.
- Plain `.txt` only. No PDF, OCR, or spreadsheets. Amounts are `R$ 1.234,56` and dates `dd/mm/yyyy`.
- Requests without a valid session or origin are refused but not added to the chain.
- No independent review has covered the latest security fixes or the translation to English.

## Next validation step

The product hypothesis is untested. Before building more:

1. Hold 5 conversations about the last time a sensitive document stalled work
   ([interview script](docs/decisoes/0001-validacao-desenho.md)).
2. Get one person to set aside 30 anonymized documents and a date to measure. The documents stay on their machine.
3. Compare review time with manual entry. The [pilot plan](docs/pilot.md) sets the bar at 40% faster.

If nobody describes a concrete loss or commits to a date, the project's own kill criteria say to pause.

## More

[Design and hypotheses](docs/decisoes/0001-validacao-desenho.md) · [90-second demo](docs/demo-90s.md) ·
[Pilot plan](docs/pilot.md) · [Build report](docs/report.md) · [Security rules](SECURITY.md)
