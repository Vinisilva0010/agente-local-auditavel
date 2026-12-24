# Validação de desenho — Fase 0

Feche isto antes de código de produto. Não invente cliente, dor ou preço.

## Mecanismo
Agente local lê documento sensível sem nuvem de terceiro, prepara tarefa estreita, pede aprovação humana para mudar estado, respeita permissão executável por pasta/ferramenta e grava prova assinada de dado, ferramenta, aprovador e resultado.

## Perguntas que precisam de resposta escrita
- Usuário nomeado da demo e quem paga no piloto.
- Última dor cara: documento sensível travou trabalho ou foi para nuvem sem controle; tempo e risco.
- Tarefa estreita do MVP: entrada, saída, fonte ao lado de cada campo, incerteza marcada.
- Conta aberta: tempo manual, tempo de revisão, custo de implantação/mensalidade como hipótese, critério de piloto pago.
- Limite executável: pastas legíveis, ferramentas permitidas, ações proibidas, aprovação humana, expiração de permissão.
- Prova: o que entra no log assinado, o que nunca entra, como cliente verifica sem confiar no fornecedor.
- Eval: correção humana vira caso; versão nova só entra se passar nos casos antigos.
- Concorrente: IA privada de grande fornecedor, ferramenta de nuvem com DPA, processo manual. Defesa é prova + permissão executável + eval do cliente, não modelo.
- Fraude/abuso: documento com instrução maliciosa, agente tentando ler pasta proibida, aprovação falsa, log adulterado, saída de rede escondida.
- Critério de matar/pausar: implantação não repetível, hardware do cliente não roda tarefa estreita, revisão não é mais rápida que manual, ou dor é só “queria usar IA”.

## Demo sintética mínima
Documentos fictícios, sem dado real: um limpo, um com campo incerto, um tentando mandar o agente ler pasta proibida, um pedindo ação que muda estado. A tela mostra documento, portão de permissão, aprovação/recusa e cadeia de prova assinada.
