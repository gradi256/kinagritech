// Module 4 du backend : mesures reçues du robot (src/routes/mesures.rs).
import { apiRequest } from "../noyau/api.js?v=20261112-3";
import { formatDateTime, parseServerDate } from "../noyau/dates.js?v=20261112-3";

export const listMeasurements = async () => {
  const mesures = await apiRequest("/mesures");
  return (mesures || []).map(m => ({
    id: m.id,
    reference: `MES-${String(m.id).padStart(3, "0")}`,
    zoneId: m.zone_id,
    zone: `${m.zoneNom || `Zone #${m.zone_id}`} · ${m.parcelleNom || "Parcelle inconnue"}`,
    date: formatDateTime(m.horodatage),
    timestamp: parseServerDate(m.horodatage)?.getTime() ?? 0,
    index: m.indice_relatif == null ? null : Number(m.indice_relatif),
    valid: m.statut === "valide"
  }));
};
