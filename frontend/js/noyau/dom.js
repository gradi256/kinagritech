// Outils DOM communs : sélection, cellules, statuts, boutons d'action, notifications, états vides,
// recherche dans les tableaux et export CSV d'un tableau affiché.
// Les données serveur sont toujours insérées par textContent / createElement.

export const $ = (selector, root = document) => root.querySelector(selector);
export const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];

export const formatIndex = value => (value == null || Number.isNaN(Number(value))) ? "—" : Number(value).toLocaleString("fr-FR", { maximumFractionDigits: 2 });

// Construit un élément : el("p", { className: "x", id: "y" }, "texte", autreElement).
export function el(tag, props = {}, ...enfants) {
  const element = document.createElement(tag);
  Object.entries(props).forEach(([cle, valeur]) => {
    if (cle in element && cle !== "list") element[cle] = valeur; else element.setAttribute(cle, valeur === true ? "" : valeur);
  });
  enfants.flat().forEach(enfant => { if (enfant != null) element.append(enfant); });
  return element;
}

let toastTimer;
export function notify(message) {
  let toast = $("#toast");
  if (!toast) {
    toast = el("div", { className: "toast", id: "toast", role: "status", "aria-live": "polite", hidden: true });
    document.body.append(toast);
  }
  toast.textContent = message;
  toast.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => { toast.hidden = true; }, 3200);
}

export function cell(value) { const td = document.createElement("td"); td.textContent = value ?? "—"; return td; }

const STATUS_TONES = {
  ok: ["actif", "terminée", "enregistrée", "valide", "résolu", "validée", "connecté"],
  warn: ["planifiée", "en cours", "à connecter", "ouvert", "interrompue", "en attente", "hors ligne"],
  bad: ["désactivé", "annulée", "invalide", "rejetée", "inactif"]
};

export function statusBadge(value) {
  const key = String(value).toLocaleLowerCase("fr");
  const tone = Object.keys(STATUS_TONES).find(name => STATUS_TONES[name].includes(key)) || "neutral";
  const span = document.createElement("span"); span.className = `status status-${tone}`; span.textContent = value; return span;
}

export function actionButton(label, className, handler) {
  const button = document.createElement("button"); button.type = "button"; button.className = className || "table-action";
  button.textContent = label; button.addEventListener("click", handler); return button;
}

export function emptyRow(body, colSpan, message) {
  const row = document.createElement("tr");
  const td = cell(message); td.colSpan = colSpan; td.className = "empty-row";
  row.append(td); body.append(row);
}

// Remplit une liste déroulante en conservant la valeur choisie si elle existe encore.
export function remplirSelect(select, options) {
  if (!select) return;
  const previous = select.value; select.replaceChildren();
  options.forEach(({ value, label }) => {
    const option = document.createElement("option"); option.value = value; option.textContent = label; select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
}

function applySearch(input) {
  const table = document.getElementById(input.dataset.search); if (!table) return;
  const query = input.value.trim().toLocaleLowerCase("fr");
  $$("tbody tr", table).forEach(row => { row.hidden = !row.textContent.toLocaleLowerCase("fr").includes(query); });
}

// Branche les champs de recherche [data-search="idDuTableau"] de la page.
export function activerRecherche(root = document) {
  $$("[data-search]", root).forEach(input => input.addEventListener("input", () => applySearch(input)));
}

// Export CSV d'un tableau (colonnes « Action(s) » exclues), avec BOM pour Excel.
export function exportTable(table, filename) {
  if (!table) return;
  const skip = $$("th", table).map((th, i) => /^actions?$/i.test(th.textContent.trim()) ? i : -1).filter(i => i >= 0);
  const rows = $$("tr", table).map(row => $$("th,td", row).filter((_, i) => !skip.includes(i)).map(item => `"${item.textContent.replaceAll('"', '""')}"`).join(";"));
  telecharger(new Blob(["﻿" + rows.join("\r\n")], { type: "text/csv;charset=utf-8;" }), filename);
}

export function telecharger(blob, filename) {
  const url = URL.createObjectURL(blob); const link = document.createElement("a");
  link.href = url; link.download = filename; document.body.append(link); link.click(); link.remove(); URL.revokeObjectURL(url);
}
