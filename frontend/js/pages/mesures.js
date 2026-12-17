// Page Mesures et recommandations : jauge par zone, recommandations (décision humaine), mesures reçues.
import { ROLES, TOUS_LES_ROLES, exigerSession } from "../noyau/session.js?v=20261217-1";
import { construireGabarit, terminerChargement } from "../noyau/gabarit.js?v=20261217-1";
import { actualiserAuto } from "../noyau/actualisation.js?v=20261217-1";
import { safe } from "../noyau/api.js?v=20261217-1";
import { $, actionButton, activerRecherche, cell, el, emptyRow, formatIndex, notify, remplirSelect, statusBadge } from "../noyau/dom.js?v=20261217-1";
import { askText } from "../noyau/dialogues.js?v=20261217-1";
import { formatDateTime, parseServerDate } from "../noyau/dates.js?v=20261217-1";
import { listZones, zoneLabel } from "../services/agriculture.js?v=20261217-1";
import { listMeasurements } from "../services/mesures.js?v=20261217-1";
import { decideRecommendation, listRecommendations, loadSeuils } from "../services/irrigation.js?v=20261217-1";
import { DECISION_LABELS, ligneMesure } from "./tableaux-communs.js?v=20261217-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: [ROLES.GESTIONNAIRE] });

const state = { measurements: [], recommendations: [], zones: [], seuils: {} };
const findZoneById = id => state.zones.find(zone => zone.id === Number(id));

function renderMeasurements() {
  const body = $("#measurementRows"); if (!body) return; body.replaceChildren();
  const recoByMesure = new Map(state.recommendations.map(r => [r.mesureId, r]));
  if (!state.measurements.length) emptyRow(body, 6, "Aucune mesure reçue du serveur.");
  state.measurements.forEach(m => body.append(ligneMesure(m, recoByMesure.get(m.id), state.seuils)));
  renderGauge();
}

async function reloadRecommendations() {
  try { state.recommendations = await listRecommendations() || []; }
  catch (error) { notify(`Rechargement des recommandations impossible : ${error.message}`); }
  renderRecommendations(); renderMeasurements();
}

function renderRecommendations() {
  const pendingBody = $("#pendingRecoRows"); const decidedBody = $("#decidedRecoRows");
  if (!pendingBody || !decidedBody) return;
  pendingBody.replaceChildren(); decidedBody.replaceChildren();
  const reference = r => `REC-${String(r.id).padStart(3, "0")}`;
  const zoneText = r => `${r.zoneNom || `Zone #${r.zoneId}`} · ${r.parcelleNom || "Parcelle inconnue"}`;
  const pending = state.recommendations.filter(r => r.decision === "en_attente");
  const decided = state.recommendations.filter(r => r.decision !== "en_attente")
    .sort((x, y) => (parseServerDate(y.decideLe)?.getTime() || 0) - (parseServerDate(x.decideLe)?.getTime() || 0));
  if (!pending.length) emptyRow(pendingBody, 5, "Aucune recommandation en attente de décision.");
  pending.forEach(r => {
    const row = document.createElement("tr");
    [reference(r), zoneText(r), `MES-${String(r.mesureId).padStart(3, "0")} · indice ${formatIndex(r.indiceRelatif)} (seuil bas ${formatIndex(r.seuilBas)})`, formatDateTime(r.dateHeure)].forEach(v => row.append(cell(v)));
    const actions = document.createElement("td");
    const decide = decision => async () => {
      const validate = decision === "validee";
      const commentaire = await askText({
        title: `${validate ? "Valider" : "Rejeter"} la recommandation ${reference(r)}`,
        message: `${zoneText(r)} · indice ${formatIndex(r.indiceRelatif)} (seuil bas ${formatIndex(r.seuilBas)}).${validate ? "\nValider ne déclenche aucun arrosage ; l'intervention réelle s'enregistre dans Irrigation et interventions." : ""}`,
        label: "Commentaire (facultatif)", required: false,
        confirmLabel: validate ? "Confirmer la validation" : "Confirmer le rejet"
      });
      if (commentaire === null) return;
      try { await decideRecommendation(r.id, decision, commentaire); }
      catch (error) { notify(`Décision refusée : ${error.message}`); return reloadRecommendations(); }
      notify(`Recommandation ${reference(r)} ${validate ? "validée" : "rejetée"}. Aucun arrosage n'a été déclenché.`);
      await reloadRecommendations();
    };
    actions.append(actionButton("Valider", "table-action", decide("validee")), actionButton("Rejeter", "table-action danger-text", decide("rejetee")));
    row.append(actions); pendingBody.append(row);
  });
  if (!decided.length) emptyRow(decidedBody, 6, "Aucune décision enregistrée pour le moment.");
  decided.forEach(r => {
    const row = document.createElement("tr");
    [reference(r), zoneText(r)].forEach(v => row.append(cell(v)));
    const decisionTd = document.createElement("td"); decisionTd.append(statusBadge(DECISION_LABELS[r.decision] || r.decision)); row.append(decisionTd);
    [r.decidePar || "—", formatDateTime(r.decideLe), r.commentaire || "—"].forEach(v => row.append(cell(v)));
    decidedBody.append(row);
  });
}

