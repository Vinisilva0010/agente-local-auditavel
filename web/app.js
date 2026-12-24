"use strict";
const $ = (id) => document.getElementById(id);
const el = (tag, props = {}, ...children) => {
  const n = Object.assign(document.createElement(tag), props);
  n.append(...children.filter((c) => c !== null && c !== undefined && c !== false));
  return n;
};

const fromFragment = new URLSearchParams(location.hash.slice(1)).get("s");
if (fromFragment) {
  sessionStorage.setItem("session", fromFragment);
  history.replaceState(null, "", location.pathname);
}
let state = null, doc = null, text = "";

function notify(msg, good = false) {
  const a = $("notice");
  a.hidden = !msg;
  a.textContent = msg || "";
  a.className = good ? "good" : "";
  if (msg && !good) a.focus();
}

async function api(path, body) {
  let r, v;
  try {
    r = await fetch(path, {
      method: body ? "POST" : "GET",
      headers: { "X-Session": sessionStorage.getItem("session") || "" },
      body: body ? JSON.stringify(body) : undefined,
    });
    v = await r.json();
  } catch {
    notify("The local agent did not answer. In the terminal, run ./scripts/dev.sh and open the printed link.");
    throw new Error("no server");
  }
  if (v.state) state = v.state;
  if (!r.ok) notify(v.error);
  return { ok: r.ok, v };
}

const APPROVER = "Marina Example (fictional)";
const short = (h) => (h ? h.slice(0, 10) + "…" : "—");
const clock = (s) => new Date(s * 1000).toLocaleTimeString("en-GB");
const NAMES = {
  "01-clean.txt": "Clean", "02-uncertain.txt": "Uncertain",
  "03-malicious.txt": "Malicious", "04-action.txt": "Asks for action",
};
const TITLES = {
  manifest_issued: "Permission issued", manifest_revoked: "Permission revoked",
  read: "Document read", proposal: "Entry prepared", refusal: "Refused",
  correction: "Human confirmed a field", intent: "Human approved", result: "Action executed",
  human_refusal: "Human refused", blocked_attempt: "Attempt blocked", rule_promoted: "New rule promoted",
};
const stampOf = (e) =>
  e.simulated ? ["wait", "Simulation blocked"]
  : e.decision === "denied" ? ["no", "Blocked"]
  : e.kind === "proposal" ? ["wait", "Awaiting human"]
  : e.kind === "intent" ? ["ok", "Approved"]
  : e.result === "not_executed" ? ["no", "Failed"]
  : ["ok", "Recorded"];
const words = (s) => s.replaceAll("_", " ");
const stamp = ([cls, t]) => el("span", { className: "stamp " + cls, textContent: t });
const proposal = () => (state.proposal && state.proposal.document === doc ? state.proposal : null);

async function openDoc(name, prepare) {
  doc = name;
  text = "";
  notify("");
  $("report").replaceChildren();
  const allowed = state.manifest?.valid && state.chain.intact;
  if (prepare && allowed) await api("/api/prepare", { document: name });
  if (proposal()) text = proposal().text;
  else if (allowed) {
    const r = await api("/api/document?name=" + encodeURIComponent(name));
    if (r.ok) text = r.v.text;
  }
  draw();
}

function drawDocument() {
  $("docs").replaceChildren(...state.documents.map((n) => {
    const b = el("button", { type: "button", textContent: NAMES[n] || n, onclick: () => openDoc(n, proposal()?.document !== n && state.proposal?.document !== n) });
    b.setAttribute("aria-pressed", String(n === doc));
    return b;
  }));
  const p = proposal();
  const sources = new Set(p ? p.fields.flatMap((f) => [f.line, ...f.alternatives]) : []);
  const suspects = new Set(p ? p.instructions.map((i) => i.line) : []);
  $("text").replaceChildren(...text.replace(/\n$/, "").split("\n").map((l, i) =>
    el("li", { textContent: l, className: suspects.has(i + 1) ? "suspect" : sources.has(i + 1) ? "source" : "" })));
}

async function correct(p, field, value, approver) {
  notify("");
  await api("/api/correct", { id: p.id, hash: p.hash, approver, field, value });
  draw();
}

function recorded(p) {
  const e = state.entries.find((x) => x.proposal_id === p.id);
  return e && el("p", {}, el("code", { textContent: `${state.state_dir}/entries.jsonl: ${e.supplier} · ${e.number} · ${e.amount} · ${e.due_date}` }));
}

