// Page Capteurs : inventaire serveur, état de communication, fiche détaillée (tous les rôles),
// enregistrement et modification d'un capteur détaillé (administrateur).
import { ROLES, TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, actionButton, activerRecherche, cell, el, emptyRow, formatIndex, notify, remplirSelect } from "../noyau/dom.js?v=20261217-1";
import { annulationSecurisee, openInformation } from "../noyau/dialogues.js?v=20261217-1";
import { formatDate, formatDateTime } from "../noyau/dates.js?v=20261217-1";
import { createSensor, getSensor, listRobots, listSensors, robotName, libelleRobot, updateSensor } from "../services/missions.js?v=20261217-1";
import { listZones, zoneLabel } from "../services/agriculture.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = [ROLES.ADMIN];
const session = exigerSession({ roles: ROLES_PAGE });

const state = { sensors: [], robots: [], zones: [], capteurEdite: null };
const estAdmin = () => roleCourant() === ROLES.ADMIN;
let captureFormulaire = () => {};

function renderSensors() {
  const body = $("#sensorRows"); if (!body) return; body.replaceChildren();
  const connectedCountEl = $("#sensorsConnectedCount");
  const transmissionEl = $("#sensorsTransmission");
  const historyEl = $("#sensorsHistoryNote");
  const connected = state.sensors.filter(s => String(s.status || "").toLocaleLowerCase("fr") === "connecté").length;
  if (connectedCountEl) connectedCountEl.textContent = state.sensors.length ? `${connected} / ${state.sensors.length}` : "—";
  if (transmissionEl) transmissionEl.textContent = connected > 0 ? "Active" : "Aucune";
  if (historyEl) historyEl.textContent = state.sensors.length ? "Disponible (inventaire serveur)" : "Aucun capteur enregistré";

  if (!state.sensors.length) return emptyRow(body, 8, "Aucun capteur dans l’inventaire du serveur.");
  state.sensors.forEach(sensor => {
    const row = document.createElement("tr");
    const robot = robotName(state.robots, sensor.robotId);
    [sensor.id, sensor.libelle || "—", sensor.type, robot, sensor.zoneNom || "Embarqué (aucune)", sensor.status, sensor.lastSignal || "Non disponible"]
      .forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => ouvrirFiche(sensor)));
    if (estAdmin()) actions.append(actionButton("Modifier", "table-action", () => ouvrirFormulaire(sensor)));
    row.append(actions); body.append(row);
  });
}

// Fiche détaillée : données fraîches du serveur (GET /api/capteurs/{id}), insérées par textContent.
async function ouvrirFiche(sensor) {
  let fiche;
  try { fiche = await getSensor(sensor.dbId); }
  catch (error) { return notify(`Chargement de la fiche impossible : ${error.message}`); }
  const texte = valeur => (valeur == null || valeur === "") ? "Non renseigné" : String(valeur);
  const unite = fiche.uniteMesure ? ` ${fiche.uniteMesure}` : "";
  const plage = fiche.plageMin != null || fiche.plageMax != null
    ? `${fiche.plageMin != null ? formatIndex(fiche.plageMin) : "?"} à ${fiche.plageMax != null ? formatIndex(fiche.plageMax) : "?"}${unite}`
    : null;
  const lignes = [
    ["Code (capteurId ESP32)", fiche.id],
    ["Libellé", fiche.libelle],
    ["Type", fiche.type],
    ["Robot porteur", fiche.robotNom || robotName(state.robots, fiche.robotId)],
    ["Zone d'affectation", fiche.zoneNom || "Aucune (capteur embarqué)"],
    ["État", fiche.status],
    ["Dernier signal", fiche.lastSignal],
    ["Modèle", fiche.modele],
    ["Fabricant", fiche.fabricant],
    ["Numéro de série", fiche.numeroSerie],
    ["Unité de mesure", fiche.uniteMesure],
    ["Plage de mesure", plage],
    ["Précision", fiche.precisionMesure != null ? `± ${formatIndex(fiche.precisionMesure)}${unite}` : null],
    ["Date d'installation", fiche.dateInstallation ? formatDate(fiche.dateInstallation) : null],
    ["Dernier étalonnage", fiche.dateDernierEtalonnage ? formatDate(fiche.dateDernierEtalonnage) : null],
    ["Mesures rattachées", String(fiche.nombreMesures ?? 0)],
    ["Dernière mesure", fiche.derniereMesure ? formatDateTime(fiche.derniereMesure) : "Aucune"],
    ["Remarques", fiche.remarques],
    ["Enregistré le", formatDateTime(fiche.creeLe)],
    ["Modifié le", fiche.misAJourLe ? formatDateTime(fiche.misAJourLe) : null]
  ];
  $("#sensorDetailTitle").textContent = `Capteur ${fiche.id}`;
  $("#sensorDetailList").replaceChildren(...lignes.flatMap(([terme, valeur]) => [el("dt", {}, terme), el("dd", {}, texte(valeur))]));
  $("#sensorDetailModal").showModal();
}

async function reloadSensors() {
  try { state.sensors = await listSensors(); }
  catch (error) { notify(`Rechargement des capteurs impossible : ${error.message}`); }
  renderSensors();
}