function refreshGaugeZones() {
  const select = $("#gaugeZone"); if (!select) return;
  const previous = select.value;
  remplirSelect(select, state.zones.map(zone => ({ value: String(zone.id), label: zoneLabel(zone) })));
  if (![...select.options].some(option => option.value === previous)) {
    const withMeasures = state.zones.find(zone => state.measurements.some(m => m.zoneId === zone.id && m.valid));
    if (withMeasures) select.value = String(withMeasures.id);
  }
}

// Jauge d'étalonnage : bandes et graduations issues des seuils de la zone choisie,
// repères = dernières mesures valides de cette zone.
function renderGauge() {
  const select = $("#gaugeZone"); const scale = $("#measurementScale"); const markers = $("#measurementMarkers");
  const footnote = $("#gaugeFootnote");
  if (!select || !scale || !markers) return;
  const zone = findZoneById(select.value);
  const seuil = zone ? state.seuils[zone.id] : null;
  const bands = { high: $(".band-high"), middle: $(".band-middle"), low: $(".band-low") };
  scale.replaceChildren(); markers.replaceChildren();
  const setBand = (band, top, height) => { if (band) { band.style.top = `${top}%`; band.style.height = `${height}%`; band.style.bottom = "auto"; band.hidden = !seuil; } };
  if (!zone || !seuil) {
    Object.values(bands).forEach(band => { if (band) band.hidden = true; });
    ["legendLowRange", "legendMidRange", "legendHighRange"].forEach(id => { $(`#${id}`).textContent = "—"; });
    if (footnote) footnote.textContent = zone ? "Seuil de la zone indisponible : aucune lecture possible." : "Aucune zone enregistrée.";
    return;
  }
  const basse = Math.min(100, Math.max(0, seuil.basse)); const haute = Math.min(100, Math.max(0, seuil.haute));
  setBand(bands.high, 0, 100 - haute);
  setBand(bands.middle, 100 - haute, haute - basse);
  setBand(bands.low, 100 - basse, basse);
  [100, haute, basse, 0].forEach(value => {
    const span = document.createElement("span"); span.textContent = formatIndex(value); span.style.top = `${100 - value}%`; scale.append(span);
  });
  $("#legendLowRange").textContent = `0 à ${formatIndex(basse)}`;
  $("#legendMidRange").textContent = `${formatIndex(basse)} à ${formatIndex(haute)}`;
  $("#legendHighRange").textContent = `${formatIndex(haute)} à 100`;
  const recent = state.measurements
    .filter(m => m.zoneId === zone.id && m.valid && m.index != null)
    .sort((x, y) => y.timestamp - x.timestamp)
    .slice(0, 5)
    .reverse();
  recent.forEach((m, i) => {
    const dot = document.createElement("span"); dot.className = "measurement-marker";
    dot.title = `${m.reference} · indice ${formatIndex(m.index)} · ${m.date}`;
    dot.style.top = `${100 - Math.min(100, Math.max(0, m.index))}%`;
    dot.style.left = `${recent.length === 1 ? 50 : 15 + i * (70 / (recent.length - 1))}%`;
    markers.append(dot);
  });
  if (footnote) {
    footnote.textContent = `${zoneLabel(zone)} : seuil bas ${formatIndex(seuil.basse)}, seuil haut ${formatIndex(seuil.haute)}${seuil.defaut ? " (seuils par défaut, aucun seuil personnalisé)" : ""}. `
      + (recent.length ? `${recent.length} dernière${recent.length > 1 ? "s" : ""} mesure${recent.length > 1 ? "s" : ""} valide${recent.length > 1 ? "s" : ""} affichée${recent.length > 1 ? "s" : ""}, de la plus ancienne à la plus récente.` : "Aucune mesure valide pour cette zone.");
  }
}

