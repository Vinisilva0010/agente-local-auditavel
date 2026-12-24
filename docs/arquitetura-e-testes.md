# Arquitetura e testes

## Direção inicial
- Rust primeiro para núcleo local, permissões, log assinado e servidor local.
- Interface web local simples, HTML/CSS/TypeScript se necessário, servida pela própria máquina.
- Modelo local opcional por adaptador; demo precisa funcionar sem GPU e sem API externa, com extração determinística ou modelo pequeno local quando disponível. Se algo for simulado, rotular.
- Estado local em pasta ignorada pelo Git. Chave de assinatura fora do repo.

## Contratos que precisam existir antes de espalhar código
- Manifesto de permissão: pastas, ferramentas, ações, expiração, aprovador.
- Pedido de ação: entrada, fontes, saída proposta, risco, estado.
- Registro de prova: hash do anterior, dado usado sem conteúdo sensível, ferramenta, decisão, aprovador, resultado, assinatura.
- Caso de eval: entrada sintética, saída esperada, correção humana, motivo.

## Testes obrigatórios
- Ler pasta proibida falha e registra recusa.
- Ação que muda estado sem aprovação falha.
- Aprovação expirada/revogada falha.
- Documento com instrução maliciosa não vira ordem.
- Log adulterado falha na verificação.
- Correção humana vira eval e regressão é detectada.
- Demo roda offline/sem API externa.
- Comando único Ubuntu abre a interface sem env manual.
