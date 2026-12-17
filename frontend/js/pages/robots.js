// Page Robots : fiche technique et état opérationnel de chaque robot enregistré.
import { TOUS_LES_ROLES, exigerSession } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, notify } from "../noyau/dom.js?v=20261217-1";
import { formatDateTime } from "../noyau/dates.js?v=20261217-1";
import { listRobots } from "../services/missions.js?v=20261217-1";
import { initPilotage } from "./pilotage.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: TOUS_LES_ROLES });

function renderRobotsPage(robots) {
  const list = $("#robotsList");
  const countTag = $("#robotCountTag");
  if (!Array.isArray(robots) || !robots.length) {
    if (countTag) countTag.textContent = "Aucun robot enregistré";
    if (list) list.replaceChildren();
    return;
  }
  if (countTag) countTag.textContent = `${robots.length} robot${robots.length > 1 ? "s" : ""} enregistré${robots.length > 1 ? "s" : ""}`;
  if (!list) return;
  list.replaceChildren();

  const statRow = (label, value) => {
    const row = document.createElement("div"); row.className = "summary-stat-row";
    const span = document.createElement("span"); span.textContent = label;
    const strong = document.createElement("strong"); strong.textContent = value;
    row.append(span, strong); return row;
  };
  const specBlock = (label, value) => {
    const div = document.createElement("div");
    const small = document.createElement("small"); small.textContent = label;
    const strong = document.createElement("strong"); strong.textContent = value;
    div.append(small, strong); return div;
  };

  robots.forEach(r => {
    const connexionLabel = r.statutConnexion || (r.connecte ? "Connecté" : "Hors ligne");
    const emblem = (r.nom || "R").replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "R";

    const profile = document.createElement("article");
    profile.className = "panel robot-profile";
    const head = document.createElement("div"); head.className = "robot-profile-head";
    const emblemEl = document.createElement("div"); emblemEl.className = "robot-emblem"; emblemEl.textContent = emblem;
    const headInfo = document.createElement("div");
    const kicker = document.createElement("p"); kicker.className = "section-kicker"; kicker.textContent = "IDENTIFICATION";
    const h2 = document.createElement("h2"); h2.textContent = r.nom;
    const desc = document.createElement("p"); desc.className = "panel-description"; desc.textContent = `Code série : ${r.codeSerie}`;
    headInfo.append(kicker, h2, desc);
    const statusBadgeEl = document.createElement("span");
    statusBadgeEl.className = `status ${r.connecte ? "status-ok" : r.actif ? "status-warn" : "status-bad"}`;
    statusBadgeEl.textContent = connexionLabel;
    head.append(emblemEl, headInfo, statusBadgeEl);

    const specs = document.createElement("div"); specs.className = "robot-specs";
    specs.append(
      specBlock("Identifiant", r.nom),
      specBlock("Code série", r.codeSerie),
      specBlock("Contrôleur", "ESP32"),
      specBlock("Connexion actuelle", connexionLabel)
    );
    profile.append(head, specs);

    const info = document.createElement("article");
    info.className = "panel";
    const infoKicker = document.createElement("p"); infoKicker.className = "section-kicker"; infoKicker.textContent = "ÉTAT OPÉRATIONNEL";
    const infoTitle = document.createElement("h2"); infoTitle.textContent = "Informations reçues du robot";
    info.append(
      infoKicker, infoTitle,
      statRow("Connexion", connexionLabel),
      statRow("Batterie", r.niveauBatterie != null ? `${r.niveauBatterie}%` : "—"),
      statRow("Position", r.dernierePosition || "Non renseignée"),
      statRow("Force du signal", r.forceSignal != null ? `${r.forceSignal} dBm` : "—"),
      statRow("Dernière activité", formatDateTime(r.derniereActivite)),
      statRow("Robot actif", r.actif ? "Oui" : "Non")
    );

    const grid = document.createElement("div");
    grid.className = "content-grid";
    grid.append(profile, info);
    list.append(grid);
  });
}

async function charger() {
  const robots = await safe(listRobots(), "robots");
  renderRobotsPage(Array.isArray(robots) ? robots : []);
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  initPilotage();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
