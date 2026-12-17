// Page Incidents : journal des incidents, examen et résolution.
import { ROLES, TOUS_LES_ROLES, exigerSession } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, actionButton, activerRecherche, emptyRow, notify } from "../noyau/dom.js?v=20261217-1";
import { askText, openInformation } from "../noyau/dialogues.js?v=20261217-1";
import { formatDateTime } from "../noyau/dates.js?v=20261217-1";
import { resolveIncident } from "../services/missions.js?v=20261217-1";
import { listIncidents } from "../services/supervision.js?v=20261217-1";
import { ligneIncident } from "./tableaux-communs.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: [ROLES.GESTIONNAIRE] });

const state = { incidents: [] };

function renderIncidents() {
  const body = $("#incidentRows"); if (!body) return; body.replaceChildren();
  if (!state.incidents.length) return emptyRow(body, 6, "Aucun incident enregistré sur le serveur.");
  state.incidents.forEach(inc => {
    const row = ligneIncident(inc);
    const actions = document.createElement("td");
    actions.append(actionButton("Examiner", "table-action", () => openInformation(`Incident ${inc.reference}`,
      `Robot : ${inc.robot}\nMission : ${inc.missionId != null ? `MIS-${String(inc.missionId).padStart(3, "0")}` : "—"}\nType : ${inc.type}\nDate : ${inc.date}\nÉtat : ${inc.status}\n\n${inc.details}`
      + (inc.statut === "resolu" ? `\n\nRésolution (${formatDateTime(inc.resoluLe)}) : ${inc.resolution || "—"}` : ""))));
    if (inc.statut === "ouvert") actions.append(actionButton("Marquer résolu", "table-action", async () => {
      const resolution = await askText({
        title: `Résoudre l'incident ${inc.reference}`,
        message: `${inc.type} · ${inc.robot} · ${inc.date}. Le redémarrage du robot reste une action distincte.`,
        label: "Texte de résolution (obligatoire)", required: true, confirmLabel: "Confirmer la résolution"
      });
      if (resolution === null) return;
      try { await resolveIncident(inc.id, resolution); }
      catch (error) { notify(`Résolution refusée : ${error.message}`); return reloadIncidents(); }
      notify(`Incident ${inc.reference} marqué comme résolu.`);
      await reloadIncidents();
    }));
    row.append(actions); body.append(row);
  });
}

async function reloadIncidents() {
  try { state.incidents = await listIncidents(); }
  catch (error) { notify(`Rechargement des incidents impossible : ${error.message}`); }
  renderIncidents();
}

async function charger() {
  const incidents = await safe(listIncidents(), "incidents");
  if (Array.isArray(incidents)) state.incidents = incidents;
  renderIncidents();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderIncidents();
  activerRecherche();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
