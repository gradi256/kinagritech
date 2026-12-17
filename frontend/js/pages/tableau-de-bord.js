// Page Tableau de bord : bandeau robot, indicateurs de synthèse, courbe d'humidité, activité récente.
import { TOUS_LES_ROLES, exigerSession } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, notify } from "../noyau/dom.js?v=20261217-1";
import { formatDateTime, parseServerDate } from "../noyau/dates.js?v=20261217-1";
import { listRobots } from "../services/missions.js?v=20261217-1";
import { getDashboard, getHumidityHistory, getRecentActivities } from "../services/supervision.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: TOUS_LES_ROLES });

// Bandeau du tableau de bord : robot réel (connecté en priorité), d'après GET /api/robots.
function renderRobotStrip(robots) {
  const robot = robots.find(r => r.connecte) || robots.find(r => r.actif) || robots[0];
  const nameEl = $("#robotStripName"); const statusEl = $("#robotStripStatus");
  const activityEl = $("#robotStripActivity"); const countEl = $("#robotStripCount"); const indicator = $("#robotStripIndicator");
  if (nameEl) nameEl.textContent = robot ? robot.nom : "—";
  if (statusEl) {
    statusEl.textContent = robot ? robot.statutConnexion : "Aucun robot";
    statusEl.className = `status ${robot?.connecte ? "status-ok" : robot?.actif ? "status-warn" : "status-neutral"}`;
  }
  if (activityEl) activityEl.textContent = robot ? formatDateTime(robot.derniereActivite) : "—";
  if (countEl) {
    const connectes = robots.filter(r => r.connecte).length;
    countEl.textContent = robots.length ? `${robots.length} robot${robots.length > 1 ? "s" : ""} · ${connectes} connecté${connectes > 1 ? "s" : ""}` : "Aucun robot";
  }
  if (indicator) indicator.classList.toggle("indicator-off", !robot?.connecte);
}

const SVG_NS = "http://www.w3.org/2000/svg";
function svgEl(tag, attrs) {
  const element = document.createElementNS(SVG_NS, tag);
  Object.entries(attrs).forEach(([k, v]) => element.setAttribute(k, v));
  return element;
}

