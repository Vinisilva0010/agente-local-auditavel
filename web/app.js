"use strict";
const $ = (id) => document.getElementById(id);
const api = async (u) => (await fetch(u)).json();
async function ler(nome) {
  const r = await api("/api/ler?nome=" + encodeURIComponent(nome));
  $("texto").textContent = r.texto;
  $("campos").replaceChildren(...r.leitura.campos.flatMap((c) => {
    const dt = document.createElement("dt"), dd = document.createElement("dd");
    dt.textContent = c.titulo;
    dd.textContent = `${c.valor || "—"} (${c.estado}, ${c.motivo})`;
    return [dt, dd];
  }));
}
api("/api/documentos").then((nomes) => {
  $("docs").replaceChildren(...nomes.map((n) => new Option(n)));
  $("docs").onchange = (e) => ler(e.target.value);
  ler(nomes[0]);
});
