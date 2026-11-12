// Page Zones agricoles : zones rattachées aux parcelles, ajout d'une zone.
import { TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261112-3";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261112-3";
import { safe } from "../noyau/api.js?v=20261112-3";
import { $, actionButton, activerRecherche, cell, emptyRow, notify, remplirSelect } from "../noyau/dom.js?v=20261112-3";
import { annulationSecurisee, openInformation } from "../noyau/dialogues.js?v=20261112-3";
import { createZone, listCultures, listParcels, listZones, zonesOfParcel } from "../services/agriculture.js?v=20261112-3";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = TOUS_LES_ROLES;
const session = exigerSession({ roles: ROLES_PAGE });

const state = { parcels: [], zones: [], cultures: [] };

function renderZones() {
  const body = $("#zoneRows"); if (!body) return; body.replaceChildren();
  if (!state.zones.length) return emptyRow(body, 6, "Aucune zone enregistrée. Utilisez « Ajouter une zone » pour commencer.");
  state.zones.forEach(zone => {
    const row = document.createElement("tr");
    [zone.code, zone.name, zone.parcelleNom || "—", zone.cultureNom || "—", String(zone.ordreParcours ?? "—")].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Zone ${zone.code}`,
      `${zone.name}\nParcelle : ${zone.parcelleNom || "—"}\nCulture : ${zone.cultureNom || "—"}\nOrdre de parcours : ${zone.ordreParcours ?? "—"}\nLocalisation : ${zone.localisation || "—"}`)));
    row.append(actions); body.append(row);
  });
}

function refreshZoneParcelOptions() {
  remplirSelect($("#zoneParcelSelect"), state.parcels.map(parcel => ({
    value: String(parcel.id), label: `${parcel.name} — ${parcel.localisation || "localisation non renseignée"}`
  })));
}

function refreshCultureOptions() {
  remplirSelect($("#zoneCultureSelect"), [{ value: "", label: "Choisir une culture" },
    ...state.cultures.map(culture => ({ value: String(culture.id), label: culture.name }))]);
}

function refreshReferentials() { renderZones(); refreshZoneParcelOptions(); refreshCultureOptions(); }

async function reloadReferentials() {
  const [parcels, zones, cultures] = await Promise.all([listParcels(), listZones(), listCultures()]);
  state.parcels = parcels; state.zones = zones; state.cultures = cultures;
  refreshReferentials();
}

function brancherEcouteurs() {
  activerRecherche();
  const captureZone = annulationSecurisee("#zoneModal", "#zoneForm", "l'ajout de la zone", "#addZoneBtn");
  $("#addZoneBtn").addEventListener("click", () => {
    refreshZoneParcelOptions(); refreshCultureOptions();
    if (!$("#zoneParcelSelect").options.length) return notify("Ajoutez d'abord une parcelle.");
    if ($("#zoneCultureSelect").options.length <= 1) return notify("Aucune culture enregistrée : créez une parcelle avec sa culture d'abord.");
    const form = $("#zoneForm"); form.reset(); refreshZoneParcelOptions(); refreshCultureOptions();
    captureZone(); $("#zoneModal").showModal();
  });
  $("#zoneForm").addEventListener("submit", async event => {
    event.preventDefault(); if (!ROLES_PAGE.includes(roleCourant())) return notify("Action non autorisée.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const data = new FormData(form);
    const parcel = state.parcels.find(item => item.id === Number(data.get("parcelId")));
    const culture = state.cultures.find(item => item.id === Number(data.get("cultureId")));
    const name = String(data.get("name")).trim();
    const localisation = String(data.get("localisation") || "").trim();
    if (!parcel) return notify("Parcelle introuvable : choisissez une parcelle enregistrée.");
    if (!culture) return notify("Choisissez explicitement la culture de la zone.");
    if (!name) return notify("Indiquez le nom de la zone.");
    if (zonesOfParcel(state.zones, parcel.id).some(zone => zone.name.toLocaleLowerCase("fr") === name.toLocaleLowerCase("fr"))) return notify("Cette zone existe déjà dans cette parcelle.");
    try {
      await createZone({ parcelId: parcel.id, name, cultureId: culture.id, localisation }, state.zones);
    } catch (error) { return notify(`Création impossible : ${error.message}`); }
    notify(`Zone ${name} (${culture.name}) créée dans ${parcel.name}.`);
    form.reset(); $("#zoneModal").close();
    try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
  });
}

async function charger() {
  const [parcels, zones, cultures] = await Promise.all([
    safe(listParcels(), "parcelles"), safe(listZones(), "zones"), safe(listCultures(), "cultures")
  ]);
  if (Array.isArray(parcels)) state.parcels = parcels;
  if (Array.isArray(zones)) state.zones = zones;
  if (Array.isArray(cultures)) state.cultures = cultures;
  refreshReferentials();
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  renderZones(); refreshZoneParcelOptions();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
