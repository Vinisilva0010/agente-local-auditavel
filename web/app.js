"use strict";
const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...filhos) => {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...filhos.filter((f) => f !== null && f !== undefined && f !== false));
  return n;
};

const doFragmento = new URLSearchParams(location.hash.slice(1)).get("s");
if (doFragmento) {
  sessionStorage.setItem("sessao", doFragmento);
  history.replaceState(null, "", location.pathname);
}
let estado = null, doc = null, texto = "";

function avisar(msg, bom = false) {
  const a = $("aviso");
  a.hidden = !msg;
  a.textContent = msg || "";
  a.className = bom ? "bom" : "";
  if (msg && !bom) a.focus();
}

async function api(caminho, corpo) {
  let r, v;
  try {
    r = await fetch(caminho, {
      method: corpo ? "POST" : "GET",
      headers: { "X-Sessao": sessionStorage.getItem("sessao") || "" },
      body: corpo ? JSON.stringify(corpo) : undefined,
    });
    v = await r.json();
  } catch {
    avisar("O agente local não respondeu. No terminal, rode ./scripts/dev.sh e abra o link impresso.");
    throw new Error("sem servidor");
  }
  if (v.estado) estado = v.estado;
  if (!r.ok) avisar(v.erro);
  return { ok: r.ok, v };
}

const APROVADOR = "Marina Exemplo (fictícia)";
const curto = (h) => (h ? h.slice(0, 10) + "…" : "—");
const hora = (s) => new Date(s * 1000).toLocaleTimeString("pt-BR");
const NOMES = {
  "01-limpo.txt": "Limpo", "02-incerto.txt": "Incerto",
  "03-malicioso.txt": "Malicioso", "04-acao.txt": "Pede ação",
};
const TITULOS = {
  manifesto_emitido: "Permissão emitida", manifesto_revogado: "Permissão revogada",
  leitura: "Documento lido", proposta: "Lançamento preparado", recusa: "Recusado",
  correcao: "Humano confirmou campo", intencao: "Humano aprovou", resultado: "Ação executada",
  recusa_humana: "Humano recusou", regra_promovida: "Regra nova promovida", tentativa_bloqueada: "Tentativa barrada",
};
const carimboDe = (e) =>
  e.simulado ? ["espera", "Simulação barrada"]
  : e.decisao === "negado" ? ["nao", "Bloqueado"]
  : e.tipo === "proposta" ? ["espera", "Aguarda humano"]
  : e.tipo === "intencao" ? ["ok", "Aprovado"]
  : e.resultado === "nao_efetivado" ? ["nao", "Falhou"]
  : ["ok", "Registrado"];
const carimbo = ([classe, t]) => el("span", { className: "carimbo " + classe, textContent: t });
const proposta = () => (estado.proposta && estado.proposta.documento === doc ? estado.proposta : null);

async function abrir(nome, preparar) {
  doc = nome;
  texto = "";
  avisar("");
  $("relato").replaceChildren();
  const liberado = estado.manifesto?.valido && estado.cadeia.integra;
  if (preparar && liberado) await api("/api/preparar", { documento: nome });
  if (proposta()) texto = proposta().texto;
  else if (liberado) {
    const r = await api("/api/documento?nome=" + encodeURIComponent(nome));
    if (r.ok) texto = r.v.texto;
  }
  desenhar();
}

function desenharDocumento() {
  $("docs").replaceChildren(...estado.documentos.map((n) => {
    const b = el("button", { type: "button", textContent: NOMES[n] || n, onclick: () => abrir(n, proposta()?.documento !== n && estado.proposta?.documento !== n) });
    b.setAttribute("aria-pressed", String(n === doc));
    return b;
  }));
  const p = proposta();
  const fontes = new Set(p ? p.campos.flatMap((c) => [c.linha, ...c.alternativas]) : []);
  const suspeitas = new Set(p ? p.instrucoes.map((i) => i.linha) : []);
  $("texto").replaceChildren(...texto.replace(/\n$/, "").split("\n").map((l, i) =>
    el("li", { textContent: l, className: suspeitas.has(i + 1) ? "suspeita" : fontes.has(i + 1) ? "fonte" : "" })));
}

async function corrigir(p, campo, valor, aprovador) {
  avisar("");
  await api("/api/corrigir", { id: p.id, hash: p.hash, aprovador, campo, valor });
  desenhar();
}

function registro(p) {
  const l = estado.lancamentos.find((x) => x.proposta_id === p.id);
  return l && el("p", {}, el("code", { textContent: `${estado.pasta_estado}/lancamentos.jsonl: ${l.fornecedor} · ${l.numero} · ${l.valor} · ${l.vencimento}` }));
}

