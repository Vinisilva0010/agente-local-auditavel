# Relatório final do protótipo (2026-12-24)

## Entregue
Comando único `./scripts/dev.sh`. Binário Rust com interface web local embutida; verificador separado em Python.

| Fase | Entrega | Prova |
|---|---|---|
| 0 | desenho com hipóteses marcadas e contratos | docs/decisoes/0001-validacao-desenho.md |
| 1 | extração por rótulos com linha-fonte, fixtures sintéticas | src/leitor.rs |
| 2 | Landlock + seccomp, manifesto, aprovação presa ao hash | src/sandbox.rs, src/portao.rs, tests/integracao.rs |
| 3 | log assinado e encadeado, verificador, recibo, auditoria | src/prova.rs, scripts/verificar.py |
| 4 | correção vira eval, promoção sem regressão, contraste e fonte mínima | src/avaliacao.rs, scripts/gate-visual.mjs |
| 5 | demo de 90 s, pacote de piloto | docs/demo-90s.md, docs/piloto.md |

`./scripts/check.sh`: 9 testes de unidade e 13 de integração passam, sem avisos do clippy. A suíte da Fase 4
(14 testes) também passou num namespace sem rede além de loopback.

## Gate visual
Desktop 1440×900 e celular 390×844, sem erro de console, sem pedido externo, sem corte horizontal, contraste AA.
Arquivos locais (PNG não vai para o git): `screenshots/{desktop,celular}-` seguido de
`1-guia`, `2-guia-portao`, `3-incerto`, `4-ataque`, `5-aprovacao`, `6-aprovado`, `7-cadeia`, `8-auditoria`,
`9-adulteracao-e-eval`, com extensão `.png`.

## Revisões independentes
Arquitetura (antes do código), segurança (duas rodadas) e adversário. Principais achados, corrigidos com teste:
lançamentos e manifesto editáveis sem detecção; correção aceitando lixo; leitura sem prova; simulação
indistinguível de ataque na cadeia; log antigo lido como adulterado; arquivo alheio truncável por link.
As correções da segunda rodada passam nos testes mas não foram reatacadas por um revisor.

Sem teste automático: ausência de core dump (conferida à mão no dmesg) e tempo limite do leitor.

## Não feito
- Nenhuma conversa com cliente. Dor, preço e pagador são hipóteses.
- Sem modelo de IA, PDF, OCR ou planilha.
- Aprovador sem autenticação; serviço e chave no mesmo usuário Linux.
- Não testado em máquina Ubuntu limpa nem fora do WSL2.
- `dev.sh` não instala Rust nem compilador (exigiria sudo); imprime o comando.
- Do adversário: cadeia verbosa (dois registros por documento aberto) segue assim.

## Ocorrência no ambiente
Durante a revisão, execuções a partir de `/tmp` foram mortas pelo EDR da máquina ("Execução em diretório
temporário"). Antes da correção, leitores encerrados pelo seccomp geraram capturas de falha do WSL; só
continham dados sintéticos.
