# Architecture and tests

## Initial direction
- Rust first for the local core, permissions, signed log, and local server.
- Simple local web interface, HTML/CSS/TypeScript if needed, served by the machine itself.
- Optional local model via an adapter; the demo must work without a GPU and without an external API, with deterministic extraction or a small local model when available. If anything is simulated, label it.
- Local state in a Git-ignored folder. Signing key outside the repo.

## Contracts that must exist before spreading code
- Permission manifest: folders, tools, actions, expiry, approver.
- Action request: input, sources, proposed output, risk, state.
- Proof record: previous hash, data used without sensitive content, tool, decision, approver, result, signature.
- Eval case: synthetic input, expected output, human correction, reason.

## Mandatory tests
- Reading a forbidden folder fails and records the refusal.
- A state-changing action without approval fails.
- Expired/revoked approval fails.
- A document with a malicious instruction does not become an order.
- A tampered log fails verification.
- A human correction becomes an eval and regression is detected.
- The demo runs offline / with no external API.
- The Ubuntu one-command run opens the interface with no manual env.