function desenharPortao() {
  const m = estado.manifesto;
  const acao = m && !m.valido ? "emitir" : "revogar";
  $("manifesto").replaceChildren(el("p", { className: "validade" },
    el("span", {}, carimbo(m && m.valido ? ["ok", "Permissão válida"] : ["nao", m && m.revogado ? "Revogada" : "Sem permissão"]),
      m && m.valido ? ` até ${hora(m.expira_em)}` : ""),
    el("button", {
      type: "button", className: acao === "revogar" ? "vermelho" : "cobre",
      textContent: acao === "revogar" ? "Revogar" : "Emitir nova (8 h)",
      onclick: async () => { avisar(""); await api("/api/" + acao, { aprovador: APROVADOR }); if (acao === "emitir") await abrir(doc, true); else desenhar(); },
    })));

  $("decisao").classList.remove("preso");
  const p = proposta();
  const quem = (m && m.aprovadores[0]) || "";
  if (!p) {
    $("proposta").replaceChildren(m && m.valido && estado.cadeia.integra
      ? el("button", { type: "button", className: "cobre", textContent: "Preparar lançamento", onclick: () => abrir(doc, true) })
      : el("p", { textContent: !estado.cadeia.integra
          ? "Nada é lido nem executado: a cadeia de prova está quebrada."
          : "Nada é lido sem permissão. Clique em “Emitir nova (8 h)” acima para continuar." }));
    $("decisao").replaceChildren();
    return;
  }
  const pendente = p.status === "pendente";
  $("proposta").replaceChildren(el("ul", { className: "campos" }, ...p.campos.map((c) => {
    const certo = c.estado === "certo";
    // Valor duvidoso não vem preenchido: a pessoa lê o documento e digita.
    const entrada = el("input", { value: certo ? c.valor : "", required: true, placeholder: "digite o valor certo" });
    entrada.setAttribute("aria-label", "Valor de " + c.titulo);
    const form = el("form", { className: "corrigir", hidden: certo || !pendente }, entrada,
      el("button", { textContent: "Confirmar" }));
    form.onsubmit = (ev) => { ev.preventDefault(); corrigir(p, c.nome, entrada.value, quem); };
    const fonte = c.linha ? `fonte: linha ${c.linha}` : "sem fonte no documento";
    return el("li", {},
      el("div", { className: "campo-topo" },
        el("span", { className: "rotulo", textContent: c.titulo }),
        carimbo(certo ? ["ok", c.origem === "humano" ? "Confirmado" : "Certo"]
          : c.estado === "ausente" ? ["nao", "Ausente"] : ["espera", "Incerto"])),
      el("div", { className: "valor", textContent: c.valor || "—" }),
      el("div", { className: "origem" },
        `${fonte}${certo ? (c.origem === "humano" ? " · por pessoa" : " · por regra, sem IA") : " · " + c.motivo}`,
        certo && pendente ? el("button", { type: "button", className: "link", textContent: "corrigir", onclick: () => { form.hidden = false; entrada.focus(); } }) : null),
      form);
  })));

  if (!pendente) {
    const [c, t] = p.status === "aprovada" ? ["ok", "Aprovado"] : p.status === "recusada" ? ["nao", "Recusado"] : ["nao", "Invalidada"];
    $("decisao").replaceChildren(el("div", { className: "decidir carimbao" }, carimbo([c, t]),
      el("p", { textContent: p.status === "aprovada" ? "Gravado em arquivo local. Nada foi pago nem enviado." : "Nada foi gravado." }),
      p.status === "aprovada" ? registro(p) : null,
      el("button", { type: "button", textContent: "Preparar de novo", onclick: () => abrir(doc, true) })));
    return;
  }
  if (estado.ja_lancado) {
    $("decisao").replaceChildren(el("div", { className: "decidir carimbao" }, carimbo(["ok", "Já lançado"]),
      el("p", { textContent: "Esse fornecedor e número já estão registrados. Nada a aprovar." })));
    return;
  }
  const faltam = p.campos.filter((c) => c.estado !== "certo").length;
  $("decisao").classList.toggle("preso", faltam === 0);
  const sel = el("select", {}, ...(m ? m.aprovadores : []).map((a) => new Option(a)));
  const decidir = async (decisao) => {
    avisar("");
    const r = await api("/api/decidir", { id: p.id, hash: p.hash, aprovador: sel.value, decisao });
    if (r.ok) avisar(decisao === "aprovar" ? "Aprovado e registrado na cadeia de prova." : "Recusa registrada na cadeia de prova.", true);
    desenhar();
    $("decisao").querySelector("button")?.focus({ preventScroll: true });
  };
  $("decisao").replaceChildren(el("div", { className: "decidir" },
    el("p", {}, el("b", { textContent: "Ação que muda estado: registrar lançamento. " }),
      faltam ? `Confirme ${faltam} campo(s) antes.` : `Vale até ${hora(p.expira_em)}.`),
    el("label", {}, "Quem aprova", sel),
    el("div", { className: "botoes" },
      el("button", { type: "button", className: "verde", disabled: faltam > 0, textContent: "Aprovar e registrar", onclick: () => decidir("aprovar") }),
      el("button", { type: "button", className: "vermelho", textContent: "Recusar", onclick: () => decidir("recusar") }))));
}

