// Page Étalonnage et seuils : seuils réels par zone (modification par l'administrateur) et journal des seuils.
import { ROLES, TOUS_LES_ROLES, exigerSession } from "../noyau/session.js?v=20261113-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261113-1";
import { safe } from "../noyau/api.js?v=20261113-1";
import { $, actionButton, cell, emptyRow, formatIndex, notify } from "../noyau/dom.js?v=20261113-1";
import { formatDateTime } from "../noyau/dates.js?v=20261113-1";
import { listZones, zoneLabel } from "../services/agriculture.js?v=20261113-1";
import { getSeuilHistory, loadSeuils, setSeuil } from "../services/irrigation.js?v=20261113-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: TOUS_LES_ROLES });

const state = { zones: [], seuils: {} };
const findZoneById = id => state.zones.find(zone => zone.id === Number(id));

async function renderSeuilsTable() {
  const body = $("#seuilsRows"); const note = $("#seuilsNote");
  if (!body) return;
  const isAdmin = session.role === ROLES.ADMIN;
  if (note) note.textContent = isAdmin
    ? "Chaque modification est historisée dans le journal des seuils (audit). Une zone sans seuil personnalisé utilise le seuil par défaut du serveur (30 / 70)."
    : "Connectez-vous en tant qu'Administrateur pour modifier les seuils par zone.";
  body.replaceChildren();
  if (!state.zones.length) return emptyRow(body, 4, "Aucune zone enregistrée.");
  state.zones.forEach(zone => {
    const seuil = state.seuils[zone.id];
    const row = document.createElement("tr");
    row.append(cell(`${zoneLabel(zone)}${seuil?.defaut ? " (seuil par défaut)" : ""}`));
    if (!seuil) {
      const td = cell("Seuil indisponible"); td.colSpan = 3; row.append(td); body.append(row); return;
    }
    const makeInput = value => {
      const input = document.createElement("input");
      input.type = "number"; input.min = "0"; input.max = "100"; input.step = "0.1";
      input.value = value; input.disabled = !isAdmin; input.className = "seuil-input";
      return input;
    };
    const basseInput = makeInput(seuil.basse); const hauteInput = makeInput(seuil.haute);
    const basseTd = document.createElement("td"); basseTd.append(basseInput); row.append(basseTd);
    const hauteTd = document.createElement("td"); hauteTd.append(hauteInput); row.append(hauteTd);

    const actionTd = document.createElement("td");
    if (isAdmin) {
      actionTd.append(actionButton("Enregistrer", "table-action", async () => {
        const basse = parseFloat(basseInput.value); const haute = parseFloat(hauteInput.value);
        if (Number.isNaN(basse) || Number.isNaN(haute) || basse >= haute) {
          return notify("Le seuil bas doit être strictement inférieur au seuil haut.");
        }
        try {
          await setSeuil(zone.id, basse, haute);
        } catch (err) {
          return notify(`Échec de mise à jour des seuils : ${err.message}`);
        }
        notify(`Seuils de ${zone.name} mis à jour et historisés.`);
        state.seuils = await loadSeuils(state.zones);
        renderSeuilsTable();
        renderSeuilsHistory().catch(e => console.warn("Erreur rafraîchissement historique des seuils:", e));
      }));
    } else {
      actionTd.textContent = "—";
    }
    row.append(actionTd);
    body.append(row);
  });
}

async function renderSeuilsHistory() {
  const body = $("#seuilsHistoryRows"); if (!body) return;
  let history;
  try {
    history = await getSeuilHistory();
  } catch (error) {
    body.replaceChildren();
    const row = document.createElement("tr");
    const msg = cell(`Historique indisponible : ${error.message}`);
    msg.colSpan = 5; msg.className = "empty-row";
    row.append(msg); body.append(row);
    return;
  }
  body.replaceChildren();
  if (!Array.isArray(history) || !history.length) {
    const row = document.createElement("tr");
    const msg = cell("Aucune modification de seuil enregistrée pour le moment.");
    msg.colSpan = 5; msg.className = "empty-row";
    row.append(msg); body.append(row);
    return;
  }
  history.forEach(entry => {
    const zone = findZoneById(entry.zoneId);
    const label = entry.zoneNom ? `${entry.zoneNom}${entry.parcelleNom ? ` · ${entry.parcelleNom}` : ""}` : (zone ? zoneLabel(zone) : `Zone #${entry.zoneId}`);
    const ancien = `${formatIndex(entry.ancienneValeurBasse)} – ${formatIndex(entry.ancienneValeurHaute)}`;
    const nouveau = `${formatIndex(entry.nouvelleValeurBasse)} – ${formatIndex(entry.nouvelleValeurHaute)}`;
    const date = formatDateTime(entry.dateModification);
    const row = document.createElement("tr");
    [label, entry.utilisateurNom, ancien, nouveau, date].forEach(v => row.append(cell(v)));
    body.append(row);
  });
}

async function charger() {
  const zones = await safe(listZones(), "zones");
  if (Array.isArray(zones)) state.zones = zones;
  state.seuils = await loadSeuils(state.zones);
  renderSeuilsTable().catch(e => console.warn("Erreur affichage des seuils par zone:", e));
  renderSeuilsHistory().catch(e => console.warn("Erreur chargement historique des seuils:", e));
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
