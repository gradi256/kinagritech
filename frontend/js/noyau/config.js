// Configuration de l'accès à l'API REST Axum & SQLx (même origine que le frontend).
// Contrats : kin_agri_tech/orchestration/contrats-api-phase2.md.

export const DATA_CONFIG = {
  API_BASE_URL: "/api",
  REQUEST_TIMEOUT_MS: 12000
};

// Adresse de base de l'API sans barre oblique finale.
export const apiBase = () => DATA_CONFIG.API_BASE_URL.replace(/\/$/, "");
