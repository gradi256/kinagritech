// Page Capteurs : inventaire serveur, état de communication et enregistrement d'un capteur.
import { TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261112-3";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261112-3";
import { safe } from "../noyau/api.js?v=20261112-3";
import { $, actionButton, activerRecherche, cell, emptyRow, notify, remplirSelect } from "../noyau/dom.js?v=20261112-3";
import { annulationSecurisee, openInformation } from "../noyau/dialogues.js?v=20261112-3";
import { createSensor, listRobots, listSensors, robotName, libelleRobot } from "../services/missions.js?v=20261112-3";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = TOUS_LES_ROLES;
const session = exigerSession({ roles: ROLES_PAGE });

const state = { sensors: [], robots: [] };

function renderSensors() {
  const body = $("#sensorRows"); if (!body) return; body.replaceChildren();
  const connectedCountEl = $("#sensorsConnectedCount");
  const transmissionEl = $("#sensorsTransmission");
  const historyEl = $("#sensorsHistoryNote");
  const connected = state.sensors.filter(s => String(s.status || "").toLocaleLowerCase("fr") === "connecté").length;
  if (connectedCountEl) connectedCountEl.textContent = state.sensors.length ? `${connected} / ${state.sensors.length}` : "—";
  if (transmissionEl) transmissionEl.textContent = connected > 0 ? "Active" : "Aucune";
  if (historyEl) historyEl.textContent = state.sensors.length ? "Disponible (inventaire serveur)" : "Aucun capteur enregistré";

  if (!state.sensors.length) return emptyRow(body, 6, "Aucun capteur dans l’inventaire du serveur.");
  state.sensors.forEach(sensor => {
    const row = document.createElement("tr");
    const robot = robotName(state.robots, sensor.robotId);
    [sensor.id, sensor.type, robot, sensor.status, sensor.lastSignal || "Non disponible"].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Capteur ${sensor.id}`,
      `Type : ${sensor.type}\nRobot : ${robot}\nÉtat : ${sensor.status}\nDernier signal : ${sensor.lastSignal || "Non disponible"}`)));
    row.append(actions); body.append(row);
  });
}

async function reloadSensors() {
  try { state.sensors = await listSensors(); }
  catch (error) { notify(`Rechargement des capteurs impossible : ${error.message}`); }
  renderSensors();
}

function refreshSensorRobots() {
  remplirSelect($("#sensorRobot"), state.robots.map(robot => ({ value: String(robot.id), label: libelleRobot(robot) })));
}

function brancherEcouteurs() {
  activerRecherche();
  const captureCapteur = annulationSecurisee("#sensorModal", "#sensorForm", "l'enregistrement du capteur", "#addSensorBtn");
  $("#addSensorBtn").addEventListener("click", () => {
    refreshSensorRobots();
    if (!$("#sensorRobot").options.length) return notify("Aucun robot enregistré sur le serveur : impossible d'associer un capteur.");
    const form = $("#sensorForm"); form.reset(); captureCapteur(); $("#sensorModal").showModal();
  });
  $("#sensorForm").addEventListener("submit", async event => {
    event.preventDefault(); if (!ROLES_PAGE.includes(roleCourant())) return notify("Action non autorisée.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const data = new FormData(form); const id = String(data.get("hardwareId")).trim().toUpperCase();
    if (state.sensors.some(sensor => sensor.id.toUpperCase() === id)) return notify("Cet identifiant de capteur existe déjà.");
    const type = String(data.get("type"));
    const robot = state.robots.find(item => item.id === Number(data.get("robotId")));
    if (!robot) return notify("Robot introuvable : choisissez un robot enregistré.");
    try {
      await createSensor({ id, type, robotId: robot.id });
    } catch (err) {
      return notify(`Enregistrement du capteur refusé : ${err.message}`);
    }
    notify(`Capteur ${id} enregistré sur le serveur pour ${robot.nom}.`);
    form.reset(); $("#sensorModal").close();
    await reloadSensors();
  });
}

async function charger() {
  const [sensors, robots] = await Promise.all([safe(listSensors(), "capteurs"), safe(listRobots(), "robots")]);
  if (Array.isArray(sensors)) state.sensors = sensors;
  if (Array.isArray(robots)) state.robots = robots;
  renderSensors(); refreshSensorRobots();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderSensors();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
