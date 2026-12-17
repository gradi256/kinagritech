// Page Irrigation et interventions : historique, enregistrement (SQ13) et annulation motivée.
import { ROLES, TOUS_LES_ROLES, currentUserIdFromToken, exigerSession, roleCourant } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, actionButton, activerRecherche, emptyRow, notify, remplirSelect } from "../noyau/dom.js?v=20261217-1";
import { annulationSecurisee, askText, openInformation } from "../noyau/dialogues.js?v=20261217-1";
import { listZones, zoneLabel } from "../services/agriculture.js?v=20261217-1";
import { cancelIntervention, createIntervention, listInterventions } from "../services/irrigation.js?v=20261217-1";
import { ligneIntervention } from "./tableaux-communs.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = [ROLES.GESTIONNAIRE];
const session = exigerSession({ roles: ROLES_PAGE });

const state = { interventions: [], zones: [] };
const findZoneById = id => state.zones.find(zone => zone.id === Number(id));

function renderInterventions() {
  const body = $("#interventionRows"); if (!body) return; body.replaceChildren();
  if (!state.interventions.length) return emptyRow(body, 7, "Aucune intervention enregistrée sur le serveur.");
  const myId = currentUserIdFromToken();
  state.interventions.forEach(item => {
    const row = ligneIntervention(item);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Intervention ${item.reference}`,
      `Zone : ${item.zone}\nOpérateur : ${item.operator}\nDate : ${item.date}\nDurée : ${item.duration}\nStatut : ${item.status}${item.statut === "annulee" ? `\nMotif d'annulation : ${item.motifAnnulation || "—"}` : ""}`)));
    const canCancel = item.statut === "enregistree" && (session.role === ROLES.ADMIN || (myId != null && item.utilisateurId === myId));
    if (canCancel) actions.append(actionButton("Annuler", "table-action danger-text", async () => {
      const motif = await askText({
        title: `Annuler l'intervention ${item.reference}`,
        message: `${item.zone} · ${item.duration} · ${item.date}. L'intervention restera dans l'historique avec le statut « Annulée ».`,
        label: "Motif d'annulation (obligatoire)", required: true, confirmLabel: "Confirmer l'annulation"
      });
      if (motif === null) return;
      try { await cancelIntervention(item.id, motif); }
      catch (error) { notify(`Annulation refusée : ${error.message}`); return reloadInterventions(); }
      notify(`Intervention ${item.reference} annulée.`);
      await reloadInterventions();
    }));
    row.append(actions); body.append(row);
  });
}

async function reloadInterventions() {
  try { state.interventions = await listInterventions(); }
  catch (error) { notify(`Rechargement des interventions impossible : ${error.message}`); }
  renderInterventions();
}

// La valeur de chaque option est l'identifiant numérique réel de la zone.
function refreshInterventionZones() {
  remplirSelect($("#interventionZone"), state.zones.map(zone => ({ value: String(zone.id), label: zoneLabel(zone) })));
}

function brancherEcouteurs() {
  activerRecherche();
  const captureIntervention = annulationSecurisee("#interventionModal", "#interventionForm", "l'enregistrement de l'intervention", "#addInterventionBtn");
  $("#addInterventionBtn").addEventListener("click", () => {
    if (!ROLES_PAGE.includes(roleCourant())) return notify("Votre compte ne peut pas enregistrer d'intervention.");
    refreshInterventionZones();
    if (!$("#interventionZone").options.length) return notify("Aucune zone active disponible.");
    const form = $("#interventionForm"); form.reset();
    captureIntervention();
    $("#interventionModal").showModal();
  });
  $("#interventionForm").addEventListener("submit", async event => {
    event.preventDefault();
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const data = new FormData(form);
    const zone = findZoneById(data.get("zone"));
    if (!zone) return notify("Zone introuvable : rechargez la page et choisissez une zone enregistrée sur le serveur.");
    const durationMinutes = Number(data.get("duration"));
    if (!Number.isInteger(durationMinutes) || durationMinutes <= 0) return notify("La durée doit être un nombre entier de minutes strictement positif.");
    try {
      await createIntervention({ zoneId: zone.id, durationMinutes });
    } catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
    notify(`Intervention enregistrée sur le serveur pour ${zoneLabel(zone)}.`);
    form.reset(); $("#interventionModal").close();
    await reloadInterventions();
  });
}

async function charger() {
  const [interventions, zones] = await Promise.all([safe(listInterventions(), "interventions"), safe(listZones(), "zones")]);
  if (Array.isArray(interventions)) state.interventions = interventions;
  if (Array.isArray(zones)) state.zones = zones;
  renderInterventions(); refreshInterventionZones();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderInterventions(); refreshInterventionZones();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
