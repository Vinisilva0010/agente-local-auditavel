# Agentes e skills — modo de uso

Skill é procedimento que o agente carrega quando precisa. Subagente é trabalhador em contexto separado que devolve resumo curto. CLAUDE.md guarda só regra sempre verdadeira e curta.

Truques que importam:
- Descrição de subagente curta e com gatilho claro, porque ela consome contexto sempre.
- Ferramenta mínima por papel: revisor sem Edit/Write não “conserta” o próprio achado nem apaga evidência.
- Um escritor por vez; revisores somente leitura podem rodar em paralelo quando independentes.
- Revisor não vê o raciocínio do autor; vê contrato, diff, testes e evidência.
- Handoff curto em arquivo/estado, não conversa gigante.
- Skill de verificação: antes de pronto, rodar app de verdade, screenshot, olhar e corrigir.
- Mapa de funcionalidades e evals das instruções: se uma instrução falha duas vezes, vira teste/checklist, não sermão maior.
- Modelo pelo risco: barato explora/testa, forte decide arquitetura/segurança/adversário.

Papéis: cto-arquitetura, produto-validacao, tech-lead-contratos, construtor, designer-interface, seguranca-privacidade, qa-evals, revisor-adversario.
Skills: agente-local-core, permissoes-limite-executavel, log-prova-assinado, eval-correcao-humana, direcao-arte-cofre-papel, gate-visual, economia-credito-handoff, validacao-piloto.
