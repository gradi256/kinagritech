// Page Rapports et statistiques : missions terminées par mois, décisions sur les mesures, indicateurs,
// impression, export CSV d'un tableau et rapport consolidé généré par le serveur.
import { TOUS_LES_ROLES, exigerSession, getAuthToken } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, exportTable, notify, telecharger } from "../noyau/dom.js?v=20261217-1";
import { listZones } from "../services/agriculture.js?v=20261217-1";
import { listMissions, listRobots } from "../services/missions.js?v=20261217-1";
import { listMeasurements } from "../services/mesures.js?v=20261217-1";
import { listInterventions, listRecommendations, loadSeuils } from "../services/irrigation.js?v=20261217-1";
import { exportRapportCsv, getDashboard, getMonthlyMissions, listIncidents } from "../services/supervision.js?v=20261217-1";
import { decisionFor, ligneIncident, ligneIntervention, ligneMesure, ligneMission, tableauDetache } from "./tableaux-communs.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: TOUS_LES_ROLES });

function renderMonthlyChart(mois) {
  const area = $("#monthlyBarArea"); const axis = $("#monthlyBarAxis"); const footnote = $("#monthlyChartFootnote");
  if (!area) return;
  if (!Array.isArray(mois) || !mois.length) {
    area.replaceChildren();
    if (footnote) footnote.textContent = "Aucune mission enregistrée pour le moment.";
    return;
  }
  // Barres = missions terminées du mois (`terminees`) ; `total` (missions enregistrées) en information secondaire.
  const terminees = m => Number(m.terminees) || 0;
  const maxTotal = Math.max(1, ...mois.map(terminees));
  const axisTop = Math.max(5, Math.ceil(maxTotal / 5) * 5);
  if (axis) {
    axis.replaceChildren();
    for (let v = axisTop; v >= 0; v -= axisTop / 4) {
      const span = document.createElement("span"); span.textContent = String(Math.round(v)); axis.append(span);
    }
  }
  area.replaceChildren();
  const grid = document.createElement("div"); grid.className = "bar-grid";
  for (let i = 0; i < 5; i++) grid.append(document.createElement("i"));
  area.append(grid);
  mois.forEach(m => {
    const column = document.createElement("div"); column.className = "bar-column";
    const bar = document.createElement("b");
    const hauteur = Math.min(100, Math.round(terminees(m) / axisTop * 100));
    bar.style.height = `${hauteur}%`;
    column.title = `${terminees(m)} mission(s) terminée(s) sur ${Number(m.total) || 0} enregistrée(s)`;
    const done = document.createElement("strong"); done.textContent = String(terminees(m));
    const total = document.createElement("small"); total.textContent = `sur ${Number(m.total) || 0}`;
    const label = document.createElement("span"); label.textContent = m.moisLabel || m.mois_label || m.mois;
    column.append(bar, done, total, label);
    area.append(column);
  });
  if (footnote) footnote.textContent = "Missions à l'état « terminée » par mois (« sur N » : toutes les missions enregistrées du mois), calculées côté serveur.";
}

// Donut : seules les mesures valides dont la zone a un seuil connu sont comptées.
function renderDecisionDonut(measurements, seuils) {
  const counts = { low: 0, mid: 0, high: 0 };
  measurements.forEach(m => { const d = decisionFor(m, seuils); if (d in counts) counts[d]++; });
  const total = counts.low + counts.mid + counts.high;
  $("#decLow").textContent = counts.low; $("#decMid").textContent = counts.mid; $("#decHigh").textContent = counts.high;
  $("#donutTotal").textContent = total;
  const a = total ? counts.high / total * 100 : 0, b = total ? a + counts.mid / total * 100 : 0;
  $("#decisionDonut").style.background = total ? `conic-gradient(#39734b 0 ${a}%, #3287b5 ${a}% ${b}%, #91a9bb ${b}% 100%)` : "#25434a";
}

// Tableau à exporter, construit au même format que celui de sa page (données rechargées du serveur).
async function tableauAExporter(kind) {
  if (kind === "missions") return tableauDetache(kind, (await listMissions()).map(ligneMission));
  if (kind === "interventions") return tableauDetache(kind, (await listInterventions()).map(ligneIntervention));
  if (kind === "incidents") return tableauDetache(kind, (await listIncidents()).map(ligneIncident));
  const [measurements, recommendations, zones] = await Promise.all([listMeasurements(), listRecommendations(), listZones()]);
  const seuils = await loadSeuils(zones);
  const recoByMesure = new Map((recommendations || []).map(r => [r.mesureId, r]));
  return tableauDetache(kind, measurements.map(m => ligneMesure(m, recoByMesure.get(m.id), seuils)));
}

function brancherEcouteurs() {
  $("#printBtn").addEventListener("click", () => window.print());
  $("#exportBtn").addEventListener("click", async () => {
    const select = $("#exportSelect"); const kind = select.value;
    const libelle = select.selectedOptions[0].textContent.toLowerCase();
    let table;
    try { table = await tableauAExporter(kind); }
    catch (error) { return notify(`Export impossible : ${error.message}`); }
    exportTable(table, `roboagri-kin-${kind}.csv`);
    notify(`Export CSV préparé : ${libelle}.`);
  });
  $("#exportServerBtn").addEventListener("click", async () => {
    if (!getAuthToken()) return notify("Connectez-vous pour générer le rapport consolidé.");
    try {
      telecharger(await exportRapportCsv(), "roboagri-kin-rapport-consolide.csv");
      notify("Rapport consolidé généré par le serveur (synthèse, mesures, incidents).");
    } catch (error) {
      notify(`Échec de génération du rapport consolidé : ${error.message}`);
    }
  });
}

async function charger() {
  const [mois, measurements, zones, synthese, robots] = await Promise.all([
    safe(getMonthlyMissions(), "missions mensuelles"), safe(listMeasurements(), "mesures"), safe(listZones(), "zones"),
    safe(getDashboard(), "synthèse"), safe(listRobots(), "robots")
  ]);
  const seuils = await loadSeuils(Array.isArray(zones) ? zones : []);
  renderMonthlyChart(mois);
  renderDecisionDonut(Array.isArray(measurements) ? measurements : [], seuils);
  if (Array.isArray(robots)) $("#reportRobotCount").textContent = String(robots.length);
  if (synthese?.totalArrosagesManuels != null) $("#interventionTotal").textContent = String(synthese.totalArrosagesManuels);
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
