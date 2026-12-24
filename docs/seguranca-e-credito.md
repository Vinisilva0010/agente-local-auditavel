# Security and credit

## Language and commits — hard rules, no exceptions
**Everything in English.** Code identifiers and comments where sensible, UI copy, docs, commit messages, PR title/body, issues, logs shown to the user, and the final report. Portuguese only when quoting the user or a customer verbatim, or in a clearly labeled PT-BR customer-facing copy file.
**Constant commits.** Commit after each small verified step, before risky or long work, at every phase gate, and whenever tests pass. Push after each milestone commit. Never accumulate a huge uncommitted diff. Commit messages in English, imperative mood. Update PROGRESS.md in the same commit whenever state changes.

## Security
Public repo means public forever. No secrets, keys, tokens, passwords, real documents, personal data, or information from other projects. Synthetic fixtures only. Official dependencies with pinned versions and a lockfile. No curl | sh. No external calls by default. Logs without sensitive content. Minimum permission per tool and folder.

## Credit
One orchestrator, one builder at a time, read-only reviewers. A subagent only when it isolates noise or creates independent review. Handoff: 60 lines maximum. State in files: PROGRESS.md and docs/decisoes. Short agent descriptions; detail in the body. Preload at most 1 skill per subagent. Cheap model for exploration/mechanical QA; strong model only for architecture, security, and milestone adversarial review.
Targeted tests during work; full suite/build at closing. Desktop/mobile screenshots at the visual gate. If usage gets tight, checkpoint commit and PROGRESS.md updated.
