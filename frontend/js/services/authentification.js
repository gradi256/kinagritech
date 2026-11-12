// Module 1 du backend : authentification, demandes de compte et utilisateurs (src/routes/auth.rs, users.rs).
import { apiRequest } from "../noyau/api.js?v=20261113-1";

export const login = async (username, password) => apiRequest("/auth/login", {
  method: "POST",
  isLogin: true,
  body: JSON.stringify({
    identifiantConnexion: username,
    motDePasse: password
  })
});

// Demande de compte publique (sans jeton) : le compte n'existe qu'après approbation.
export const requestAccount = async ({ nom, identifiantConnexion, motDePasse, motif }) => apiRequest("/auth/demandes-compte", {
  method: "POST", isLogin: true,
  body: JSON.stringify({ nom, identifiantConnexion, motDePasse, ...(motif ? { motif } : {}) })
});

export const listAccountRequests = async () => apiRequest("/demandes-compte");

export const decideAccountRequest = async (id, decision, motifRejet) => apiRequest(`/demandes-compte/${id}`, {
  method: "PATCH", body: JSON.stringify({ decision, ...(motifRejet ? { motifRejet } : {}) })
});

export const listUsers = async () => apiRequest("/utilisateurs");

export const setUserStatus = async (id, actif) => apiRequest(`/utilisateurs/${id}/statut`, {
  method: "PATCH", body: JSON.stringify({ actif })
});

export const createUser = async user => apiRequest("/utilisateurs", {
  method: "POST",
  body: JSON.stringify({
    nom: user.nom,
    identifiantConnexion: user.identifiantConnexion,
    motDePasse: user.motDePasse,
    role: user.role
  })
});