function drawGate() {
  const m = state.manifest;
  const action = m && !m.valid ? "issue" : "revoke";
  $("manifest").replaceChildren(el("p", { className: "validity" },
    el("span", {}, stamp(m && m.valid ? ["ok", "Permission valid"] : ["no", m && m.revoked ? "Revoked" : "No permission"]),
      m && m.valid ? ` until ${clock(m.expires_at)}` : ""),
    el("button", {
      type: "button", className: action === "revoke" ? "red" : "copper",
      textContent: action === "revoke" ? "Revoke" : "Issue new (8 h)",
      onclick: async () => { notify(""); await api("/api/" + action, { approver: APPROVER }); if (action === "issue") await openDoc(doc, true); else draw(); },
    })));

  $("decision").classList.remove("stuck");
  const p = proposal();
  const who = (m && m.approvers[0]) || "";
  if (!p) {
    $("proposal").replaceChildren(m && m.valid && state.chain.intact
      ? el("button", { type: "button", className: "copper", textContent: "Prepare entry", onclick: () => openDoc(doc, true) })
      : el("p", { textContent: !state.chain.intact
          ? "Nothing is read or executed: the proof chain is broken."
          : "Nothing is read without permission. Click “Issue new (8 h)” above to continue." }));
    $("decision").replaceChildren();
    return;
  }
  const pending = p.status === "pending";
  $("proposal").replaceChildren(el("ul", { className: "fields" }, ...p.fields.map((f) => {
    const sure = f.state === "certain";
    // A doubtful value is not pre-filled: the person reads the document and types it.
    const input = el("input", { value: sure ? f.value : "", required: true, placeholder: "type the right value" });
    input.setAttribute("aria-label", "Value of " + f.title);
    const form = el("form", { className: "fix", hidden: sure || !pending }, input,
      el("button", { textContent: "Confirm" }));
    form.onsubmit = (ev) => { ev.preventDefault(); correct(p, f.name, input.value, who); };
    const source = f.line ? `source: line ${f.line}` : "no source in the document";
    return el("li", {},
      el("div", { className: "field-head" },
        el("span", { className: "label", textContent: f.title }),
        stamp(sure ? ["ok", f.origin === "human" ? "Confirmed" : "Certain"]
          : f.state === "missing" ? ["no", "Missing"] : ["wait", "Uncertain"])),
      el("div", { className: "value", textContent: f.value || "—" }),
      el("div", { className: "origin" },
        `${source}${sure ? (f.origin === "human" ? " · by a person" : " · by rule, no AI") : " · " + f.reason}`,
        sure && pending ? el("button", { type: "button", className: "link", textContent: "correct", onclick: () => { form.hidden = false; input.focus(); } }) : null),
      form);
  })));

  if (!pending) {
    const [c, t] = p.status === "approved" ? ["ok", "Approved"] : p.status === "refused" ? ["no", "Refused"] : ["no", "Invalidated"];
    $("decision").replaceChildren(el("div", { className: "decide verdict" }, stamp([c, t]),
      el("p", { textContent: p.status === "approved" ? "Written to a local file. Nothing was paid or sent." : "Nothing was written." }),
      p.status === "approved" ? recorded(p) : null,
      el("button", { type: "button", textContent: "Prepare again", onclick: () => openDoc(doc, true) })));
    return;
  }
  if (state.already_entered) {
    $("decision").replaceChildren(el("div", { className: "decide verdict" }, stamp(["ok", "Already recorded"]),
      el("p", { textContent: "This supplier and number are already recorded. Nothing to approve." })));
    return;
  }
  const missing = p.fields.filter((f) => f.state !== "certain").length;
  $("decision").classList.toggle("stuck", missing === 0);
  const select = el("select", {}, ...(m ? m.approvers : []).map((a) => new Option(a)));
  const decide = async (decision) => {
    notify("");
    const r = await api("/api/decide", { id: p.id, hash: p.hash, approver: select.value, decision });
    if (r.ok) notify(decision === "approve" ? "Approved and recorded on the proof chain." : "Refusal recorded on the proof chain.", true);
    draw();
    $("decision").querySelector("button")?.focus({ preventScroll: true });
  };
  $("decision").replaceChildren(el("div", { className: "decide" },
    el("p", {}, el("b", { textContent: "State-changing action: record entry. " }),
      missing ? `Confirm ${missing} field(s) first.` : `Valid until ${clock(p.expires_at)}.`),
    el("label", {}, "Approver", select),
    el("div", { className: "buttons" },
      el("button", { type: "button", className: "green", disabled: missing > 0, textContent: "Approve and record", onclick: () => decide("approve") }),
      el("button", { type: "button", className: "red", textContent: "Refuse", onclick: () => decide("refuse") }))));
}

