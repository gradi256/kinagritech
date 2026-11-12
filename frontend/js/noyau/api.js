// Requête vers l'API : en-tête Bearer, délai maximal, enveloppe { data }, gestion du 401.
import { DATA_CONFIG, apiBase } from "./config.js?v=20261112-3";
import { getAuthToken, handleSessionExpired } from "./session.js?v=20261112-3";

// Chargement tolérant d'une liste pour l'affichage initial d'une page : null en cas d'échec.
// 401 : la session expirée est déjà traitée (retour à l'accueil), inutile de répéter l'avertissement.
export const safe = (promise, label) => promise.catch(e => {
  if (e.status !== 401) console.warn(`Erreur chargement ${label}:`, e);
  return null;
});

export async function apiRequest(path, options = {}) {
  if (!DATA_CONFIG.API_BASE_URL) throw new Error("L'adresse de l'API n'est pas configurée.");
  const controller = new AbortController();
  const timeout = window.setTimeout(() => controller.abort(), DATA_CONFIG.REQUEST_TIMEOUT_MS);
  try {
    const headers = {
      "Content-Type": "application/json",
      ...(options.headers || {})
    };
    const token = getAuthToken();
    if (token && !headers["Authorization"]) {
      headers["Authorization"] = `Bearer ${token}`;
    }
    const { isLogin, ...fetchOptions } = options;
    const response = await fetch(`${apiBase()}${path}`, {
      ...fetchOptions,
      headers,
      signal: controller.signal
    });
    const payload = response.status === 204 ? null : await response.json().catch(() => null);
    if (!response.ok) {
      // 401 sur le login = identifiants incorrects ; 401 ailleurs = jeton expiré ou invalide.
      if (response.status === 401 && !isLogin) {
        handleSessionExpired();
        const expired = new Error("Session expirée, veuillez vous reconnecter.");
        expired.status = 401;
        throw expired;
      }
      const errMsg = payload?.message || payload?.error || `Erreur serveur (${response.status}).`;
      const error = new Error(errMsg);
      error.status = response.status;
      throw error;
    }
    return payload?.data ?? payload;
  } finally {
    window.clearTimeout(timeout);
  }
}