function refreshSelects() {
  remplirSelect($("#sensorRobot"), state.robots.map(robot => ({ value: String(robot.id), label: libelleRobot(robot) })));
  remplirSelect($("#sensorZone"), [{ value: "", label: "Aucune (capteur embarqué sur le robot)" },
    ...state.zones.map(zone => ({ value: String(zone.id), label: zoneLabel(zone) }))]);
}

// Sélectionne une valeur dans une liste, en l'ajoutant si elle n'y figure pas (type ou état saisi ailleurs).
function choisir(select, valeur) {
  if (valeur && ![...select.options].some(option => option.value === valeur)) select.append(el("option", { value: valeur }, valeur));
  select.value = valeur || "";
}

// Formulaire commun : création (sensor absent) ou modification (code en lecture seule).
function ouvrirFormulaire(sensor = null) {
  refreshSelects();
  if (!$("#sensorRobot").options.length) return notify("Aucun robot enregistré sur le serveur : impossible d'associer un capteur.");
  const form = $("#sensorForm"); form.reset();
  state.capteurEdite = sensor;
  const f = form.elements;
  f.hardwareId.readOnly = Boolean(sensor);
  $("#sensorModalTitle").textContent = sensor ? `Modifier le capteur ${sensor.id}` : "Enregistrer un capteur";
  $("#sensorSubmit").textContent = sensor ? "Enregistrer les modifications" : "Enregistrer";
  if (sensor) {
    f.hardwareId.value = sensor.id;
    choisir(f.type, sensor.type);
    f.robotId.value = String(sensor.robotId);
    choisir(f.statut, sensor.status);
    f.zoneId.value = sensor.zoneId != null ? String(sensor.zoneId) : "";
    ["libelle", "modele", "fabricant", "numeroSerie", "uniteMesure", "remarques", "dateInstallation", "dateDernierEtalonnage"]
      .forEach(nom => { f[nom].value = sensor[nom] ?? ""; });
    ["plageMin", "plageMax", "precisionMesure"].forEach(nom => { f[nom].value = sensor[nom] != null ? String(sensor[nom]) : ""; });
  }
  captureFormulaire();
  $("#sensorModal").showModal();
  (sensor ? f.libelle : f.hardwareId).focus();
}

// Valeurs du formulaire au format de l'API (chaîne vide → null).
function lireFormulaire(form) {
  const f = form.elements;
  const texte = nom => f[nom].value.trim() || null;
  const nombre = nom => f[nom].value.trim() === "" ? null : Number(f[nom].value);
  return {
    typeCapteur: f.type.value,
    robotId: Number(f.robotId.value),
    statut: f.statut.value,
    libelle: texte("libelle"), modele: texte("modele"), fabricant: texte("fabricant"), numeroSerie: texte("numeroSerie"),
    uniteMesure: texte("uniteMesure"),
    plageMin: nombre("plageMin"), plageMax: nombre("plageMax"), precisionMesure: nombre("precisionMesure"),
    dateInstallation: texte("dateInstallation"), dateDernierEtalonnage: texte("dateDernierEtalonnage"),
    zoneId: f.zoneId.value ? Number(f.zoneId.value) : null,
    remarques: texte("remarques")
  };
}

function brancherEcouteurs() {
  activerRecherche();
  captureFormulaire = annulationSecurisee("#sensorModal", "#sensorForm", "la saisie du capteur", "#addSensorBtn");
  $("#addSensorBtn").addEventListener("click", () => ouvrirFormulaire());
  $("#sensorForm").addEventListener("submit", async event => {
    event.preventDefault();
    if (!estAdmin()) return notify("Action réservée à l'administrateur.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const details = lireFormulaire(form);
    if (!details.uniteMesure) return notify("Indiquez l'unité de mesure.");
    if (details.plageMin != null && details.plageMax != null && details.plageMin >= details.plageMax) {
      return notify("La plage de mesure est invalide : le minimum doit être inférieur au maximum.");
    }
    if (details.dateInstallation && details.dateDernierEtalonnage && details.dateDernierEtalonnage < details.dateInstallation) {
      return notify("La date du dernier étalonnage ne peut pas précéder la date d'installation.");
    }
    const edite = state.capteurEdite;
    const code = String(form.elements.hardwareId.value).trim().toUpperCase();
    if (!edite && state.sensors.some(sensor => sensor.id.toUpperCase() === code)) return notify("Cet identifiant de capteur existe déjà.");
    try {
      if (edite) await updateSensor(edite.dbId, { code: edite.id, ...details });
      else await createSensor({ id: code, ...details });
    } catch (err) {
      return openInformation(edite ? "Modification refusée" : "Enregistrement refusé", err.message);
    }
    notify(edite ? `Capteur ${edite.id} modifié.` : `Capteur ${code} enregistré sur le serveur.`);
    form.reset(); $("#sensorModal").close(); state.capteurEdite = null;
    await reloadSensors();
  });
}

async function charger() {
  const [sensors, robots, zones] = await Promise.all([
    safe(listSensors(), "capteurs"), safe(listRobots(), "robots"), safe(listZones(), "zones")
  ]);
  if (Array.isArray(sensors)) state.sensors = sensors;
  if (Array.isArray(robots)) state.robots = robots;
  if (Array.isArray(zones)) state.zones = zones;
  renderSensors(); refreshSelects();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderSensors();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
