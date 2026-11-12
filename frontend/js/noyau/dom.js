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

// Bouton « œil » d'affichage du mot de passe, placé dans le champ sans en changer la taille.
// Vrai <button> (accessible au clavier) ; libellé et état exposés par aria-label / aria-pressed.
const SVG_NS = "http://www.w3.org/2000/svg";
function iconeOeil() {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("viewBox", "0 0 24 24"); svg.setAttribute("aria-hidden", "true"); svg.setAttribute("focusable", "false");
  const oeil = document.createElementNS(SVG_NS, "path");
  oeil.setAttribute("d", "M1.5 12S5.5 4.5 12 4.5 22.5 12 22.5 12 18.5 19.5 12 19.5 1.5 12 1.5 12Z");
  const pupille = document.createElementNS(SVG_NS, "circle");
  pupille.setAttribute("cx", "12"); pupille.setAttribute("cy", "12"); pupille.setAttribute("r", "3.2");
  const barre = document.createElementNS(SVG_NS, "path");
  barre.setAttribute("d", "M3 3l18 18"); barre.setAttribute("class", "password-toggle-slash");
  svg.append(oeil, pupille, barre);
  return svg;
}

export function ajouterAffichageMotDePasse(input) {
  if (!input || input.dataset.affichageMdp) return;
  input.dataset.affichageMdp = "1";
  const conteneur = el("span", { className: "password-field" });
  input.replaceWith(conteneur);
  const bouton = el("button", { type: "button", className: "password-toggle", "aria-label": "Afficher le mot de passe", "aria-pressed": "false" }, iconeOeil());
  const masquer = () => {
    input.type = "password";
    bouton.setAttribute("aria-pressed", "false");
    bouton.setAttribute("aria-label", "Afficher le mot de passe");
  };
  bouton.addEventListener("click", () => {
    if (input.type !== "password") { masquer(); return; }
    input.type = "text";
    bouton.setAttribute("aria-pressed", "true");
    bouton.setAttribute("aria-label", "Masquer le mot de passe");
  });
  // Après réinitialisation du formulaire, le mot de passe est de nouveau masqué.
  input.form?.addEventListener("reset", masquer);
  conteneur.append(input, bouton);
}

// Ajoute le bouton d'affichage à tous les champs mot de passe de `root`.
export function activerAffichageMotsDePasse(root = document) {
  $$("input[type=password]", root).forEach(ajouterAffichageMotDePasse);
}
