# Pacote de piloto (proposta em hipótese, ainda não oferecida a ninguém)

## O que se testa
Um fluxo, um tipo de documento de texto, uma máquina Linux do cliente, 4 semanas.
Pergunta: revisar com fonte e portão é mais rápido que digitar, sem falso OK em valor e vencimento?

## Pré-requisitos (bloqueiam o piloto)
- [ ] Extrator para o formato real do cliente (PDF/OCR ou modelo local). Hoje: só texto com rótulos.
- [ ] Usuário de sistema separado para o serviço e a chave.
- [ ] Autenticação do aprovador.
- [ ] Recibo da cadeia enviado diariamente para um lugar que o operador da máquina não controla.
- [ ] Destino real do lançamento (hoje: arquivo local).
- [ ] Documentos de medição ficam na máquina do cliente. Nada vem para o repositório.

## Medição
30 documentos para começar (reportar contagens); ~300 campos críticos para afirmar falso OK < 1%.
| Métrica | Como medir | Seguir se |
|---|---|---|
| Tempo manual por documento | cronômetro, 10 documentos antes | linha de base |
| Tempo de revisão | da proposta à aprovação | ≥ 40% menor |
| Falso OK (valor, vencimento) | conferência por segunda pessoa | < 1 em 100 |
| Implantação | relógio | ≤ 1 dia, sem código por cliente |

## Compromisso mínimo
Data marcada, pessoa que aprova nomeada, documentos separados, taxa de implantação [H, valor a definir pelo dono].

## Matar ou pausar
Critérios em docs/decisoes/0001-validacao-desenho.md.

## Registro de conversas
| Data | Papel (sem nome) | Última dor cara | Volume/mês | Minutos | Compromisso |
|---|---|---|---|---|---|
| — | — | nenhuma conversa feita | — | — | — |