function renderHumidityChart(mesures) {
  const areaFill = $("#humidityAreaFill");
  const areaLine = $("#humidityAreaLine");
  const points = $("#humidityPoints");
  const valueLabels = $("#humidityValueLabels");
  const xLabels = $("#humidityXLabels");
  const emptyLabel = $("#humidityEmptyLabel");
  const subtitle = $("#humidityChartSubtitle");
  const footnote = $("#humidityChartFootnote");
  if (!areaFill || !areaLine || !points || !valueLabels || !xLabels) return;

  points.replaceChildren();
  valueLabels.replaceChildren();
  xLabels.replaceChildren();

  const valid = (Array.isArray(mesures) ? mesures : []).filter(m => m.indiceRelatif != null);

  if (!valid.length) {
    areaFill.setAttribute("d", "");
    areaLine.setAttribute("d", "");
    if (emptyLabel) emptyLabel.style.display = "";
    if (subtitle) subtitle.textContent = "Aucune mesure reçue pour le moment";
    if (footnote) footnote.textContent = "Le graphique s'affichera dès la réception des premières mesures du robot.";
    return;
  }
  if (emptyLabel) emptyLabel.style.display = "none";
  if (subtitle) subtitle.textContent = `${valid.length} dernière${valid.length > 1 ? "s" : ""} mesure${valid.length > 1 ? "s" : ""} reçue${valid.length > 1 ? "s" : ""}`;
  if (footnote) footnote.textContent = "L'indice de 0 à 100 est une échelle de décision, calculée à partir des mesures réelles. Il ne représente pas un pourcentage réel d'humidité.";

  const left = 72, right = 712, top = 48, bottom = 252;
  const xFor = i => valid.length === 1 ? (left + right) / 2 : left + (i * (right - left)) / (valid.length - 1);
  const yFor = v => bottom - (Math.min(100, Math.max(0, v)) / 100) * (bottom - top);

  const coords = valid.map((m, i) => [xFor(i), yFor(m.indiceRelatif)]);
  const linePath = coords.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x} ${y}`).join(" ");
  const fillPath = `${linePath} L${coords[coords.length - 1][0]} ${bottom} L${coords[0][0]} ${bottom} Z`;
  areaLine.setAttribute("d", linePath);
  areaFill.setAttribute("d", fillPath);

  valid.forEach((m, i) => {
    const [x, y] = coords[i];
    points.append(svgEl("circle", { cx: x, cy: y, r: 5 }));
    const label = svgEl("text", { x, y: Math.max(top + 14, y - 15) });
    label.textContent = Math.round(m.indiceRelatif);
    valueLabels.append(label);
    const xLabel = svgEl("text", { x, y: 280 });
    const date = parseServerDate(m.dateHeure);
    xLabel.textContent = date ? date.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" }) : "—";
    xLabels.append(xLabel);
  });
}

function renderActivityFeed(activites) {
  const list = $("#activityList"); if (!list) return;
  list.replaceChildren();
  if (!Array.isArray(activites) || !activites.length) {
    const li = document.createElement("li");
    const time = document.createElement("span"); time.className = "activity-time"; time.textContent = "—";
    const content = document.createElement("div");
    const title = document.createElement("strong"); title.textContent = "Aucune activité enregistrée";
    content.append(title); li.append(time, content); list.append(li);
    return;
  }
  const icons = { mesure: "Mesure reçue", mission: "Mission", arrosage: "Intervention enregistrée", incident: "Incident signalé" };
  activites.slice(0, 8).forEach(a => {
    const li = document.createElement("li");
    const time = document.createElement("span"); time.className = "activity-time";
    time.textContent = /^\d{4}-\d{2}-\d{2}/.test(a.horodatage || "") ? formatDateTime(a.horodatage) : (a.horodatage || "—");
    const content = document.createElement("div");
    const title = document.createElement("strong"); title.textContent = a.titre || icons[a.type] || "Activité";
    const detail = document.createElement("small"); detail.textContent = a.detail || "";
    content.append(title, detail);
    li.append(time, content);
    list.append(li);
  });
}

// Indicateurs : valeurs de la synthèse calculée par le serveur.
function renderSynthese(synthese) {
  const pad = n => String(n).padStart(2, "0");
  if (!synthese) return;
  if (synthese.totalParcelles != null) $("#parcelCount").textContent = pad(synthese.totalParcelles);
  if (synthese.totalMissions != null) $("#missionCount").textContent = pad(synthese.totalMissions);
  if (synthese.totalMesures != null) $("#measurementCount").textContent = pad(synthese.totalMesures);
  if (synthese.incidentsOuverts != null) $("#incidentCount").textContent = pad(synthese.incidentsOuverts);
}

async function charger() {
  const [robots, synthese, activites, historique] = await Promise.all([
    safe(listRobots(), "robots"),
    safe(getDashboard(), "synthèse"),
    safe(getRecentActivities(), "activités récentes"),
    safe(getHumidityHistory(7), "historique d'humidité")
  ]);
  renderRobotStrip(Array.isArray(robots) ? robots : []);
  renderActivityFeed(activites);
  renderHumidityChart(historique);
  renderSynthese(synthese);
  terminerChargement();
}

// Titre de bienvenue : nom de l'utilisateur connecté, issu de la session (textContent).
function afficherBienvenue() {
  const titre = $("#dashboardGreeting");
  const nom = session.utilisateur?.nom?.trim();
  if (titre) titre.textContent = nom ? `Bonjour, ${nom}` : "Bonjour";
}

if (session) {
  construireGabarit(session);
  afficherBienvenue();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
