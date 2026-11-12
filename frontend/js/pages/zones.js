// Page Zones agricoles : zones rattachées aux parcelles, ajout d'une zone, modification et suppression
// d'une zone vierge (administrateur).
import { ROLES, TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261113-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261113-1";
import { safe } from "../noyau/api.js?v=20261113-1";
import { $, actionButton, activerRecherche, cell, emptyRow, notify, remplirSelect } from "../noyau/dom.js?v=20261113-1";
import { annulationSecurisee, confirmerAction, openInformation } from "../noyau/dialogues.js?v=20261113-1";
import { createZone, deleteZone, listCultures, listParcels, listZones, updateZone, zonesOfParcel } from "../services/agriculture.js?v=20261113-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = TOUS_LES_ROLES;
const session = exigerSession({ roles: ROLES_PAGE });

const state = { parcels: [], zones: [], cultures: [], zoneEditee: null };
const estAdmin = () => roleCourant() === ROLES.ADMIN;
let captureModification = () => {};

const optionsParcelles = () => state.parcels.map(parcel => ({
  value: String(parcel.id), label: `${parcel.name} — ${parcel.localisation || "localisation non renseignée"}`
}));
const optionsCultures = () => state.cultures.map(culture => ({ value: String(culture.id), label: culture.name }));

// Modale de modification pré-remplie (administrateur uniquement ; le serveur exige aussi ce rôle).
function ouvrirModification(zone) {
  const form = $("#zoneEditForm"); form.reset();
  remplirSelect($("#zoneEditParcelSelect"), optionsParcelles());
  remplirSelect($("#zoneEditCultureSelect"), optionsCultures());
  state.zoneEditee = zone;
  $("#zoneEditCode").textContent = `${zone.code} · ${zone.name}`;
  form.elements.name.value = zone.name;
  form.elements.localisation.value = zone.localisation || "";
  form.elements.ordre.value = String(zone.ordreParcours ?? "");
  form.elements.parcelId.value = String(zone.parcelId);
  form.elements.cultureId.value = String(zone.cultureId);
  captureModification();
  $("#zoneEditModal").showModal();
  form.elements.name.focus();
}

async function supprimer(zone) {
  const confirme = await confirmerAction({
    titre: "Supprimer la zone",
    message: `Voulez-vous vraiment supprimer la zone « ${zone.name} » (${zone.code}) de ${zone.parcelleNom || "sa parcelle"} ?
Seule une zone sans historique (mesures, missions, recommandations, interventions, journal des seuils) peut être supprimée. Cette action est définitive.`,
    libelleConfirmer: "Supprimer", danger: true
  });
  if (!confirme) return;
  try { await deleteZone(zone.id); }
  catch (error) {
    if (error.status === 409) return openInformation("Suppression refusée", error.message);
    return notify(`Suppression refusée par le serveur : ${error.message}`);
  }
  notify(`La zone ${zone.name} a été supprimée.`);
  try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
}

function renderZones() {
  const body = $("#zoneRows"); if (!body) return; body.replaceChildren();
  if (!state.zones.length) return emptyRow(body, 6, "Aucune zone enregistrée. Utilisez « Ajouter une zone » pour commencer.");
  state.zones.forEach(zone => {
    const row = document.createElement("tr");
    [zone.code, zone.name, zone.parcelleNom || "—", zone.cultureNom || "—", String(zone.ordreParcours ?? "—")].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Zone ${zone.code}`,
      `${zone.name}\nParcelle : ${zone.parcelleNom || "—"}\nCulture : ${zone.cultureNom || "—"}\nOrdre de parcours : ${zone.ordreParcours ?? "—"}\nLocalisation : ${zone.localisation || "—"}`)));
    if (estAdmin()) {
      actions.append(actionButton("Modifier", "table-action", () => ouvrirModification(zone)));
      actions.append(actionButton("Supprimer", "table-action danger-text", () => supprimer(zone)));
    }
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
  captureModification = annulationSecurisee("#zoneEditModal", "#zoneEditForm", "la modification de la zone", "#addZoneBtn");
  $("#zoneEditForm").addEventListener("submit", async event => {
    event.preventDefault();
    const zone = state.zoneEditee;
    if (!estAdmin() || !zone) return notify("Action réservée à l'administrateur.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const modif = {
      name: form.elements.name.value.trim(),
      localisation: form.elements.localisation.value.trim(),
      ordreParcours: Number(form.elements.ordre.value),
      parcelId: Number(form.elements.parcelId.value),
      cultureId: Number(form.elements.cultureId.value)
    };
    if (modif.name.length < 2) return notify("Le nom de la zone doit comporter au moins 2 caractères.");
    if (!Number.isInteger(modif.ordreParcours) || modif.ordreParcours < 1) return notify("L'ordre de parcours doit être un entier supérieur ou égal à 1.");
    try { await updateZone(zone.id, modif); }
    catch (error) {
      if (error.status === 409) return openInformation("Modification refusée", error.message);
      return notify(`Modification refusée par le serveur : ${error.message}`);
    }
    form.reset(); $("#zoneEditModal").close(); state.zoneEditee = null;
    notify(`La zone ${modif.name} a été modifiée.`);
    try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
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