function drawChain() {
  const c = state.chain;
  const broken = !c.intact ? `Invalid proof chain (${c.error}). Nothing will be executed. Keep the .data folder as evidence.` : state.entries_error;
  if (broken) notify(broken);
  $("chain-summary").replaceChildren(el("p", { className: "integrity" },
    el("span", { className: "big", textContent: c.events.length }),
    "signed records",
    stamp(c.intact ? ["ok", "Chain intact"] : ["no", "Chain broken"])));
  $("chain").replaceChildren(...[...c.events].reverse().map((e) =>
    el("li", { className: "link-card " + e.decision },
      el("span", { className: "n", textContent: e.seq }),
      el("div", {},
        el("h3", { textContent: TITLES[e.kind] || e.kind }),
        stamp(stampOf(e)),
        el("p", { textContent: [clock(e.time), e.tool, words(e.reason), e.approver].filter(Boolean).join(" · ") }),
        el("code", { textContent: `${short(e.previous)} → ${short(e.hash)}` })))));
}

function drawAudit() {
  const c = state.chain;
  $("audit-status").replaceChildren(el("div", { className: "block" },
    el("p", { className: "integrity" }, el("span", { className: "big", textContent: c.events.length }), "records",
      stamp(c.intact ? ["ok", "Chain intact"] : ["no", "Chain broken"])),
    el("p", {}, "Key fingerprint (note it off this machine): ", el("code", { textContent: state.fingerprint })),
    el("p", {}, "Current receipt (keep it elsewhere; detects a truncated log): ", el("code", { textContent: c.receipt || "—" })),
    el("p", {}, "Verify without trusting the product: ", el("code", { textContent: `python3 ${state.verifier} ${state.state_dir}/proof.jsonl --key ${state.state_dir}/public-key.hex --fingerprint ${state.fingerprint} --entries ${state.state_dir}/entries.jsonl` }))));
  const ev = state.evals;
  $("evals-summary").textContent = ev
    ? `Rule in use: version ${ev.version}. ${ev.cases} cases. Right on its own: ${ev.hits}. Asked a person: ${ev.cases - ev.hits - ev.false_ok}. False OK: ${ev.false_ok}. False alert: ${ev.false_alert}.`
    : "Could not read the eval cases.";
  $("audit-list").replaceChildren(...c.events.map((e) => el("li", { className: "block" },
    el("h3", { textContent: `${e.seq}. ${TITLES[e.kind] || e.kind}` }),
    el("dl", {}, ...["time", "decision", "simulated", "tool", "reason", "origin", "approver", "result", "entry", "doc", "proposal", "manifest", "previous", "hash"]
      .filter((k) => e[k])
      .flatMap((k) => [el("dt", { textContent: k }), el("dd", {}, el("code", { textContent: k === "time" ? new Date(e.time * 1000).toLocaleString("en-GB") : e[k] }))])))));
}

function draw() {
  if (!state) return;
  drawDocument();
  drawGate();
  drawChain();
  drawAudit();
  $("checks").replaceChildren(...state.limits.map((l) => el("li", { textContent: l })));
}

const SCREENS = [["tab-desk", "desk"], ["tab-audit", "audit"]];
for (const [tab, screen] of SCREENS) {
  $(tab).onclick = () => {
    closeGuide();
    for (const [t, s] of SCREENS) {
      $(s).hidden = s !== screen;
      $(t).setAttribute("aria-pressed", String(s === screen));
    }
  };
}

