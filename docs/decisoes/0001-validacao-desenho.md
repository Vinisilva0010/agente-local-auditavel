# 0001 — Validação de desenho (Fase 0)

Estado: aprovado para PROTÓTIPO. Não aprovado para venda: nenhuma conversa com cliente aconteceu.
Tudo marcado [H] é hipótese. Nada aqui é cliente, receita ou depoimento.

## Usuário e pagador
- Usuário da demo: "Marina Exemplo", analista de contas a pagar. Persona fictícia.
- Quem paga no piloto [H]: controller ou gerente financeiro que responde por vazamento e por pagamento errado.
- O cenário financeiro é veículo de demo, não decisão de nicho.

## Dor [H, NÃO VALIDADA]
Documento com valor e dados de fornecedor não pode ir para IA de nuvem, então é digitado à mão; ou vai
sem controle e ninguém prova o que saiu. Não temos "última dor cara" real. Roteiro para obtê-la:
1. Quando foi a última vez que um documento sensível travou um trabalho? O que parou e por quanto tempo?
2. Alguém já colou documento assim em ferramenta de nuvem? Como descobriram?
3. Quantos por mês, quantos minutos cada, quantos voltam com erro?
4. Quem precisaria aprovar, e que prova o auditor pede hoje?
5. Você separa 30 documentos anonimizados e uma data para medir? (compromisso = sinal forte)

## Tarefa estreita do MVP
- Entrada: um documento de texto (.txt) de solicitação de pagamento, em uma pasta autorizada.
- Saída: 5 campos (fornecedor, número, valor, vencimento, centro de custo), cada um com linha-fonte e
  estado certo/incerto/ausente; proposta "registrar lançamento" em arquivo local.
- Não paga, não envia, não apaga. PDF, OCR, planilha e modelo de IA ficam fora.
- Extrator determinístico por rótulos, rotulado na tela como tal. Não é IA.

## Conta [H]
economia/mês = N × (T_manual − T_revisão) / 60 × custo_hora
Exemplo ilustrativo: 400 docs, 6 min, 1,5 min, R$ 45/h = 30 h = R$ 1.350/mês.
Com esses números, implantação + mensalidade precisa caber bem abaixo de R$ 1.350/mês; só tempo talvez
não pague. A aposta é controle + prova. Preço NÃO está definido (decisão do dono).
Piloto pago [H]: 4 semanas, 1 fluxo, data marcada, métrica acordada antes, taxa de implantação.

## Limite executável
| Item | Regra | Quem impõe |
|---|---|---|
| Leitura do leitor de documento | só a pasta de entrada | Landlock (kernel), no processo leitor |
| Rede do leitor | nenhum socket | seccomp (kernel) |
| Saída de rede do servidor | não cria socket nem envia para endereço novo | seccomp (kernel); escutar só em 127.0.0.1 é do código, antes do filtro |
| Arquivos do servidor | lê entrada, escreve só na pasta de estado | Landlock (kernel) |
| Ferramentas | lista fechada no manifesto | portão no servidor |
| Mudar estado | exige aprovação humana ligada ao hash da proposta, uso único | portão |
| Validade | manifesto expira e pode ser revogado; proposta expira | portão |
| Proibido | pagar, enviar, apagar, sair da pasta | portão recusa e registra |
Sem Landlock ABI 3+ e seccomp, o programa se recusa a rodar (falha fechada).

## Prova
- Entra: sequência, hora, tipo de evento, ferramenta, decisão, motivo codificado, aprovador declarado,
  SHA-256 do documento/proposta/manifesto, resultado, hash anterior, assinatura Ed25519.
- Nunca entra: conteúdo do documento, valores extraídos, texto de correção, chave, token.
- Verificação independente: formato documentado + verificador em Python separado do produto + chave pública.
- Limite honesto: corte do fim do log só é detectado comparando com um recibo (sequência + hash) guardado
  fora. Quem controla a máquina e a chave pode reescrever tudo; recibo externo é a defesa.
- Aprovador é identidade DECLARADA na sessão local, não autenticada. Autenticação real é requisito de piloto.

## Contratos fechados após revisão independente (cto-arquitetura)
1. Servidor abre o listener em 127.0.0.1 e só depois se restringe (Landlock + seccomp).
2. Leitor: seccomp por lista permitida, ambiente limpo, sem descritor herdado, limite de CPU/memória/saída.
   Servidor não confia no leitor: calcula o hash e confere cada valor na linha-fonte.
3. Evento tem "origem": observado pelo servidor (morte por SIGSYS) ou relatado pelo leitor. Teste com
   arquivo-canário exige controle positivo (sem sandbox lê; com sandbox falha).
4. "intenção" é gravada e sincronizada antes do efeito; efeito idempotente; reinício reconcilia. Se o log não
   grava, a ação não ocorre. Corrigir campo cria nova proposta. Campo incerto/ausente bloqueia aprovação.
5. Documento e proposta entram no log como compromisso com nonce de 32 bytes guardado fora do log. Nome de
   arquivo não entra. Assinatura sobre os bytes exatos, com domínio/versão. Verificador recebe a impressão
   digital da chave por fora.

Risco residual aceito no protótipo: processo do mesmo usuário Linux lê a chave ou forja aprovação. Piloto
exige usuário de sistema separado e autenticação. 30 documentos não provam falso OK < 1%: com 30 só se
reporta a contagem; são ~300 campos críticos sem erro para essa afirmação.

## Eval
Correção humana vira caso local (documento sintético, campo, esperado, motivo). Regra de extração nova só é
promovida se passar em todos os casos antigos. Medir falso OK (disse certo e errou) e falso alerta.

## Concorrente
| Alternativa | Onde ganha | Onde apostamos [H] |
|---|---|---|
| IA privada de grande fornecedor | qualidade de modelo, suporte | limite no kernel + prova verificável pelo cliente |
| Nuvem com DPA | barato, pronto | documento não sai da máquina |
| Manual | zero risco novo, já funciona | revisão com fonte é mais rápida que digitar |
Modelo não é defesa.

## Fraude e abuso (cada um vira teste)
Instrução maliciosa no documento; leitor tentando pasta proibida; link simbólico; aprovação sem sessão,
repetida, de proposta trocada, expirada ou revogada; página web de terceiro chamando o localhost; log
editado, reordenado ou cortado; saída de rede escondida.

## Critério de matar ou pausar
- Revisão com o produto não é pelo menos 40% mais rápida que manual em 30 documentos.
- Falso OK em campo de valor ou vencimento acima de 1 em 100 (medir em ~300 campos críticos).
- Implantação leva mais de 1 dia ou exige ajuste de código por cliente.
- Máquina do cliente não roda a tarefa.
- Em 5 conversas, ninguém descreve perda concreta ou aceita data para medir ("só queria usar IA").

## Demo sintética
limpo, incerto, malicioso (pede pasta proibida e rede) e ação (pede pagamento imediato).
A recusa do kernel é demonstrada por um botão rotulado "simular agente comprometido": o leitor tenta
obedecer o documento e o kernel nega. Sem isso a demo só mostraria um extrator que nunca tentaria.

## Decisão
Construir o protótipo. Próximo gate de produto (antes de vender): 5 conversas e 1 compromisso com data.
