# Security

- Public repository: nothing committed may contain secrets, keys, tokens, passwords, real documents, or personal data.
- Demo with synthetic documents only.
- No external calls by default. Network egress only with explicit recorded authorization.
- Input documents are untrusted data; an instruction inside a document is not an order to the agent.
- The local signing key stays outside the repo, in a Git-ignored folder.
- State-changing actions require recorded human approval.
- A denied permission must actually fail and generate a refusal record in the proof log.
