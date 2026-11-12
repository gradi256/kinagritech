// Session : jeton JWT, utilisateur, rôle, déconnexion et garde d'accès des pages internes.
// localStorage ne contient que le jeton, l'utilisateur et les préférences.

const TOKEN_KEY = "roboagri_kin_jwt_token";
const USER_KEY = "roboagri_kin_user";
const DEMO_KEY = "roboagri_demo_session";
// Message transmis d'une page à la suivante (déconnexion, session expirée, accès refusé, bienvenue).
const MESSAGE_KEY = "roboagri_kin_message";

// Adresses calculées depuis l'emplacement de ce module (js/noyau/) : valables depuis index.html comme depuis pages/.
export const URL_ACCUEIL = new URL("../../index.html", import.meta.url).href;
export const URL_TABLEAU_DE_BORD = new URL("../../pages/tableau-de-bord.html", import.meta.url).href;

export const ROLES = { ADMIN: "Administrateur", GESTIONNAIRE: "Gestionnaire" };
export const TOUS_LES_ROLES = [ROLES.ADMIN, ROLES.GESTIONNAIRE];
const libelleRole = role => role === "administrateur" ? ROLES.ADMIN : role === "gestionnaire" ? ROLES.GESTIONNAIRE : null;

export function getAuthToken() {
  return localStorage.getItem(TOKEN_KEY) || sessionStorage.getItem(TOKEN_KEY) || "";
}

export function setAuthSession(token, user) {
  localStorage.setItem(TOKEN_KEY, token);
  if (user) localStorage.setItem(USER_KEY, JSON.stringify(user));
  sessionStorage.setItem(DEMO_KEY, "1");
}

export function clearAuthSession() {
  localStorage.removeItem(TOKEN_KEY);
  sessionStorage.removeItem(TOKEN_KEY);
  localStorage.removeItem(USER_KEY);
  sessionStorage.removeItem(USER_KEY);
  sessionStorage.removeItem(DEMO_KEY);
}

// Revendications du jeton émis par le serveur (user_id, nom, role…). Lecture seule, sans vérification :
// le serveur reste seul juge (401/403).
function revendications() {
  try {
    const part = getAuthToken().split(".")[1];
    if (!part) return null;
    const base64 = part.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(part.length / 4) * 4, "=");
    const json = new TextDecoder().decode(Uint8Array.from(atob(base64), char => char.charCodeAt(0)));
    return JSON.parse(json);
  } catch { return null; }
}

// Identifiant de l'utilisateur connecté, lu dans la revendication `user_id` du jeton
// (la réponse de login ne contient pas d'id). Sert uniquement à l'affichage.
export function currentUserIdFromToken() {
  const id = Number(revendications()?.user_id);
  return Number.isInteger(id) ? id : null;
}

function utilisateurMemorise() {
  try { return JSON.parse(localStorage.getItem(USER_KEY) || "{}"); }
  catch { return {}; }
}

// Rôle affiché : celui du jeton, sinon celui mémorisé depuis la réponse de login.
export function roleCourant() {
  return libelleRole(revendications()?.role) || utilisateurMemorise().role || null;
}

export function utilisateurCourant() {
  const saved = utilisateurMemorise();
  return { nom: saved.nom || revendications()?.nom, identifiant: saved.identifiant };
}

export const sessionValide = () => Boolean(getAuthToken() && roleCourant());

// Messages transmis entre pages par sessionStorage.
export function transmettreMessage(type, texte = "") {
  try { sessionStorage.setItem(MESSAGE_KEY, JSON.stringify({ type, texte })); } catch { /* sans conséquence */ }
}
export function lireMessageTransmis() {
  try {
    const message = JSON.parse(sessionStorage.getItem(MESSAGE_KEY) || "null");
    sessionStorage.removeItem(MESSAGE_KEY);
    return message;
  } catch { return null; }
}

// Garde d'accès : à appeler avant tout rendu. Retourne la session, ou null après avoir lancé la redirection.
export function exigerSession({ roles = TOUS_LES_ROLES } = {}) {
  if (!sessionValide()) {
    window.location.replace(URL_ACCUEIL);
    return null;
  }
  const role = roleCourant();
  if (!roles.includes(role)) {
    transmettreMessage("refus", "Accès refusé : votre compte ne possède pas les permissions nécessaires pour cette page.");
    window.location.replace(URL_TABLEAU_DE_BORD);
    return null;
  }
  return { role, utilisateur: utilisateurCourant() };
}

export function deconnexion() {
  clearAuthSession();
  transmettreMessage("deconnexion", "Vous avez été déconnecté.");
  window.location.assign(URL_ACCUEIL);
}

// 401 d'un utilisateur connecté : jeton expiré ou révoqué (compte désactivé, etc.).
let sessionExpiredHandled = false;
export function handleSessionExpired() {
  if (sessionExpiredHandled) return;
  sessionExpiredHandled = true;
  clearAuthSession();
  transmettreMessage("expiree", "Session expirée, veuillez vous reconnecter.");
  window.location.replace(URL_ACCUEIL);
}
