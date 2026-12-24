---
name: eval-correcao-humana
description: Como transformar correção humana em caso de eval, medir falso OK/falso alerta e bloquear regressão antes de nova versão.
---

# eval-correcao-humana

Como transformar correção humana em caso de eval, medir falso OK/falso alerta e bloquear regressão antes de nova versão.

Regras:
- Leia só o necessário da fase e registre estado em PROGRESS.md ou docs/decisoes.
- Não invente cliente, receita, validação ou prova. Simulado precisa de rótulo.
- Sem segredo, dado real ou chamada externa por padrão.
- Entregue evidência curta: arquivo, teste, screenshot ou transação local quando aplicável.
- Se falhar duas vezes do mesmo jeito, transforme em checklist/teste antes de gastar mais crédito.
