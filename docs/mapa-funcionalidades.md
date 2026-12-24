# Mapa de funcionalidades

Atualize a cada marco. Cada linha precisa de prova executável.

| Funcionalidade | Estado | Prova |
|---|---|---|
| Validar desenho antes do código | feito (hipóteses marcadas) | docs/decisoes/0001-validacao-desenho.md |
| Abrir demo local com um comando | feito | ./scripts/dev.sh + URL local |
| Ler documento sintético com fonte por campo | feito | testes em src/leitor.rs (screenshot no gate) |
| Bloquear pasta/ferramenta proibida | feito | tests/integracao.rs + autoteste na partida |
| Aprovar/recusar ação que muda estado | feito | tests/integracao.rs (screenshot no gate) |
| Verificar log assinado e detectar adulteração | feito | scripts/verificar.py + tests/integracao.rs + tela Auditoria |
| Transformar correção humana em eval | feito | src/avaliacao.rs + tests/integracao.rs + tela Auditoria |
| Guia com balões na primeira tela | feito | screenshots/*-1-guia.png via scripts/gate-visual.mjs |
| Demo de 90 s e pacote de piloto | feito (não ensaiado com pessoa) | docs/demo-90s.md, docs/piloto.md |
