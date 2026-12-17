// Page Missions : historique, détail d'une mission et planification (SQ05).
import { ROLES, TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, actionButton, activerRecherche, emptyRow, notify, remplirSelect } from "../noyau/dom.js?v=20261217-1";
import { annulationSecurisee, openInformation } from "../noyau/dialogues.js?v=20261217-1";
import { listParcels, listZones, zonesOfParcel } from "../services/agriculture.js?v=20261217-1";
import { createMission, getMissionDetail, listMissions, listRobots, libelleRobot } from "../services/missions.js?v=20261217-1";
import { incidentTypeLabel } from "../services/supervision.js?v=20261217-1";
import { ligneMission } from "./tableaux-communs.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = [ROLES.GESTIONNAIRE];
const session = exigerSession({ roles: ROLES_PAGE });

const state = { missions: [], parcels: [], zones: [], robots: [] };
const findZoneById = id => state.zones.find(zone => zone.id === Number(id));

const ETAPE_STATUT_LABELS = {
  en_attente: "En attente", en_cours: "En cours", validee: "Validée",
  echouee: "Échouée", interrompue: "Interrompue"
};

async function showMissionDetail(mission) {
  try {
    const detail = await getMissionDetail(mission.id);
    const etapesTxt = (detail.etapes || [])
      .map(e => `  ${e.ordre}. ${e.zoneNom} (${e.parcelleNom} · ${e.cultureNom}) — ${ETAPE_STATUT_LABELS[e.statut] || e.statut}`)
      .join("\n") || "  Aucune étape enregistrée.";
    const incidentsTxt = (detail.incidents || []).length
      ? detail.incidents.map(i => `  • ${incidentTypeLabel(i.type_incident)} — ${i.description} (${i.statut === "resolu" ? "résolu" : "ouvert"})`).join("\n")
      : "  Aucun incident signalé.";
    openInformation(
      `Mission ${mission.reference}`,
      `Robot : ${detail.robotNom}\nResponsable : ${detail.utilisateurNom}\nDate : ${mission.date}\nÉtat : ${mission.status}\n\nÉtapes du parcours :\n${etapesTxt}\n\nIncidents :\n${incidentsTxt}`
    );
  } catch (error) {
    openInformation(`Mission ${mission.reference}`, `Impossible de charger le détail de la mission : ${error.message}`);
  }
}

function renderMissions() {
  const body = $("#missionRows"); if (!body) return; body.replaceChildren();
  if (!state.missions.length) emptyRow(body, 6, "Aucune mission enregistrée sur le serveur.");
  state.missions.forEach(mission => {
    const row = ligneMission(mission);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => showMissionDetail(mission)));
    row.append(actions); body.append(row);
  });
}

async function reloadMissions() {
  try { state.missions = await listMissions(); }
  catch (error) { notify(`Rechargement des missions impossible : ${error.message}`); }
  renderMissions();
}

function refreshMissionRobots() {
  remplirSelect($("#missionRobot"), state.robots.map(robot => ({ value: String(robot.id), label: libelleRobot(robot) })));
}

function refreshMissionZones() {
  const box = $("#missionZones"); if (!box) return; box.replaceChildren();
  const parcelId = Number($("#missionParcel").value);
  if (!parcelId) return;
  zonesOfParcel(state.zones, parcelId).forEach(zone => {
    const label = document.createElement("label"); label.className = "check-chip";
    const input = document.createElement("input"); input.type = "checkbox"; input.name = "zones"; input.value = String(zone.id);
    label.append(input, document.createTextNode(` ${zone.ordreParcours}. ${zone.name}`)); box.append(label);
  });
}

function refreshMissionParcelOptions() {
  remplirSelect($("#missionParcel"), state.parcels.filter(parcel => zonesOfParcel(state.zones, parcel.id).length >= 3).map(parcel => ({
    value: String(parcel.id), label: `${parcel.name} — ${zonesOfParcel(state.zones, parcel.id).length} zones`
  })));
  refreshMissionZones();
}

function brancherEcouteurs() {
  activerRecherche();
  const captureMission = annulationSecurisee("#missionModal", "#missionForm", "la planification de la mission", "#planMissionBtn");
  $("#missionParcel").addEventListener("change", refreshMissionZones);
  $("#planMissionBtn").addEventListener("click", () => {
    refreshMissionParcelOptions(); refreshMissionRobots();
    if (!$("#missionParcel").options.length) return notify("Aucune parcelle ne possède au moins trois zones pour une mission.");
    if (!$("#missionRobot").options.length) return notify("Aucun robot enregistré sur le serveur : impossible de planifier une mission.");
    const form = $("#missionForm");
    form.reset();
    refreshMissionZones();
    captureMission();
    $("#missionModal").showModal();
  });
  $("#missionForm").addEventListener("submit", async event => {
    event.preventDefault(); if (!ROLES_PAGE.includes(roleCourant())) return notify("Action non autorisée.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const data = new FormData(form);
    const parcel = state.parcels.find(item => item.id === Number(data.get("parcel")));
    const robot = state.robots.find(item => item.id === Number(data.get("robot")));
    if (!parcel) return notify("Parcelle introuvable : choisissez une parcelle enregistrée.");
    if (!robot) return notify("Robot introuvable : choisissez un robot enregistré.");
    const zoneIds = data.getAll("zones").map(Number);
    const zones = zoneIds.map(findZoneById);
    if (zones.some(zone => !zone || zone.parcelId !== parcel.id)) return notify("Une zone cochée n'est pas reconnue pour cette parcelle : action refusée.");
    if (zones.length < 3) return notify("Une mission doit contenir au moins trois zones (SQ05).");
    // Ordre de parcours réel des zones dans la parcelle.
    zones.sort((a, b) => (a.ordreParcours || 0) - (b.ordreParcours || 0));
    try {
      await createMission({ robotId: robot.id, zoneIds: zones.map(zone => zone.id) });
    } catch (error) {
      return notify(`Planification impossible : ${error.message}`);
    }
    notify(`Mission planifiée sur le serveur pour ${robot.nom}.`);
    form.reset(); $("#missionModal").close();
    await reloadMissions();
  });
}

async function charger() {
  const [missions, parcels, zones, robots] = await Promise.all([
    safe(listMissions(), "missions"), safe(listParcels(), "parcelles"), safe(listZones(), "zones"), safe(listRobots(), "robots")
  ]);
  if (Array.isArray(missions)) state.missions = missions;
  if (Array.isArray(parcels)) state.parcels = parcels;
  if (Array.isArray(zones)) state.zones = zones;
  if (Array.isArray(robots)) state.robots = robots;
  renderMissions(); refreshMissionParcelOptions(); refreshMissionRobots();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderMissions(); refreshMissionParcelOptions();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
