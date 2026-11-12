// Module 5 du backend : seuils, journal des seuils, recommandations et arrosages manuels
// (src/routes/irrigation.rs).
import { apiRequest } from "../noyau/api.js?v=20261113-1";
import { formatDateTime } from "../noyau/dates.js?v=20261113-1";

export const getSeuil = async zoneId => apiRequest(`/seuils/${zoneId}`);

export const setSeuil = async (zoneId, valeurBasse, valeurHaute) => apiRequest(`/seuils/${zoneId}`, {
  method: "PUT",
  body: JSON.stringify({ valeurBasse, valeurHaute })
});

export const getSeuilHistory = async () => apiRequest("/journal/seuils");

// Seuils réels de chaque zone (GET /api/seuils/{zoneId}) : { [zoneId]: { basse, haute, defaut } }.
export async function loadSeuils(zones) {
  const entries = await Promise.all(zones.map(zone => getSeuil(zone.id)
    .then(seuil => [zone.id, { basse: Number(seuil.valeurBasse), haute: Number(seuil.valeurHaute), defaut: !seuil.id }])
    .catch(error => { if (error.status !== 401) console.warn(`Seuil indisponible pour la zone ${zone.id}:`, error); return [zone.id, null]; })));
  return Object.fromEntries(entries.filter(([, seuil]) => seuil));
}

export const listRecommendations = async () => apiRequest("/recommandations");

export const decideRecommendation = async (id, decision, commentaire) => apiRequest(`/recommandations/${id}`, {
  method: "PATCH", body: JSON.stringify(commentaire ? { decision, commentaire } : { decision })
});

export const listInterventions = async () => {
  const list = await apiRequest("/arrosages-manuels");
  return (list || []).map(item => ({
    id: item.id,
    reference: `INT-${String(item.id).padStart(3, "0")}`,
    zone: `${item.zoneNom || `Zone #${item.zoneId}`} · ${item.parcelleNom || "Parcelle inconnue"}`,
    operator: item.utilisateurNom || "—",
    utilisateurId: item.utilisateurId,
    date: formatDateTime(item.dateHeure),
    duration: `${item.dureeMinutes} min`,
    statut: item.statut,
    status: item.statut === "annulee" ? "Annulée" : "Enregistrée",
    motifAnnulation: item.motifAnnulation
  }));
};

export const cancelIntervention = async (id, motif) => apiRequest(`/arrosages-manuels/${id}/annulation`, {
  method: "PATCH", body: JSON.stringify({ motif })
});

export const createIntervention = async ({ zoneId, durationMinutes }) => apiRequest("/arrosages-manuels", {
  method: "POST",
  body: JSON.stringify({ zoneId, dureeMinutes: durationMinutes })
});
