// Lignes de tableaux partagées entre une page et l'export CSV de la page Rapports
// (missions, interventions, mesures, incidents), et lecture d'une mesure selon les seuils de sa zone.
// Ce module ne fait aucun rendu à son chargement : il est importé par les scripts de page.
import { cell, emptyRow, formatIndex, statusBadge } from "../noyau/dom.js?v=20261113-1";

const DECISION_LABELS = { en_attente: "En attente", validee: "Validée", rejetee: "Rejetée" };
export { DECISION_LABELS };

// En-têtes identiques à ceux des tableaux des pages (la dernière colonne « Action » n'est pas exportée).
export const ENTETES = {
  missions: ["Référence", "Robot", "Parcours", "Date", "État", "Action"],
  interventions: ["Référence", "Zone", "Opérateur", "Date", "Durée", "Statut", "Action"],
  measurements: ["Référence", "Zone", "Date et heure", "Indice", "Validité", "Lecture selon les seuils de la zone"],
  incidents: ["Référence", "Robot", "Type", "Date", "État", "Action"]
};

// Lecture d'une mesure selon les seuils réels de sa zone.
// "invalid" : mesure invalide, jamais classée ; "unknown" : seuil de la zone indisponible.
export function decisionFor(measure, seuils) {
  if (!measure.valid || measure.index == null) return "invalid";
  const seuil = seuils[measure.zoneId];
  if (!seuil) return "unknown";
  if (measure.index < seuil.basse) return "low";
  if (measure.index > seuil.haute) return "high";
  return "mid";
}

export function measurementDecisionText(measure, recommendation, seuils) {
  const decision = decisionFor(measure, seuils);
  if (decision === "invalid") return "Mesure invalide — aucune recommandation";
  if (decision === "unknown") return "Seuil de la zone indisponible";
  const seuil = seuils[measure.zoneId];
  let text = decision === "low"
    ? `Sous le seuil bas (${formatIndex(seuil.basse)}) — arrosage recommandé`
    : decision === "high"
      ? `Au-dessus du seuil haut (${formatIndex(seuil.haute)}) — aucune action`
      : `Entre les seuils (${formatIndex(seuil.basse)}–${formatIndex(seuil.haute)}) — aucune action`;
  if (recommendation) {
    const label = DECISION_LABELS[recommendation.decision] || recommendation.decision;
    text += ` · recommandation REC-${String(recommendation.id).padStart(3, "0")} : ${label.toLocaleLowerCase("fr")}`;
  } else if (decision === "low") {
    text += " · aucune recommandation enregistrée par le serveur";
  }
  return text;
}

const ligneAvecStatut = (valeurs, statut) => {
  const row = document.createElement("tr");
  valeurs.forEach(value => row.append(cell(value)));
  const status = document.createElement("td"); status.append(statusBadge(statut)); row.append(status);
  return row;
};

export const ligneMission = mission => {
  const parcours = mission.zones.length ? `${mission.parcel} · ${mission.zones.join(" → ")}` : mission.parcel;
  return ligneAvecStatut([mission.reference, mission.robot, parcours, mission.date], mission.status);
};

export const ligneIntervention = item => ligneAvecStatut([item.reference, item.zone, item.operator, item.date, item.duration], item.status);

export const ligneIncident = inc => ligneAvecStatut([inc.reference, inc.robot, inc.type, inc.date], inc.status);

export function ligneMesure(m, recommendation, seuils) {
  const row = document.createElement("tr");
  [m.reference, m.zone, m.date, m.valid ? formatIndex(m.index) : "—"].forEach(v => row.append(cell(v)));
  const validity = document.createElement("td"); validity.append(statusBadge(m.valid ? "Valide" : "Invalide")); row.append(validity);
  row.append(cell(measurementDecisionText(m, recommendation, seuils)));
  return row;
}

// Messages des tableaux vides.
export const VIDES = {
  missions: [6, "Aucune mission enregistrée sur le serveur."],
  interventions: [7, "Aucune intervention enregistrée sur le serveur."],
  measurements: [6, "Aucune mesure reçue du serveur."],
  incidents: [6, "Aucun incident enregistré sur le serveur."]
};

// Tableau hors page (non affiché) au même format, pour l'export CSV depuis la page Rapports.
export function tableauDetache(type, lignes) {
  const table = document.createElement("table");
  const thead = document.createElement("thead"); const tr = document.createElement("tr");
  ENTETES[type].forEach(texte => { const th = document.createElement("th"); th.textContent = texte; tr.append(th); });
  thead.append(tr);
  const tbody = document.createElement("tbody");
  if (!lignes.length) emptyRow(tbody, ...VIDES[type]);
  // Les lignes de page ont une cellule d'actions en plus ; elle est ajoutée vide pour garder l'alignement.
  lignes.forEach(row => { if (ENTETES[type].at(-1) === "Action") row.append(document.createElement("td")); tbody.append(row); });
  table.append(thead, tbody);
  return table;
}