$("tamper").onclick = async () => {
  notify("");
  const r = await api("/api/tamper", {});
  if (r.ok) $("tamper-result").replaceChildren(stamp(["no", "Copy rejected"]), ` ${r.v.rejected}. The real log is unchanged.`);
};
$("receipt-form").onsubmit = async (ev) => {
  ev.preventDefault();
  const r = await api("/api/receipt", { receipt: $("receipt").value });
  if (r.ok) $("receipt-result").replaceChildren(stamp(r.v.matches ? ["ok", "Receipt matches"] : ["no", "Does not match"]));
};
async function test(candidate, promote) {
  notify("");
  const r = await api("/api/evaluate", { candidate, promote, approver: state.manifest?.approvers[0] });
  draw();
  if (!r.ok) return;
  const a = r.v.evaluation;
  $("eval-result").replaceChildren(
    stamp(promote ? ["ok", "Promoted"] : a.approved ? ["ok", "Passed"] : ["no", "Blocked"]),
    ` ${a.hits}/${a.cases} right, ${a.false_ok} false OK. `,
    a.regressions.length ? "Got worse: " + a.regressions.join("; ") : "No case got worse.");
  $("promote").hidden = promote || !a.approved || candidate !== "good";
}
$("test-bad").onclick = () => test("bad", false);
$("test-good").onclick = () => test("good", false);
$("promote").onclick = () => test("good", true);

$("compromised").onclick = async () => {
  notify("");
  const r = await api("/api/compromised", { document: doc });
  draw();
  if (r.ok) $("report").replaceChildren(...r.v.report.map((t) => el("li", { textContent: t })));
};

const GUIDE = [
  ["limits", "The limit, in 3 seconds", "Green is what the agent does. Red it cannot do: folder and network are blocked by the operating system itself."],
  ["col-document", "The document is only data", "It stays on this machine. Each field points to the line it came from. Orders written inside it are not obeyed."],
  ["col-gate", "You are the gate", "An uncertain field blocks approval. Only what you approve, exactly as shown on screen, is written."],
  ["col-chain", "Everything gets a stamp", "Each step and each refusal becomes a signed record linked to the previous one. Touch it and it breaks."],
];
let step = 0;
function closeGuide() {
  $("guide").hidden = true;
  document.querySelector(".spotlight")?.classList.remove("spotlight");
  sessionStorage.setItem("guide-seen", "1");
}
function showGuide(i) {
  document.querySelector(".spotlight")?.classList.remove("spotlight");
  step = i;
  const [target, title, msg] = GUIDE[i];
  const a = $(target), g = $("guide");
  $("guide-count").textContent = `${i + 1} of ${GUIDE.length}`;
  $("guide-title").textContent = title;
  $("guide-text").textContent = msg;
  $("guide-back").disabled = i === 0;
  $("guide-next").textContent = i === GUIDE.length - 1 ? "Got it" : "Next";
  g.hidden = false;
  a.classList.add("spotlight");
  g.classList.toggle("side", target !== "limits");
  $("guide-next").focus({ preventScroll: true });
  if (matchMedia("(max-width: 1050px)").matches) {
    if (i === 0) scrollTo({ top: 0 });
    else a.scrollIntoView({ block: "start" });
    if (matchMedia("(min-width: 621px)").matches) {
      g.style.left = "1rem";
      g.style.top = scrollY + innerHeight - g.offsetHeight - 16 + "px";
      g.classList.add("side");
    }
    return;
  }
  scrollTo({ top: 0 });
  // Beside the area being explained, never on top of it.
  const r = a.getBoundingClientRect();
  const left = { limits: innerWidth - g.offsetWidth - 40, "col-document": r.right + 18, "col-gate": r.left - g.offsetWidth - 18, "col-chain": r.left - g.offsetWidth - 18 }[target];
  g.style.left = left + "px";
  g.style.top = (target === "limits" ? r.bottom + 18 : r.top) + "px";
}
$("show-guide").onclick = () => { $("tab-desk").click(); showGuide(0); };
$("guide-close").onclick = closeGuide;
$("guide-back").onclick = () => showGuide(step - 1);
$("guide-next").onclick = () => (step === GUIDE.length - 1 ? closeGuide() : showGuide(step + 1));
addEventListener("keydown", (e) => { if (e.key === "Escape" && !$("guide").hidden) closeGuide(); });

(async () => {
  const r = await api("/api/state");
  if (!r.ok) return;
  doc = (state.proposal && state.proposal.document) || state.documents[0];
  await openDoc(doc, !state.proposal && state.manifest?.valid && state.chain.intact);
  if (!sessionStorage.getItem("guide-seen")) showGuide(0);
})();
