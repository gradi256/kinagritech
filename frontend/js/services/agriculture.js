// Module 2 du backend : parcelles, zones et cultures (src/routes/parcelles.rs, zones.rs, cultures.rs).
import { apiRequest } from "../noyau/api.js?v=20261113-1";

export const listParcels = async () => {
  const parcelles = await apiRequest("/parcelles");
  return (parcelles || []).map(p => ({
    id: p.id,
    code: `PAR-${String(p.id).padStart(3, "0")}`,
    name: p.nom,
    localisation: p.localisation
  }));
};

export const listCultures = async () => {
  const cultures = await apiRequest("/cultures");
  return (cultures || []).map(c => ({ id: c.id, name: c.nom }));
};

// Retourne la culture réelle : existante (même nom, sans tenir compte de la casse) ou créée sur le serveur.
export const resolveCulture = async cropName => {
  const cultures = await listCultures();
  const matched = cultures.find(c => c.name.toLocaleLowerCase("fr") === cropName.toLocaleLowerCase("fr"));
  if (matched) return matched;
  const created = await apiRequest("/cultures", { method: "POST", body: JSON.stringify({ nom: cropName }) });
  return { id: created.id, name: created.nom };
};

export const createParcel = async parcel => {
  const culture = await resolveCulture(parcel.crop);
  const createdParcelle = await apiRequest("/parcelles", {
    method: "POST",
    body: JSON.stringify({ nom: parcel.name, localisation: parcel.localisation })
  });
  const failures = [];
  for (let i = 1; i <= parcel.zones; i++) {
    try {
      await apiRequest("/zones", {
        method: "POST",
        body: JSON.stringify({
          nom: `Zone ${String(i).padStart(2, "0")}`,
          ordreParcours: i,
          parcelleId: createdParcelle.id,
          cultureId: culture.id,
          localisation: parcel.localisation
        })
      });
    } catch (err) {
      failures.push(`Zone ${i} : ${err.message}`);
    }
  }
  return { parcelle: createdParcelle, failures };
};

export const deleteParcel = async id => apiRequest(`/parcelles/${id}`, { method: "DELETE" });

// Modification d'une parcelle (administrateur) : PUT /api/parcelles/{id}.
export const updateParcel = async (id, { name, localisation }) => apiRequest(`/parcelles/${id}`, {
  method: "PUT", body: JSON.stringify({ nom: name, localisation })
});

export const listZones = async () => {
  const zones = await apiRequest("/zones");
  return (zones || []).map(z => ({
    id: z.id,
    code: `ZON-${String(z.id).padStart(3, "0")}`,
    name: z.nom,
    parcelId: z.parcelleId,
    parcelleNom: z.parcelleNom,
    cultureId: z.cultureId,
    cultureNom: z.cultureNom,
    ordreParcours: z.ordreParcours,
    localisation: z.localisation || ""
  }));
};

// zonesExistantes : zones déjà chargées, pour placer la nouvelle zone en fin de parcours de sa parcelle.
export const createZone = async ({ parcelId, name, cultureId, localisation }, zonesExistantes) => {
  const existing = zonesExistantes.filter(z => z.parcelId === parcelId);
  const nextOrdre = existing.reduce((max, z) => Math.max(max, Number(z.ordreParcours) || 0), 0) + 1;
  return apiRequest("/zones", {
    method: "POST",
    body: JSON.stringify({
      nom: name,
      ordreParcours: nextOrdre,
      parcelleId: parcelId,
      cultureId,
      localisation: localisation || null
    })
  });
};

// Modification d'une zone (administrateur) : PUT /api/zones/{id}, tous les champs modifiables envoyés.
export const updateZone = async (id, { name, localisation, ordreParcours, parcelId, cultureId }) => apiRequest(`/zones/${id}`, {
  method: "PUT",
  body: JSON.stringify({ nom: name, localisation: localisation || null, ordreParcours, parcelleId: parcelId, cultureId })
});

// Suppression d'une zone vierge (administrateur) : DELETE /api/zones/{id} ; 409 si historique.
export const deleteZone = async id => apiRequest(`/zones/${id}`, { method: "DELETE" });

export const zoneLabel = zone => `${zone.name} · ${zone.parcelleNom || "Parcelle inconnue"}`;
export const zonesOfParcel = (zones, parcelId) => zones
  .filter(zone => zone.parcelId === parcelId)
  .sort((a, b) => (a.ordreParcours || 0) - (b.ordreParcours || 0));