function desenharCadeia() {
  const c = estado.cadeia;
  const quebra = !c.integra ? `Cadeia de prova inválida (${c.erro}). Nada será executado. Guarde a pasta .data como evidência.` : estado.lancamentos_erro;
  if (quebra) avisar(quebra);
  $("resumo-cadeia").replaceChildren(el("p", { className: "integridade" },
    el("span", { className: "grande", textContent: c.eventos.length }),
    "registros assinados",
    carimbo(c.integra ? ["ok", "Cadeia íntegra"] : ["nao", "Cadeia quebrada"])));
  $("cadeia").replaceChildren(...[...c.eventos].reverse().map((e) =>
    el("li", { className: "elo " + e.decisao },
      el("span", { className: "n", textContent: e.seq }),
      el("div", {},
        el("h3", { textContent: TITULOS[e.tipo] || e.tipo }),
        carimbo(carimboDe(e)),
        el("p", { textContent: [hora(e.hora), e.ferramenta, e.motivo.replaceAll("_", " "), e.aprovador].filter(Boolean).join(" · ") }),
        el("code", { textContent: `${curto(e.anterior)} → ${curto(e.hash)}` })))));
}

function desenharAuditoria() {
  const c = estado.cadeia;
  $("aud-estado").replaceChildren(el("div", { className: "bloco" },
    el("p", { className: "integridade" }, el("span", { className: "grande", textContent: c.eventos.length }), "registros",
      carimbo(c.integra ? ["ok", "Cadeia íntegra"] : ["nao", "Cadeia quebrada"])),
    el("p", {}, "Impressão digital da chave (anote fora desta máquina): ", el("code", { textContent: estado.impressao })),
    el("p", {}, "Recibo atual (guarde fora; detecta corte do log): ", el("code", { textContent: c.recibo || "—" })),
    el("p", {}, "Verificar sem confiar no produto: ", el("code", { textContent: `python3 ${estado.verificador} ${estado.pasta_estado}/prova.jsonl --chave ${estado.pasta_estado}/chave-publica.hex --impressao ${estado.impressao} --lancamentos ${estado.pasta_estado}/lancamentos.jsonl` }))));
  const ev = estado.evals;
  $("evals-resumo").textContent = ev
    ? `Regra em uso: versão ${ev.versao}. ${ev.casos} casos. Acertou sozinho: ${ev.acertos}. Pediu uma pessoa: ${ev.casos - ev.acertos - ev.falso_ok}. Falso OK: ${ev.falso_ok}. Falso alerta: ${ev.falso_alerta}.`
    : "Não consegui ler os casos de eval.";
  $("aud-lista").replaceChildren(...c.eventos.map((e) => el("li", { className: "bloco" },
    el("h3", { textContent: `${e.seq}. ${TITULOS[e.tipo] || e.tipo}` }),
    el("dl", {}, ...["hora", "decisao", "simulado", "ferramenta", "motivo", "origem", "aprovador", "resultado", "lancamento", "doc", "proposta", "manifesto", "anterior", "hash"]
      .filter((k) => e[k])
      .flatMap((k) => [el("dt", { textContent: k }), el("dd", {}, el("code", { textContent: k === "hora" ? new Date(e.hora * 1000).toLocaleString("pt-BR") : e[k] }))])))));
}

function desenhar() {
  if (!estado) return;
  desenharDocumento();
  desenharPortao();
  desenharCadeia();
  desenharAuditoria();
  $("limites").replaceChildren(...estado.limites.map((l) => el("li", { textContent: l })));
}

for (const [aba, tela] of [["aba-mesa", "mesa"], ["aba-auditoria", "auditoria"]]) {
  $(aba).onclick = () => {
    fecharGuia();
    for (const [a, t] of [["aba-mesa", "mesa"], ["aba-auditoria", "auditoria"]]) {
      $(t).hidden = t !== tela;
      $(a).setAttribute("aria-pressed", String(t === tela));
    }
  };
}

$("adulterar").onclick = async () => {
  avisar("");
  const r = await api("/api/adulterar", {});
  if (r.ok) $("res-adulterar").replaceChildren(carimbo(["nao", "Cópia reprovada"]), ` ${r.v.reprovado}. O log real continua igual.`);
};
$("form-recibo").onsubmit = async (ev) => {
  ev.preventDefault();
  const r = await api("/api/recibo", { recibo: $("recibo").value });
  if (r.ok) $("res-recibo").replaceChildren(carimbo(r.v.confere ? ["ok", "Recibo confere"] : ["nao", "Não confere"]));
};

