# Agents and skills — how to use them

A skill is a procedure the agent loads when needed. A subagent is a worker in a separate context that returns a short summary. CLAUDE.md holds only short, always-true rules.

Tricks that matter:
- Short subagent descriptions with a clear trigger, because they always consume context.
- Minimum tools per role: a reviewer without Edit/Write cannot "fix" its own finding or erase evidence.
- One writer at a time; read-only reviewers may run in parallel when independent.
- The reviewer does not see the author's reasoning; it sees the contract, diff, tests, and evidence.
- Short handoffs in files/state, not giant conversations.
- Verification skill: before done, run the real app, screenshot, look, and fix.
- Feature map and instruction evals: if an instruction fails twice, it becomes a test/checklist, not a longer sermon.
- Model by risk: cheap explores/tests, strong decides architecture/security/adversarial review.

Roles: cto-arquitetura, produto-validacao, tech-lead-contratos, construtor, designer-interface, seguranca-privacidade, qa-evals, revisor-adversario.
Skills: agente-local-core, permissoes-limite-executavel, log-prova-assinado, eval-correcao-humana, direcao-arte-cofre-papel, gate-visual, economia-credito-handoff, validacao-piloto.
