// Module 6 du backend : synthèse, historiques, missions mensuelles, activités, journal des incidents, export
// (src/routes/rapports.rs). Contient aussi l'état du service (GET /api/health, route publique hors module).
import { apiRequest } from "../noyau/api.js?v=20261113-1";
import { apiBase } from "../noyau/config.js?v=20261113-1";
import { formatDateTime } from "../noyau/dates.js?v=20261113-1";
import { getAuthToken } from "../noyau/session.js?v=20261113-1";

export const incidentTypeLabel = type => {
  if (!type) return "Incident";
  const text = String(type).replace(/_/g, " ");
  return text.charAt(0).toUpperCase() + text.slice(1);
};

export const getDashboard = async () => apiRequest("/rapports/synthese");

export const getMonthlyMissions = async () => apiRequest("/rapports/missions-mensuelles");

export const getRecentActivities = async () => apiRequest("/rapports/activites-recentes");

export const getHumidityHistory = async (limite = 7) => apiRequest(`/rapports/historique-mesures?limite=${limite}`);

export const listIncidents = async () => {
  const incidents = await apiRequest("/rapports/incidents");
  return (incidents || []).map(inc => ({
    id: inc.id,
    reference: `INC-${String(inc.id).padStart(3, "0")}`,
    missionId: inc.missionId,
    robot: inc.robotNom || "—",
    type: incidentTypeLabel(inc.typeIncident),
    date: formatDateTime(inc.horodatage),
    statut: inc.statut,
    status: inc.statut === "resolu" ? "Résolu" : "Ouvert",
    details: inc.description || "",
    resolution: inc.resolution,
    resoluLe: inc.resoluLe
  }));
};

// Rapport consolidé CSV généré par le serveur (fichier binaire : hors enveloppe JSON d'apiRequest).
export async function exportRapportCsv() {
  const response = await fetch(`${apiBase()}/rapports/export?format=csv`, {
    headers: { Authorization: `Bearer ${getAuthToken()}` }
  });
  if (!response.ok) throw new Error(`Erreur serveur (${response.status}).`);
  return response.blob();
}

// État du service : true si le serveur répond « ok ». Lève une erreur s'il est injoignable.
export async function etatService() {
  const response = await fetch(`${apiBase()}/health`);
  const payload = await response.json().catch(() => null);
  return response.ok && payload?.status === "ok";
}