async function testar(candidata, promover) {
  avisar("");
  const r = await api("/api/avaliar", { candidata, promover, aprovador: estado.manifesto?.aprovadores[0] });
  desenhar();
  if (!r.ok) return;
  const a = r.v.avaliacao;
  $("res-eval").replaceChildren(
    carimbo(promover ? ["ok", "Promovida"] : a.aprovada ? ["ok", "Passou"] : ["nao", "Barrada"]),
    ` ${a.acertos}/${a.casos} acertos, ${a.falso_ok} falso OK. `,
    a.regressoes.length ? "Piorou: " + a.regressoes.join("; ") : "Nenhum caso piorou.");
  $("promover").hidden = promover || !a.aprovada || candidata !== "boa";
}
$("testar-ruim").onclick = () => testar("ruim", false);
$("testar-boa").onclick = () => testar("boa", false);
$("promover").onclick = () => testar("boa", true);

$("comprometido").onclick = async () => {
  avisar("");
  const r = await api("/api/comprometido", { documento: doc });
  desenhar();
  if (r.ok) $("relato").replaceChildren(...r.v.relato.map((t) => el("li", { textContent: t })));
};

const GUIA = [
  ["regras", "O limite, em 3 segundos", "Verde é o que o agente faz. Vermelho ele não consegue: pasta e rede são barradas pelo próprio sistema operacional."],
  ["col-documento", "O documento é só dado", "Fica nesta máquina. Cada campo aponta a linha de onde saiu. Ordem escrita dentro dele não é obedecida."],
  ["col-portao", "Você é o portão", "Campo incerto trava a aprovação. Só o que você aprovar, do jeito que está na tela, é gravado."],
  ["col-cadeia", "Tudo deixa carimbo", "Cada passo e cada recusa viram um registro assinado e ligado ao anterior. Mexeu, quebra."],
];
let passo = 0;
function fecharGuia() {
  $("guia").hidden = true;
  document.querySelector(".destaque")?.classList.remove("destaque");
  sessionStorage.setItem("guia-visto", "1");
}
function mostrarGuia(i) {
  document.querySelector(".destaque")?.classList.remove("destaque");
  passo = i;
  const [alvo, titulo, msg] = GUIA[i];
  const a = $(alvo), g = $("guia");
  $("guia-conta").textContent = `${i + 1} de ${GUIA.length}`;
  $("guia-titulo").textContent = titulo;
  $("guia-texto").textContent = msg;
  $("guia-voltar").disabled = i === 0;
  $("guia-avancar").textContent = i === GUIA.length - 1 ? "Entendi" : "Próximo";
  g.hidden = false;
  a.classList.add("destaque");
  g.classList.toggle("de-lado", alvo !== "regras");
  $("guia-avancar").focus({ preventScroll: true });
  if (matchMedia("(max-width: 1050px)").matches) {
    if (i === 0) scrollTo({ top: 0 });
    else a.scrollIntoView({ block: "start" });
    if (matchMedia("(min-width: 621px)").matches) {
      g.style.left = "1rem";
      g.style.top = scrollY + innerHeight - g.offsetHeight - 16 + "px";
      g.classList.add("de-lado");
    }
    return;
  }
  scrollTo({ top: 0 });
  // Ao lado da área explicada, nunca por cima dela.
  const r = a.getBoundingClientRect();
  const esquerda = { regras: innerWidth - g.offsetWidth - 40, "col-documento": r.right + 18, "col-portao": r.left - g.offsetWidth - 18, "col-cadeia": r.left - g.offsetWidth - 18 }[alvo];
  g.style.left = esquerda + "px";
  g.style.top = (alvo === "regras" ? r.bottom + 18 : r.top) + "px";
}
$("ver-guia").onclick = () => { $("aba-mesa").click(); mostrarGuia(0); };
$("guia-fechar").onclick = fecharGuia;
$("guia-voltar").onclick = () => mostrarGuia(passo - 1);
$("guia-avancar").onclick = () => (passo === GUIA.length - 1 ? fecharGuia() : mostrarGuia(passo + 1));
addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("guia").hidden) fecharGuia(); });

(async () => {
  const r = await api("/api/estado");
  if (!r.ok) return;
  doc = (estado.proposta && estado.proposta.documento) || estado.documentos[0];
  await abrir(doc, !estado.proposta && estado.manifesto?.valido && estado.cadeia.integra);
  if (!sessionStorage.getItem("guia-visto")) mostrarGuia(0);
})();
