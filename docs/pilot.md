# Pilot package (hypothetical proposal, not yet offered to anyone)

## What is tested
One flow, one kind of text document, one customer Linux machine, 4 weeks.
Question: is reviewing with a source and a gate faster than typing, with no false OK on amount and due date?

## Prerequisites (they block the pilot)
- [ ] Extractor for the customer's real format (PDF/OCR or local model). Today: labeled text only.
- [ ] Separate system user for the service and the key.
- [ ] Approver authentication.
- [ ] Chain receipt sent daily to a place the machine operator does not control.
- [ ] Real destination for the entry (today: a local file).
- [ ] Measurement documents stay on the customer's machine. Nothing comes to the repository.

## Measurement
30 documents to start (report counts); ~300 critical fields to claim false OK < 1%.
| Metric | How to measure | Continue if |
|---|---|---|
| Manual time per document | stopwatch, 10 documents first | baseline |
| Review time | from proposal to approval | at least 40% lower |
| False OK (amount, due date) | second-person check | < 1 in 100 |
| Setup | clock | ≤ 1 day, no per-customer code |

## Minimum commitment
A set date, a named approver, documents set aside, a setup fee [H, amount to be set by the owner].

## Kill or pause
Criteria in docs/decisoes/0001-validacao-desenho.md.

## Conversation log
| Date | Role (no name) | Last costly pain | Volume/month | Minutes | Commitment |
|---|---|---|---|---|---|
| — | — | no conversation yet | — | — | — |
