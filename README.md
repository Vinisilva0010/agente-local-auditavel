# Agente Local Auditável

Protótipo de um agente que roda na máquina da empresa, lê um documento sem mandá-lo a terceiros, prepara um
lançamento, só muda estado com aprovação humana e deixa prova assinada de cada passo.

**É protótipo.** Só documentos sintéticos. A extração é por regra de rótulos, não há modelo de IA.
Nenhum cliente validou a dor ([desenho e hipóteses](docs/decisoes/0001-validacao-desenho.md)).

## Rodar (Ubuntu 24.04, Linux 6.2+)

```bash
./scripts/dev.sh            # compila, testa o limite do kernel, sobe e imprime o link
./scripts/dev.sh --reset    # arquiva .data e recomeça
```

Precisa de Rust 1.81+ e `build-essential`; se faltar, o script diz o comando. A primeira compilação baixa as
dependências fixadas no `Cargo.lock`. Depois disso o programa não usa internet.

## O limite

- Leitor de documento: processo separado; Landlock só deixa ler a pasta de entrada; seccomp mata qualquer
  chamada fora da lista, inclusive rede.
- Servidor: escuta só em 127.0.0.1; seccomp impede criar conexões; Landlock restringe os arquivos.
- Sem Landlock ABI 3+ e seccomp, não sobe.

## A prova

Cada passo é assinado (Ed25519) e encadeado; o conteúdo do documento não entra. Verificador independente:
`scripts/verificar.py` (o comando completo aparece na tela Auditoria; precisa de `python3-cryptography`).
A chave fica em `~/.local/share/agente-local-auditavel/`.

## O que NÃO protege

- Outro processo do mesmo usuário Linux pode ler a chave e refazer a história.
- Corte do fim do log com o programa parado só aparece comparando um recibo guardado fora.
- O aprovador é um nome declarado, sem autenticação.
- Só `.txt` com "Rótulo: valor". Sem PDF, OCR, planilha.
- Pedido HTTP sem sessão ou de outra origem é recusado, mas não entra na cadeia.

## Desenvolvimento

`./scripts/check.sh` roda segredos, clippy, testes, build e evals. `scripts/gate-visual.mjs` tira os
screenshots (precisa de Playwright, só para desenvolvimento).

[Demo de 90 s](docs/demo-90s.md) · [Piloto](docs/piloto.md) · [Relatório](docs/relatorio.md)
