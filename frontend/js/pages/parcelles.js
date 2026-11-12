// Page Parcelles et cultures : référentiel des parcelles, création (avec ses zones), modification
// (administrateur) et suppression.
import { ROLES, TOUS_LES_ROLES, exigerSession, roleCourant } from "../noyau/session.js?v=20261113-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261113-1";
import { safe } from "../noyau/api.js?v=20261113-1";
import { $, actionButton, activerRecherche, cell, emptyRow, notify } from "../noyau/dom.js?v=20261113-1";
import { annulationSecurisee, confirmer, openInformation } from "../noyau/dialogues.js?v=20261113-1";
import { createParcel, deleteParcel, listCultures, listParcels, listZones, updateParcel, zonesOfParcel } from "../services/agriculture.js?v=20261113-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const ROLES_PAGE = TOUS_LES_ROLES;
const session = exigerSession({ roles: ROLES_PAGE });

const state = { parcels: [], zones: [], cultures: [], parcelleEditee: null };
const estAdmin = () => roleCourant() === ROLES.ADMIN;
let captureModification = () => {};

// Modale de modification pré-remplie (administrateur uniquement ; le serveur exige aussi ce rôle).
function ouvrirModification(parcel) {
  const form = $("#parcelEditForm"); form.reset();
  state.parcelleEditee = parcel;
  $("#parcelEditCode").textContent = `${parcel.code} · ${parcel.name}`;
  form.elements.name.value = parcel.name;
  form.elements.localisation.value = parcel.localisation || "";
  captureModification();
  $("#parcelEditModal").showModal();
  form.elements.name.focus();
}

function renderParcels() {
  const body = $("#parcelRows"); if (!body) return; body.replaceChildren();
  if (!state.parcels.length) return emptyRow(body, 6, "Aucune parcelle enregistrée sur le serveur.");
  state.parcels.forEach(parcel => {
    const row = document.createElement("tr");
    const zones = zonesOfParcel(state.zones, parcel.id);
    const crops = [...new Set(zones.map(z => z.cultureNom).filter(Boolean))].join(", ") || "Aucune zone";
    [parcel.code, parcel.name, parcel.localisation || "—", crops, String(zones.length).padStart(2, "0")].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation("Détail de la parcelle",
      `${parcel.code} · ${parcel.name}\nLocalisation : ${parcel.localisation || "—"}\nCultures : ${crops}\nZones : ${zones.map(z => z.name).join(", ") || "aucune"}`)));
    if (estAdmin()) actions.append(actionButton("Modifier", "table-action", () => ouvrirModification(parcel)));
    actions.append(actionButton("Supprimer", "table-action danger-text", async () => {
      const zoneWarning = zones.length
        ? `\n\nLes ${zones.length} zone(s) rattachée(s) (${zones.map(z => z.name).join(", ")}) seront également supprimées.`
        : "";
      const accepted = confirmer(`Voulez-vous vraiment supprimer la parcelle « ${parcel.name} » (${parcel.code}) ? Cette action est définitive.${zoneWarning}`);
      if (!accepted) return;
      try { await deleteParcel(parcel.id); }
      catch (error) { return notify(`Suppression refusée par le serveur : ${error.message}`); }
      notify(`La parcelle ${parcel.name} a été supprimée.`);
      try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
    }));
    row.append(actions); body.append(row);
  });
}

// Cultures proposées dans le formulaire de parcelle (liste de suggestions).
function refreshCultureOptions() {
  const datalist = $("#cultureOptions");
  if (datalist) {
    datalist.replaceChildren();
    state.cultures.forEach(culture => { const option = document.createElement("option"); option.value = culture.name; datalist.append(option); });
  }
}

function refreshReferentials() { renderParcels(); refreshCultureOptions(); }

async function reloadReferentials() {
  const [parcels, zones, cultures] = await Promise.all([listParcels(), listZones(), listCultures()]);
  state.parcels = parcels; state.zones = zones; state.cultures = cultures;
  refreshReferentials();
}

function brancherEcouteurs() {
  activerRecherche();
  const captureParcelle = annulationSecurisee("#parcelModal", "#parcelForm", "la création de la parcelle", "#addParcelBtn");
  $("#addParcelBtn").addEventListener("click", () => {
    const form = $("#parcelForm"); form.reset();
    captureParcelle();
    $("#parcelModal").showModal();
  });
  captureModification = annulationSecurisee("#parcelEditModal", "#parcelEditForm", "la modification de la parcelle", "#addParcelBtn");
  $("#parcelEditForm").addEventListener("submit", async event => {
    event.preventDefault();
    const parcel = state.parcelleEditee;
    if (!estAdmin() || !parcel) return notify("Action réservée à l'administrateur.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const name = form.elements.name.value.trim();
    const localisation = form.elements.localisation.value.trim();
    if (name.length < 2 || !localisation) return notify("Indiquez un nom (2 caractères au moins) et une localisation.");
    try { await updateParcel(parcel.id, { name, localisation }); }
    catch (error) { return notify(`Modification refusée par le serveur : ${error.message}`); }
    form.reset(); $("#parcelEditModal").close(); state.parcelleEditee = null;
    notify(`La parcelle ${name} a été modifiée.`);
    try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
  });
  $("#parcelForm").addEventListener("submit", async event => {
    event.preventDefault(); if (!ROLES_PAGE.includes(roleCourant())) return notify("Action non autorisée.");
    const form = event.currentTarget; if (!form.reportValidity()) return;
    const data = new FormData(form);
    const parcel = {
      name: String(data.get("name")).trim(),
      localisation: String(data.get("localisation")).trim(),
      crop: String(data.get("crop")).trim(),
      zones: Number(data.get("zones"))
    };
    if (!parcel.name || !parcel.localisation || !parcel.crop || !Number.isInteger(parcel.zones) || parcel.zones < 1 || parcel.zones > 99) {
      return notify("Vérifiez le nom, la localisation, la culture et le nombre de zones.");
    }
    let result;
    try { result = await createParcel(parcel); }
    catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
    form.reset(); $("#parcelModal").close();
    if (result.failures.length) {
      openInformation("Parcelle créée partiellement", `La parcelle ${result.parcelle.nom} a été créée, mais certaines zones ont été refusées par le serveur :\n${result.failures.join("\n")}`);
    } else {
      notify(`Parcelle ${result.parcelle.nom} et ses ${parcel.zones} zone(s) créées sur le serveur.`);
    }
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
  renderParcels();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
