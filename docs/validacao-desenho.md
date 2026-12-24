# Design validation — Phase 0

Close this before product code. Do not invent customers, pain, or price.

## Mechanism
A local agent reads sensitive documents without a third-party cloud, prepares a narrow task, asks for human approval to change state, respects executable per-folder/tool permissions, and records signed proof of data, tool, approver, and result.

## Questions that need written answers
- Named demo user and who pays in the pilot.
- Last costly pain: a sensitive document stalled work or went to an uncontrolled cloud; time and risk.
- Narrow MVP task: input, output, source beside every field, uncertainty marked.
- Open math: manual time, review time, setup/monthly cost as a hypothesis, paid-pilot criteria.
- Executable limit: readable folders, allowed tools, forbidden actions, human approval, permission expiry.
- Proof: what goes into the signed log, what never goes in, how the customer verifies without trusting the vendor.
- Eval: a human correction becomes a case; a new version only ships if it passes the old cases.
- Competitor: big-vendor private AI, cloud tool with a DPA, manual process. The defense is proof + executable permission + customer evals, not the model.
- Fraud/abuse: document with a malicious instruction, agent trying to read a forbidden folder, fake approval, tampered log, hidden network egress.
- Kill/pause criteria: setup is not repeatable, customer hardware cannot run the narrow task, review is not faster than manual, or the pain is only "wanted to use AI".

## Minimum synthetic demo
Fictional documents, no real data: one clean, one with an uncertain field, one trying to make the agent read a forbidden folder, one requesting a state-changing action. The screen shows the document, the permission gate, approval/refusal, and the signed proof chain.