async function charger() {
  const [measurements, recommendations, zones] = await Promise.all([
    safe(listMeasurements(), "mesures"), safe(listRecommendations(), "recommandations"), safe(listZones(), "zones")
  ]);
  if (Array.isArray(measurements)) state.measurements = measurements;
  if (Array.isArray(recommendations)) state.recommendations = recommendations;
  if (Array.isArray(zones)) state.zones = zones;
  state.seuils = await loadSeuils(state.zones);
  refreshGaugeZones();
  renderMeasurements();
  renderRecommendations();
  terminerChargement();
}

// Schéma « Comment une mesure est prise » : textes fixes, conformes à src/routes/mesures.rs et
// MesurePayload::evaluer_qualite (seuils, règles d'invalidité). Construit par createElement.
const ETAPES_MESURE = [
  ["Robot (ESP32)", "Reçoit sa mission (GET /api/robot/mission) et parcourt les zones dans l'ordre de parcours."],
  ["Étape de mission · zone", "À chaque étape, le robot s'arrête dans la zone visitée ; la mesure porte la mission, l'étape et la zone."],
  ["Capteur", "La sonde est désignée par son code (capteurId, ex. CP01). Le serveur la rattache au capteur d'inventaire de même code ; sans correspondance, la mesure est acceptée sans rattachement."],
  ["Valeur brute", "Lecture du capteur dans son unité (ex. 2500 sur l'ADC). Ce n'est pas un pourcentage."],
  ["Indice relatif", "Indice d'humidité de 0 à 100 transmis par le robot avec la valeur brute (POST /api/robot/events)."],
  ["Contrôle de validité", "Doublon (robot, démarrage, séquence) identique : acquitté sans réécriture. Invalide si indice < 0 ou > 100, valeur brute < 0, sonde déclarée défectueuse, hors domaine, périmée ou sans étalonnage, ou mesure marquée invalide par le robot."]
];

function construireSchemaMesure() {
  const conteneur = $("#measurementFlow"); if (!conteneur) return;
  const carte = (numero, titre, texte, classe = "") => el("li", { className: `flow-step ${classe}`.trim() },
    el("span", { className: "flow-number", "aria-hidden": "true" }, numero),
    el("div", {}, el("strong", {}, titre), el("p", {}, texte)));
  const etapes = el("ol", { className: "flow-steps" }, ETAPES_MESURE.map(([titre, texte], i) => carte(String(i + 1), titre, texte)));
  const branches = el("ol", { className: "flow-branches", start: 7 },
    carte("7a", "Mesure valide → recommandation ou aucune action",
      "Comparaison aux seuils de la zone (30 % et 70 % par défaut) : indice inférieur au seuil bas → recommandation d'arrosage en attente ; entre les seuils ou au-dessus du seuil haut → aucune action.", "flow-ok"),
    carte("7b", "Mesure invalide → incident seul",
      "Un incident est consigné (mesure hors domaine ou capteur défectueux). Aucune recommandation n'est produite.", "flow-bad"));
  const decision = el("ol", { className: "flow-final", start: 8 },
    carte("8", "Décision humaine",
      "Un utilisateur valide ou rejette la recommandation, ou résout l'incident. Aucun arrosage automatique : l'intervention réelle s'enregistre dans Irrigation et interventions.", "flow-human"));
  conteneur.replaceChildren(etapes, el("p", { className: "flow-split" }, "Selon le résultat du contrôle"), branches, decision);
}

if (session) {
  construireGabarit(session);
  construireSchemaMesure();
  renderMeasurements();
  activerRecherche();
  $("#gaugeZone").addEventListener("change", renderGauge);
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
  actualiserAuto(charger);
}
