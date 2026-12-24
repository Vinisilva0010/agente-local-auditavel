# Auditable Local Agent

A prototype agent that runs on the company's machine, reads a document without sending it to third parties,
prepares an entry, changes state only with human approval, and leaves signed proof of every step.

**It is a prototype.** Synthetic documents only. Extraction is rule-based on labels; there is no AI model.
No customer has validated the pain ([design and hypotheses](docs/decisoes/0001-validacao-desenho.md)).

## Run (Ubuntu 24.04, Linux 6.2+)

```bash
./scripts/dev.sh            # builds, tests the kernel limit, starts, and prints the link
./scripts/dev.sh --reset    # archives .data and starts over
```

Needs Rust 1.81+ and `build-essential`; if missing, the script prints the command. The first build downloads
the dependencies pinned in `Cargo.lock`. After that the program does not use the internet.

## The limit

- Document reader: separate process; Landlock only lets it read the inbox folder; seccomp kills any system
  call outside the allow list, network included.
- Server: listens on 127.0.0.1 only; seccomp stops it from creating connections; Landlock restricts its files.
- Without Landlock ABI 3+ and seccomp, it does not start.

## The proof

Every step is signed (Ed25519) and chained; document content is never included. Independent verifier:
`scripts/verify.py` (the full command is shown on the Audit screen; needs `python3-cryptography`).
The key lives in `~/.local/share/agente-local-auditavel/`.

## What it does NOT protect against

- Another process of the same Linux user can read the key and rewrite history.
- Truncation of the end of the log while the program is stopped only shows up by comparing a receipt kept elsewhere.
- The approver is a declared name, with no authentication.
- `.txt` with "Label: value" lines only. No PDF, OCR, or spreadsheets.
- An HTTP request without a session or from another origin is refused but not added to the chain.

## Development

`./scripts/check.sh` runs secret scanning, clippy, tests, build, and evals. `scripts/gate-visual.mjs` takes the
screenshots (needs Playwright, development only).

[90-second demo](docs/demo-90s.md) · [Pilot](docs/pilot.md) · [Report](docs/report.md)
