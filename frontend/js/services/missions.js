// Module 3 du backend : missions, robots, capteurs et résolution d'incident
// (src/routes/missions.rs, robot.rs, capteurs.rs).
import { apiRequest } from "../noyau/api.js?v=20261113-1";
import { formatDate } from "../noyau/dates.js?v=20261113-1";

export const listMissions = async () => {
  const missions = await apiRequest("/missions");
  const statusMap = {
    planifiee: "Planifiée", "planifiée": "Planifiée", en_cours: "En cours",
    terminee: "Terminée", "terminée": "Terminée", interrompue: "Interrompue"
  };
  return (missions || []).map(m => ({
    id: m.id,
    reference: `MIS-${String(m.id).padStart(3, "0")}`,
    parcel: m.parcelleNom || "Aucune étape",
    robot: m.robotNom || "—",
    robotId: m.robotId,
    responsable: m.utilisateurNom || "—",
    zones: (m.zones || []).map(z => z.zoneNom),
    date: formatDate(m.dateCreation),
    status: statusMap[m.etat] || m.etat
  }));
};

// zoneIds : identifiants numériques réels, dans l'ordre de parcours choisi.
export const createMission = async ({ robotId, zoneIds }) => apiRequest("/missions", {
  method: "POST",
  body: JSON.stringify({
    robotId,
    zones: zoneIds.map((zoneId, index) => ({ zoneId, ordre: index + 1 }))
  })
});

export const getMissionDetail = async id => apiRequest(`/missions/${id}`);

export const resolveIncident = async (id, resolution) => apiRequest(`/incidents/${id}/resolution`, {
  method: "PATCH", body: JSON.stringify({ resolution })
});

export const listRobots = async () => apiRequest("/robots");

// Capteurs (inventaire matériel). Les champs détaillés (phase 5) valent null tant qu'ils ne sont pas renseignés.
const versCapteur = c => ({
  id: c.code,
  dbId: c.id,
  type: c.typeCapteur,
  robotId: c.robotId,
  robotNom: c.robotNom ?? null,
  status: c.statut,
  lastSignal: c.dernierSignal || "Non disponible",
  creeLe: c.creeLe,
  libelle: c.libelle, modele: c.modele, fabricant: c.fabricant, numeroSerie: c.numeroSerie,
  uniteMesure: c.uniteMesure, plageMin: c.plageMin, plageMax: c.plageMax, precisionMesure: c.precisionMesure,
  dateInstallation: c.dateInstallation, dateDernierEtalonnage: c.dateDernierEtalonnage,
  zoneId: c.zoneId, zoneNom: c.zoneNom, remarques: c.remarques, misAJourLe: c.misAJourLe,
  nombreMesures: c.nombreMesures ?? null, derniereMesure: c.derniereMesure ?? null
});

export const listSensors = async () => (await apiRequest("/capteurs") || []).map(versCapteur);

// Fiche détaillée : GET /api/capteurs/{id} (identifiant numérique).
export const getSensor = async dbId => versCapteur(await apiRequest(`/capteurs/${dbId}`));

// details : { typeCapteur, robotId, statut?, libelle, modele, fabricant, numeroSerie, uniteMesure, plageMin,
// plageMax, precisionMesure, dateInstallation, dateDernierEtalonnage, zoneId, remarques } (administrateur).
export const createSensor = async ({ id, ...details }) => apiRequest("/capteurs", {
  method: "POST", body: JSON.stringify({ code: id, ...details })
});

export const updateSensor = async (dbId, details) => apiRequest(`/capteurs/${dbId}`, {
  method: "PUT", body: JSON.stringify(details)
});

export const robotName = (robots, id) => robots.find(robot => robot.id === id)?.nom || (id != null ? `Robot #${id}` : "—");
// Libellé d'un robot dans les listes de choix (planification de mission, association d'un capteur).
export const libelleRobot = robot => `${robot.nom}${robot.codeSerie ? ` (${robot.codeSerie})` : ""} — ${robot.statutConnexion || "état inconnu"}`;
