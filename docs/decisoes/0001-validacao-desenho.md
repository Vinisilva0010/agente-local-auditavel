# 0001 — Design validation (Phase 0)

Status: approved for a PROTOTYPE. Not approved for sale: no customer conversation has happened.
Everything marked [H] is a hypothesis. Nothing here is a customer, revenue, or testimonial.

## User and payer
- Demo user: "Marina Example", accounts payable analyst. Fictional persona.
- Who pays in the pilot [H]: the controller or finance manager who answers for leaks and wrong payments.
- The finance scenario is a demo vehicle, not a niche decision.

## Pain [H, NOT VALIDATED]
A document with amounts and supplier data cannot go to a cloud AI, so it is typed by hand; or it goes without
control and nobody can prove what left. We have no real "last costly pain". Interview script to get one:
1. When did a sensitive document last stall a task? What stopped, and for how long?
2. Has anyone pasted such a document into a cloud tool? How did you find out?
3. How many per month, how many minutes each, how many come back with errors?
4. Who would need to approve, and what proof does the auditor ask for today?
5. Will you set aside 30 anonymized documents and a date to measure? (commitment = strong signal)

## Narrow MVP task
- Input: one text (.txt) payment request, in an authorized folder.
- Output: 5 fields (supplier, number, amount, due date, cost center), each with its source line and a state
  certain/uncertain/missing; a proposed "record entry" into a local file.
- It does not pay, send, or delete. PDF, OCR, spreadsheets, and AI models are out.
- Deterministic label-based extractor, labeled as such on screen. It is not AI.

## Math [H]
monthly savings = N × (T_manual − T_review) / 60 × hourly_cost
Illustration only: 400 docs, 6 min, 1.5 min, R$ 45/h = 30 h = R$ 1,350/month.
With these numbers, setup plus monthly fee must fit well below R$ 1,350/month; time alone may not pay.
The bet is control plus proof. Price is NOT defined (owner's decision).
Paid pilot [H]: 4 weeks, 1 flow, a set date, a metric agreed beforehand, a setup fee.

## Executable limit
| Item | Rule | Enforced by |
|---|---|---|
| Document reader reads | the inbox folder only | Landlock (kernel), on the reader process |
| Reader network | no socket | seccomp (kernel) |
| Server egress | cannot create a socket or send to a new address | seccomp (kernel); listening only on 127.0.0.1 is the code's job, before the filter |
| Server files | reads the inbox, writes only the state folder | Landlock (kernel) |
| Tools | closed list in the manifest | gate in the server |
| State change | needs human approval bound to the proposal hash, single use | gate |
| Validity | the manifest expires and can be revoked; proposals expire | gate |
| Forbidden | pay, send, delete, leave the folder | the gate refuses and records |
Without Landlock ABI 3+ and seccomp, the program refuses to run (fails closed).

## Proof
- Goes in: sequence, time, event type, tool, decision, coded reason, declared approver, a commitment to the
  document/proposal, the manifest SHA-256, the result, the previous hash, an Ed25519 signature.
- Never goes in: document content, extracted values, correction text, keys, tokens.
- Independent verification: documented format + a Python verifier separate from the product + public key.
- Honest limit: truncating the end of the log is only detected by comparing with a receipt (sequence + hash)
  kept elsewhere. Whoever controls the machine and the key can rewrite everything; an external receipt is the defense.
- The approver is a DECLARED identity in the local session, not authenticated. Real authentication is a pilot requirement.

## Contracts closed after independent review (cto-arquitetura)
1. The server opens the listener on 127.0.0.1 and only then restricts itself (Landlock + seccomp).
2. Reader: seccomp allow list, clean environment, no inherited descriptors, CPU/memory/output limits.
   The server does not trust the reader: it computes the hash and checks every value against its source line.
3. Events carry an "origin": observed by the server (death by SIGSYS) or reported by the reader. The canary-file
   test requires a positive control (readable without the sandbox; fails with it).
4. "Intent" is written and synced before the effect; the effect is idempotent; restart reconciles. If the log
   cannot be written, the action does not happen. Correcting a field creates a new proposal. An
   uncertain/missing field blocks approval.
5. Document and proposal enter the log as commitments with a 32-byte nonce kept outside the log. File names
   never enter. The signature covers the exact bytes, with domain/version. The verifier receives the key
   fingerprint out of band.

Residual risk accepted in the prototype: a process of the same Linux user can read the key or forge approval.
A pilot requires a separate system user and authentication. 30 documents do not prove false OK < 1%: with 30,
report counts only; that claim needs about 300 critical fields with no error.

## Eval
A human correction becomes a local case (synthetic document, field, expected value, reason). A new extraction
rule is promoted only if it passes all old cases. Measure false OK (said certain and was wrong) and false alert.

## Competitor
| Alternative | Where it wins | Where we bet [H] |
|---|---|---|
| Big-vendor private AI | model quality, support | kernel limit + proof the customer can verify |
| Cloud with a DPA | cheap, ready | the document does not leave the machine |
| Manual | zero new risk, already works | reviewing with a source is faster than typing |
The model is not the defense.

## Fraud and abuse (each one becomes a test)
Malicious instruction in a document; reader trying a forbidden folder; symbolic link; approval without a
session, repeated, for a swapped proposal, expired or revoked; a third-party web page calling localhost; an
edited, reordered, or truncated log; hidden network egress.

## Kill or pause criteria
- Review with the product is not at least 40% faster than manual on 30 documents.
- False OK on amount or due date above 1 in 100 (measure on ~300 critical fields).
- Setup takes more than 1 day or needs per-customer code changes.
- The customer's machine cannot run the task.
- In 5 conversations nobody describes a concrete loss or accepts a date to measure ("just wanted to use AI").

## Synthetic demo
clean, uncertain, malicious (asks for a forbidden folder and network), and action (asks for immediate payment).
The kernel refusal is shown by a labeled "simulate a compromised agent" button: the reader is assumed to be
fooled and the kernel denies. Without it the demo would only show an extractor that would never try.

## Decision
Build the prototype. Next product gate (before selling): 5 conversations and 1 dated commitment.
