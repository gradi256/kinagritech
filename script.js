"use strict";

/* ROBOAGRI-KIN — Frontend HTML/CSS/JS natif.
   Toutes les données affichées proviennent de l'API REST Axum & SQLx (kin_agri_tech).
   Contrats : kin_agri_tech/orchestration/contrats-api-phase2.md.
*/

const STORAGE_KEY = "roboagri_kin_frontend_v5";
const TOKEN_KEY = "roboagri_kin_jwt_token";
const USER_KEY = "roboagri_kin_user";

const DATA_CONFIG = {
  API_BASE_URL: "http://127.0.0.1:8080/api",
  REQUEST_TIMEOUT_MS: 12000
};

// Dates serveur : "YYYY-MM-DD HH:MM:SS" (UTC, écrit par SQLite) ou RFC 3339.
function parseServerDate(value) {
  if (!value) return null;
  const text = String(value);
  const normalized = /^\d{4}-\d{2}-\d{2} \d{2}:\d{2}(:\d{2}(\.\d+)?)?$/.test(text) ? `${text.replace(" ", "T")}Z` : text;
  const date = new Date(normalized);
  return Number.isNaN(date.getTime()) ? null : date;
}
const formatDateTime = value => parseServerDate(value)?.toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" }) ?? "—";
const formatDate = value => parseServerDate(value)?.toLocaleDateString("fr-FR") ?? "—";
const formatIndex = value => (value == null || Number.isNaN(Number(value))) ? "—" : Number(value).toLocaleString("fr-FR", { maximumFractionDigits: 2 });

// Gestion de la session et du jeton JWT
function getAuthToken() {
  return localStorage.getItem(TOKEN_KEY) || sessionStorage.getItem(TOKEN_KEY) || "";
}

function setAuthSession(token, user) {
  localStorage.setItem(TOKEN_KEY, token);
  if (user) localStorage.setItem(USER_KEY, JSON.stringify(user));
  sessionStorage.setItem("roboagri_demo_session", "1");
}

// Identifiant de l'utilisateur connecté, lu dans la revendication `user_id` du jeton émis par le serveur
// (la réponse de login ne contient pas d'id). Sert uniquement à afficher le bouton « Annuler » à l'auteur ;
// le serveur reste seul juge (403 sinon).
function currentUserIdFromToken() {
  try {
    const part = getAuthToken().split(".")[1];
    if (!part) return null;
    const base64 = part.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(part.length / 4) * 4, "=");
    const json = new TextDecoder().decode(Uint8Array.from(atob(base64), char => char.charCodeAt(0)));
    const id = Number(JSON.parse(json).user_id);
    return Number.isInteger(id) ? id : null;
  } catch { return null; }
}

function clearAuthSession() {
  localStorage.removeItem(TOKEN_KEY);
  sessionStorage.removeItem(TOKEN_KEY);
  localStorage.removeItem(USER_KEY);
  sessionStorage.removeItem(USER_KEY);
  sessionStorage.removeItem("roboagri_demo_session");
}

async function apiRequest(path, options = {}) {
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
    const response = await fetch(`${DATA_CONFIG.API_BASE_URL.replace(/\/$/, "")}${path}`, {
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

const dataGateway = {
  // Module 1 : Authentification
  login: async (username, password) => {
    return apiRequest("/auth/login", {
      method: "POST",
      isLogin: true,
      body: JSON.stringify({
        identifiantConnexion: username,
        motDePasse: password
      })
    });
  },

  // Demande de compte publique (sans jeton) : le compte n'existe qu'après approbation.
  requestAccount: async ({ nom, identifiantConnexion, motDePasse, motif }) => apiRequest("/auth/demandes-compte", {
    method: "POST", isLogin: true,
    body: JSON.stringify({ nom, identifiantConnexion, motDePasse, ...(motif ? { motif } : {}) })
  }),

  listAccountRequests: async () => apiRequest("/demandes-compte"),

  decideAccountRequest: async (id, decision, motifRejet) => apiRequest(`/demandes-compte/${id}`, {
    method: "PATCH", body: JSON.stringify({ decision, ...(motifRejet ? { motifRejet } : {}) })
  }),

  listUsers: async () => {
    return apiRequest("/utilisateurs");
  },

  setUserStatus: async (id, actif) => apiRequest(`/utilisateurs/${id}/statut`, {
    method: "PATCH", body: JSON.stringify({ actif })
  }),

  createUser: async user => {
    return apiRequest("/utilisateurs", {
      method: "POST",
      body: JSON.stringify({
        nom: user.nom,
        identifiantConnexion: user.identifiantConnexion,
        motDePasse: user.motDePasse,
        role: user.role
      })
    });
  },

  // Module 2 : Gestion Agricole (Parcelles, Zones, Cultures)
  listParcels: async () => {
    const parcelles = await apiRequest("/parcelles");
    return (parcelles || []).map(p => ({
      id: p.id,
      code: `PAR-${String(p.id).padStart(3, "0")}`,
      name: p.nom,
      localisation: p.localisation
    }));
  },

  listCultures: async () => {
    const cultures = await apiRequest("/cultures");
    return (cultures || []).map(c => ({ id: c.id, name: c.nom }));
  },

  // Retourne la culture réelle : existante (même nom, sans tenir compte de la casse) ou créée sur le serveur.
  resolveCulture: async cropName => {
    const cultures = await dataGateway.listCultures();
    const matched = cultures.find(c => c.name.toLocaleLowerCase("fr") === cropName.toLocaleLowerCase("fr"));
    if (matched) return matched;
    const created = await apiRequest("/cultures", { method: "POST", body: JSON.stringify({ nom: cropName }) });
    return { id: created.id, name: created.nom };
  },

  createParcel: async parcel => {
    const culture = await dataGateway.resolveCulture(parcel.crop);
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
  },

  deleteParcel: async id => apiRequest(`/parcelles/${id}`, { method: "DELETE" }),

  listZones: async () => {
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
  },

  createZone: async ({ parcelId, name, cultureId, localisation }) => {
    const existing = state.zones.filter(z => z.parcelId === parcelId);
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
  },

  // Module 3 : Missions
  listMissions: async () => {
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
  },

  // zoneIds : identifiants numériques réels, dans l'ordre de parcours choisi.
  createMission: async ({ robotId, zoneIds }) => {
    return apiRequest("/missions", {
      method: "POST",
      body: JSON.stringify({
        robotId,
        zones: zoneIds.map((zoneId, index) => ({ zoneId, ordre: index + 1 }))
      })
    });
  },

  getMissionDetail: async id => {
    return apiRequest(`/missions/${id}`);
  },

  // Module 4 : Mesures & Incidents
  listMeasurements: async () => {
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
  },

  listRecommendations: async () => apiRequest("/recommandations"),

  decideRecommendation: async (id, decision, commentaire) => apiRequest(`/recommandations/${id}`, {
    method: "PATCH", body: JSON.stringify(commentaire ? { decision, commentaire } : { decision })
  }),

  listIncidents: async () => {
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
  },

  resolveIncident: async (id, resolution) => apiRequest(`/incidents/${id}/resolution`, {
    method: "PATCH", body: JSON.stringify({ resolution })
  }),

  // Module 5 : Irrigation & Interventions
  listInterventions: async () => {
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
  },

  cancelIntervention: async (id, motif) => apiRequest(`/arrosages-manuels/${id}/annulation`, {
    method: "PATCH", body: JSON.stringify({ motif })
  }),

  createIntervention: async ({ zoneId, durationMinutes }) => {
    return apiRequest("/arrosages-manuels", {
      method: "POST",
      body: JSON.stringify({ zoneId, dureeMinutes: durationMinutes })
    });
  },

  // Module 6 : Supervision
  getDashboard: async () => {
    return apiRequest("/rapports/synthese");
  },

  getMonthlyMissions: async () => {
    return apiRequest("/rapports/missions-mensuelles");
  },

  getRecentActivities: async () => {
    return apiRequest("/rapports/activites-recentes");
  },

  // Capteurs (inventaire matériel)
  listSensors: async () => {
    const capteurs = await apiRequest("/capteurs");
    return (capteurs || []).map(c => ({
      id: c.code,
      dbId: c.id,
      type: c.typeCapteur,
      robotId: c.robotId,
      status: c.statut,
      lastSignal: c.dernierSignal || "Non disponible"
    }));
  },

  createSensor: async ({ id, type, robotId }) => apiRequest("/capteurs", {
    method: "POST", body: JSON.stringify({ hardwareId: id, type, robotId })
  }),

  // Irrigation : seuils par zone (Administrateur)
  getSeuil: async zoneId => {
    return apiRequest(`/seuils/${zoneId}`);
  },

  setSeuil: async (zoneId, valeurBasse, valeurHaute) => {
    return apiRequest(`/seuils/${zoneId}`, {
      method: "PUT",
      body: JSON.stringify({ valeurBasse, valeurHaute })
    });
  },

  getSeuilHistory: async () => {
    return apiRequest("/journal/seuils");
  },

  getHumidityHistory: async (limite = 7) => {
    return apiRequest(`/rapports/historique-mesures?limite=${limite}`);
  },

  listRobots: async () => {
    return apiRequest("/robots");
  }
};

const titles = {
  dashboard: "Tableau de bord", parcels: "Parcelles et cultures", missions: "Missions",
  measurements: "Mesures et recommandations", interventions: "Irrigation et interventions", incidents: "Incidents",
  zones: "Zones agricoles", reports: "Rapports et statistiques", calibration: "Étalonnage et seuils",
  sensors: "Capteurs", robot: "Robots", users: "Utilisateurs", settings: "Paramètres"
};

const permissions = {
  dashboard: ["Administrateur", "Gestionnaire"],
  parcels: ["Administrateur", "Gestionnaire"],
  zones: ["Administrateur", "Gestionnaire"],
  sensors: ["Administrateur", "Gestionnaire"],
  robot: ["Administrateur", "Gestionnaire"],
  settings: ["Administrateur"],
  missions: ["Administrateur", "Gestionnaire"],
  measurements: ["Administrateur", "Gestionnaire"],
  interventions: ["Administrateur", "Gestionnaire"],
  incidents: ["Administrateur", "Gestionnaire"],
  reports: ["Administrateur", "Gestionnaire"],
  calibration: ["Administrateur", "Gestionnaire"],
  users: ["Administrateur"]
};

// Aucun jeu de données de démonstration : tout provient du serveur après connexion.
const emptyCollections = () => ({
  users: [], parcels: [], zones: [], cultures: [], missions: [], interventions: [],
  measurements: [], incidents: [], sensors: [], robots: [], recommendations: [], seuils: {},
  accountRequests: []
});

function loadActivePage() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY) || "{}");
    return typeof saved.activePage === "string" ? saved.activePage : "dashboard";
  } catch { return "dashboard"; }
}

const state = { role: null, user: null, ...emptyCollections(), activePage: loadActivePage() };
const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
let toastTimer;

// Seule la page active est conservée localement (avec le jeton, l'utilisateur et les préférences).
function persistState() {
  try { localStorage.setItem(STORAGE_KEY, JSON.stringify({ activePage: state.activePage })); }
  catch { /* stockage indisponible : sans conséquence sur les données serveur */ }
}

function notify(message) {
  const toast = $("#toast");
  if (!toast) return;
  toast.textContent = message;
  toast.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => { toast.hidden = true; }, 3200);
}

function canAccess(page) { return page === "dashboard" || Boolean(permissions[page]?.includes(state.role)); }

function showPage(page) {
  if (!titles[page]) return;
  if (!canAccess(page)) return notify("Accès refusé : votre compte ne possède pas les permissions nécessaires pour cette page.");
  state.activePage = page;
  persistState();
  $$(".page").forEach(section => section.classList.toggle("active", section.id === `page-${page}`));
  $$(".nav-link").forEach(button => {
    const active = button.dataset.page === page;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page"); else button.removeAttribute("aria-current");
  });
  $("#breadcrumb").textContent = titles[page];
  $("#sidebar").classList.remove("open");
  if (page === "users" && state.role === "Administrateur" && getAuthToken()) reloadAccountRequests();
}

function refreshRoleAccess() {
  $$(".nav-link[data-page]").forEach(button => { button.hidden = !canAccess(button.dataset.page); });
  $$(".page[data-roles]").forEach(section => { section.hidden = !canAccess(section.id.replace("page-", "")); });
  $$('[data-roles]:not(.nav-link):not(.page)').forEach(control => {
    control.hidden = !control.dataset.roles.split(",").map(role => role.trim()).includes(state.role);
  });
  if (state.role && !canAccess(state.activePage)) showPage("dashboard");
}

function renderCurrentUser() {
  const nameEl = $("#currentUserName");
  const roleEl = $("#currentUserRole");
  const avatarEl = $("#currentUserAvatar");
  if (!nameEl || !roleEl) return;
  const nom = state.user?.nom || "—";
  nameEl.textContent = nom;
  roleEl.textContent = state.role || "—";
  if (avatarEl) avatarEl.textContent = nom.trim().charAt(0).toUpperCase() || "U";
}

function cell(value) { const td = document.createElement("td"); td.textContent = value ?? "—"; return td; }

const STATUS_TONES = {
  ok: ["actif", "terminée", "enregistrée", "valide", "résolu", "validée", "connecté"],
  warn: ["planifiée", "en cours", "à connecter", "ouvert", "interrompue", "en attente", "hors ligne"],
  bad: ["désactivé", "annulée", "invalide", "rejetée", "inactif"]
};

function statusBadge(value) {
  const key = String(value).toLocaleLowerCase("fr");
  const tone = Object.keys(STATUS_TONES).find(name => STATUS_TONES[name].includes(key)) || "neutral";
  const span = document.createElement("span"); span.className = `status status-${tone}`; span.textContent = value; return span;
}

const zoneLabel = zone => `${zone.name} · ${zone.parcelleNom || "Parcelle inconnue"}`;
const zonesOfParcel = parcelId => state.zones
  .filter(zone => zone.parcelId === parcelId)
  .sort((a, b) => (a.ordreParcours || 0) - (b.ordreParcours || 0));
const findZoneById = id => state.zones.find(zone => zone.id === Number(id));
const DECISION_LABELS = { en_attente: "En attente", validee: "Validée", rejetee: "Rejetée" };
const incidentTypeLabel = type => {
  if (!type) return "Incident";
  const text = String(type).replace(/_/g, " ");
  return text.charAt(0).toUpperCase() + text.slice(1);
};
const robotName = id => state.robots.find(robot => robot.id === id)?.nom || (id != null ? `Robot #${id}` : "—");

// Lecture d'une mesure selon les seuils réels de sa zone (GET /api/seuils/{zoneId}).
// "invalid" : mesure invalide, jamais classée ; "unknown" : seuil de la zone indisponible.
function decisionFor(measure) {
  if (!measure.valid || measure.index == null) return "invalid";
  const seuil = state.seuils[measure.zoneId];
  if (!seuil) return "unknown";
  if (measure.index < seuil.basse) return "low";
  if (measure.index > seuil.haute) return "high";
  return "mid";
}

async function loadSeuils() {
  const entries = await Promise.all(state.zones.map(zone => dataGateway.getSeuil(zone.id)
    .then(seuil => [zone.id, { basse: Number(seuil.valeurBasse), haute: Number(seuil.valeurHaute), defaut: !seuil.id }])
    .catch(error => { if (error.status !== 401) console.warn(`Seuil indisponible pour la zone ${zone.id}:`, error); return [zone.id, null]; })));
  state.seuils = Object.fromEntries(entries.filter(([, seuil]) => seuil));
}

// Fenêtre de saisie de texte (commentaire, motif, résolution) avec confirmation explicite.
function askText({ title, message, label, required, confirmLabel }) {
  return new Promise(resolve => {
    const dialog = $("#textPromptModal"); const form = $("#textPromptForm"); const input = $("#textPromptInput");
    $("#textPromptTitle").textContent = title;
    $("#textPromptMessage").textContent = message;
    $("#textPromptLabel").textContent = label;
    $("#textPromptConfirm").textContent = confirmLabel || "Confirmer";
    input.value = ""; input.required = Boolean(required);
    const cancelButtons = $$("[data-text-cancel]", dialog);
    const finish = value => {
      form.removeEventListener("submit", onSubmit);
      dialog.removeEventListener("cancel", onCancel);
      cancelButtons.forEach(button => button.removeEventListener("click", onCancel));
      if (dialog.open) dialog.close();
      resolve(value);
    };
    const onSubmit = event => {
      event.preventDefault();
      const value = input.value.trim();
      if (required && !value) {
        input.setCustomValidity("Ce champ est obligatoire."); input.reportValidity(); input.setCustomValidity("");
        return;
      }
      finish(value);
    };
    const onCancel = event => { event.preventDefault(); finish(null); };
    form.addEventListener("submit", onSubmit);
    dialog.addEventListener("cancel", onCancel);
    cancelButtons.forEach(button => button.addEventListener("click", onCancel));
    dialog.showModal();
    input.focus();
  });
}

function emptyRow(body, colSpan, message) {
  const row = document.createElement("tr");
  const td = cell(message); td.colSpan = colSpan; td.className = "empty-row";
  row.append(td); body.append(row);
}

async function reloadInterventions() {
  try { state.interventions = await dataGateway.listInterventions(); }
  catch (error) { notify(`Rechargement des interventions impossible : ${error.message}`); }
  renderInterventions(); updateDashboard();
}

async function reloadMissions() {
  try { state.missions = await dataGateway.listMissions(); }
  catch (error) { notify(`Rechargement des missions impossible : ${error.message}`); }
  renderMissions(); updateDashboard();
}

async function reloadIncidents() {
  try { state.incidents = await dataGateway.listIncidents(); }
  catch (error) { notify(`Rechargement des incidents impossible : ${error.message}`); }
  renderIncidents(); updateDashboard();
}

async function reloadRecommendations() {
  try { state.recommendations = await dataGateway.listRecommendations() || []; }
  catch (error) { notify(`Rechargement des recommandations impossible : ${error.message}`); }
  renderRecommendations(); renderMeasurements();
}

async function reloadUsers() {
  try { state.users = await dataGateway.listUsers() || []; }
  catch (error) { notify(`Rechargement des utilisateurs impossible : ${error.message}`); }
  renderUsers();
}

async function reloadAccountRequests() {
  try { state.accountRequests = await dataGateway.listAccountRequests() || []; }
  catch (error) { if (error.status !== 401) notify(`Chargement des demandes de compte impossible : ${error.message}`); }
  renderAccountRequests();
}

async function reloadSensors() {
  try { state.sensors = await dataGateway.listSensors(); }
  catch (error) { notify(`Rechargement des capteurs impossible : ${error.message}`); }
  renderSensors();
}

function fillRobotSelect(select) {
  if (!select) return;
  const previous = select.value; select.replaceChildren();
  state.robots.forEach(robot => {
    const option = document.createElement("option"); option.value = String(robot.id);
    option.textContent = `${robot.nom}${robot.codeSerie ? ` (${robot.codeSerie})` : ""} — ${robot.statutConnexion || "état inconnu"}`;
    select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
}

function refreshMissionRobots() { fillRobotSelect($("#missionRobot")); fillRobotSelect($("#sensorRobot")); }

function refreshReferentials() {
  renderParcels(); renderZones(); refreshMissionParcelOptions(); refreshZoneParcelOptions();
  refreshInterventionZones(); refreshCultureOptions(); updateDashboard();
}

async function reloadReferentials() {
  const [parcels, zones, cultures] = await Promise.all([
    dataGateway.listParcels(), dataGateway.listZones(), dataGateway.listCultures()
  ]);
  state.parcels = parcels; state.zones = zones; state.cultures = cultures;
  refreshReferentials();
}

function actionButton(label, className, handler) {
  const button = document.createElement("button"); button.type = "button"; button.className = className || "table-action";
  button.textContent = label; button.addEventListener("click", handler); return button;
}

function openInformation(title, message) {
  $("#genericModalTitle").textContent = title;
  $("#genericModalText").textContent = message;
  $("#genericModal").showModal();
}

function renderParcels() {
  const body = $("#parcelRows"); if (!body) return; body.replaceChildren();
  if (!state.parcels.length) return emptyRow(body, 6, "Aucune parcelle enregistrée sur le serveur.");
  state.parcels.forEach(parcel => {
    const row = document.createElement("tr");
    const zones = zonesOfParcel(parcel.id);
    const crops = [...new Set(zones.map(z => z.cultureNom).filter(Boolean))].join(", ") || "Aucune zone";
    [parcel.code, parcel.name, parcel.localisation || "—", crops, String(zones.length).padStart(2, "0")].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation("Détail de la parcelle",
      `${parcel.code} · ${parcel.name}\nLocalisation : ${parcel.localisation || "—"}\nCultures : ${crops}\nZones : ${zones.map(z => z.name).join(", ") || "aucune"}`)));
    actions.append(actionButton("Supprimer", "table-action danger-text", async () => {
      const zoneWarning = zones.length
        ? `\n\nLes ${zones.length} zone(s) rattachée(s) (${zones.map(z => z.name).join(", ")}) seront également supprimées.`
        : "";
      const accepted = window.confirm(`Voulez-vous vraiment supprimer la parcelle « ${parcel.name} » (${parcel.code}) ? Cette action est définitive.${zoneWarning}`);
      if (!accepted) return;
      try { await dataGateway.deleteParcel(parcel.id); }
      catch (error) { return notify(`Suppression refusée par le serveur : ${error.message}`); }
      notify(`La parcelle ${parcel.name} a été supprimée.`);
      try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
    }));
    row.append(actions); body.append(row);
  });
}

function renderZones() {
  const body = $("#zoneRows"); if (!body) return; body.replaceChildren();
  if (!state.zones.length) return emptyRow(body, 6, "Aucune zone enregistrée. Utilisez « Ajouter une zone » pour commencer.");
  state.zones.forEach(zone => {
    const row = document.createElement("tr");
    [zone.code, zone.name, zone.parcelleNom || "—", zone.cultureNom || "—", String(zone.ordreParcours ?? "—")].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Zone ${zone.code}`,
      `${zone.name}\nParcelle : ${zone.parcelleNom || "—"}\nCulture : ${zone.cultureNom || "—"}\nOrdre de parcours : ${zone.ordreParcours ?? "—"}\nLocalisation : ${zone.localisation || "—"}`)));
    row.append(actions); body.append(row);
  });
}

function renderSensors() {
  const body = $("#sensorRows"); if (!body) return; body.replaceChildren();
  const connectedCountEl = $("#sensorsConnectedCount");
  const transmissionEl = $("#sensorsTransmission");
  const historyEl = $("#sensorsHistoryNote");
  const connected = state.sensors.filter(s => String(s.status || "").toLocaleLowerCase("fr") === "connecté").length;
  if (connectedCountEl) connectedCountEl.textContent = state.sensors.length ? `${connected} / ${state.sensors.length}` : "—";
  if (transmissionEl) transmissionEl.textContent = connected > 0 ? "Active" : "Aucune";
  if (historyEl) historyEl.textContent = state.sensors.length ? "Disponible (inventaire serveur)" : "Aucun capteur enregistré";

  if (!state.sensors.length) return emptyRow(body, 6, "Aucun capteur dans l’inventaire du serveur.");
  state.sensors.forEach(sensor => {
    const row = document.createElement("tr");
    const robot = robotName(sensor.robotId);
    [sensor.id, sensor.type, robot, sensor.status, sensor.lastSignal || "Non disponible"].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Capteur ${sensor.id}`,
      `Type : ${sensor.type}\nRobot : ${robot}\nÉtat : ${sensor.status}\nDernier signal : ${sensor.lastSignal || "Non disponible"}`)));
    row.append(actions); body.append(row);
  });
}

function renderUsers() {
  const body = $("#usersRows"); if (!body) return; body.replaceChildren();
  if (!state.users.length) return emptyRow(body, 5, "Aucun utilisateur chargé depuis le serveur.");
  state.users.forEach(u => {
    const row = document.createElement("tr");
    const roleLabel = u.role === "administrateur" ? "Administrateur" : u.role === "gestionnaire" ? "Gestionnaire" : u.role;
    [u.identifiantConnexion, u.nom, roleLabel].forEach(val => row.append(cell(val)));
    const statusTd = document.createElement("td"); statusTd.append(statusBadge(u.actif ? "Actif" : "Désactivé")); row.append(statusTd);
    const actions = document.createElement("td");
    const nextActif = !u.actif;
    // Pas de bouton « Désactiver » sur son propre compte (le serveur refuse aussi, 409).
    if (u.actif && u.id === currentUserIdFromToken()) {
      actions.textContent = "Votre compte";
      row.append(actions); body.append(row);
      return;
    }
    actions.append(actionButton(u.actif ? "Désactiver" : "Réactiver", u.actif ? "table-action danger-text" : "table-action", async () => {
      const question = nextActif
        ? `Réactiver le compte « ${u.identifiantConnexion} » ? L'utilisateur pourra de nouveau se connecter.`
        : `Désactiver le compte « ${u.identifiantConnexion} » ? L'utilisateur ne pourra plus se connecter et ses sessions ouvertes seront refusées.`;
      if (!window.confirm(question)) return;
      try { await dataGateway.setUserStatus(u.id, nextActif); }
      catch (error) { return notify(`Action refusée par le serveur : ${error.message}`); }
      notify(`Compte ${u.identifiantConnexion} ${nextActif ? "réactivé" : "désactivé"}.`);
      await reloadUsers();
    }));
    row.append(actions);
    body.append(row);
  });
}

// Demandes de compte (Administrateur) : en attente (Approuver / Rejeter) et historique traité.
function renderAccountRequests() {
  const pendingBody = $("#pendingRequestsRows"); const processedBody = $("#processedRequestsRows");
  const pending = state.accountRequests.filter(d => d.statut === "en_attente");
  const processed = state.accountRequests.filter(d => d.statut !== "en_attente");
  const badge = $("#requestBadge");
  if (badge) {
    badge.textContent = String(pending.length);
    badge.hidden = state.role !== "Administrateur" || pending.length === 0;
  }
  if (pendingBody) {
    pendingBody.replaceChildren();
    if (!pending.length) emptyRow(pendingBody, 5, "Aucune demande de compte en attente.");
    pending.forEach(d => {
      const row = document.createElement("tr");
      [d.nom, d.identifiantConnexion, d.motif || "—", formatDateTime(d.creeLe)].forEach(value => row.append(cell(value)));
      const actions = document.createElement("td");
      actions.append(actionButton("Approuver", "table-action", async () => {
        if (!window.confirm(`Approuver la demande de « ${d.identifiantConnexion} » ? Un compte gestionnaire actif sera créé.`)) return;
        try { await dataGateway.decideAccountRequest(d.id, "approuvee"); }
        catch (error) { return notify(`Approbation refusée par le serveur : ${error.message}`); }
        notify(`Demande approuvée : compte gestionnaire « ${d.identifiantConnexion} » créé.`);
        await Promise.all([reloadAccountRequests(), reloadUsers()]);
      }));
      actions.append(actionButton("Rejeter", "table-action danger-text", async () => {
        const motif = await askText({
          title: "Rejeter la demande de compte",
          message: `Demande de « ${d.identifiantConnexion} » (${d.nom}). Aucun compte ne sera créé.`,
          label: "Motif du rejet (obligatoire)", required: true, confirmLabel: "Rejeter la demande"
        });
        if (motif == null) return;
        try { await dataGateway.decideAccountRequest(d.id, "rejetee", motif); }
        catch (error) { return notify(`Rejet refusé par le serveur : ${error.message}`); }
        notify(`Demande de « ${d.identifiantConnexion} » rejetée.`);
        await reloadAccountRequests();
      }));
      row.append(actions); pendingBody.append(row);
    });
  }
  if (processedBody) {
    processedBody.replaceChildren();
    if (!processed.length) emptyRow(processedBody, 6, "Aucune demande traitée pour le moment.");
    processed.forEach(d => {
      const row = document.createElement("tr");
      [d.nom, d.identifiantConnexion].forEach(value => row.append(cell(value)));
      const decisionTd = document.createElement("td");
      decisionTd.append(statusBadge(d.statut === "approuvee" ? "Approuvée" : "Rejetée")); row.append(decisionTd);
      [d.traitePar || "—", formatDateTime(d.traiteLe), d.motifRejet || "—"].forEach(value => row.append(cell(value)));
      processedBody.append(row);
    });
  }
}

// La valeur de chaque option est l'identifiant numérique réel de la zone.
function refreshInterventionZones() {
  const select = $("#interventionZone"); if (!select) return;
  const previous = select.value; select.replaceChildren();
  state.zones.forEach(zone => {
    const option = document.createElement("option"); option.value = String(zone.id); option.textContent = zoneLabel(zone); select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
}

function refreshMissionZones() {
  const box = $("#missionZones"); if (!box) return; box.replaceChildren();
  const parcelId = Number($("#missionParcel").value);
  if (!parcelId) return;
  zonesOfParcel(parcelId).forEach(zone => {
    const label = document.createElement("label"); label.className = "check-chip";
    const input = document.createElement("input"); input.type = "checkbox"; input.name = "zones"; input.value = String(zone.id);
    label.append(input, document.createTextNode(` ${zone.ordreParcours}. ${zone.name}`)); box.append(label);
  });
}

function refreshZoneParcelOptions() {
  const select = $("#zoneParcelSelect"); if (!select) return;
  const previous = select.value; select.replaceChildren();
  state.parcels.forEach(parcel => {
    const option = document.createElement("option"); option.value = String(parcel.id);
    option.textContent = `${parcel.name} — ${parcel.localisation || "localisation non renseignée"}`; select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
}

function refreshCultureOptions() {
  const select = $("#zoneCultureSelect");
  if (select) {
    const previous = select.value; select.replaceChildren();
    const placeholder = document.createElement("option"); placeholder.value = ""; placeholder.textContent = "Choisir une culture";
    select.append(placeholder);
    state.cultures.forEach(culture => {
      const option = document.createElement("option"); option.value = String(culture.id); option.textContent = culture.name; select.append(option);
    });
    if ([...select.options].some(option => option.value === previous)) select.value = previous;
  }
  const datalist = $("#cultureOptions");
  if (datalist) {
    datalist.replaceChildren();
    state.cultures.forEach(culture => { const option = document.createElement("option"); option.value = culture.name; datalist.append(option); });
  }
}

const ETAPE_STATUT_LABELS = {
  en_attente: "En attente", en_cours: "En cours", validee: "Validée",
  echouee: "Échouée", interrompue: "Interrompue"
};

async function showMissionDetail(mission) {
  try {
    const detail = await dataGateway.getMissionDetail(mission.id);
    const etapesTxt = (detail.etapes || [])
      .map(e => `  ${e.ordre}. ${e.zoneNom} (${e.parcelleNom} · ${e.cultureNom}) — ${ETAPE_STATUT_LABELS[e.statut] || e.statut}`)
      .join("\n") || "  Aucune étape enregistrée.";
    const incidentsTxt = (detail.incidents || []).length
      ? detail.incidents.map(i => `  • ${incidentTypeLabel(i.type_incident)} — ${i.description} (${i.statut === "resolu" ? "résolu" : "ouvert"})`).join("\n")
      : "  Aucun incident signalé.";
    openInformation(
      `Mission ${mission.reference}`,
      `Robot : ${detail.robotNom}\nResponsable : ${detail.utilisateurNom}\nDate : ${mission.date}\nÉtat : ${mission.status}\n\nÉtapes du parcours :\n${etapesTxt}\n\nIncidents :\n${incidentsTxt}`
    );
  } catch (error) {
    openInformation(`Mission ${mission.reference}`, `Impossible de charger le détail de la mission : ${error.message}`);
  }
}

function renderMissions() {
  const body = $("#missionRows"); if (!body) return; body.replaceChildren();
  if (!state.missions.length) emptyRow(body, 6, "Aucune mission enregistrée sur le serveur.");
  state.missions.forEach(mission => {
    const row = document.createElement("tr");
    const parcours = mission.zones.length ? `${mission.parcel} · ${mission.zones.join(" → ")}` : mission.parcel;
    [mission.reference, mission.robot, parcours, mission.date].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(mission.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => showMissionDetail(mission)));
    row.append(actions); body.append(row);
  });
}

function renderInterventions() {
  const body = $("#interventionRows"); if (!body) return; body.replaceChildren();
  if (!state.interventions.length) return emptyRow(body, 7, "Aucune intervention enregistrée sur le serveur.");
  const myId = currentUserIdFromToken();
  state.interventions.forEach(item => {
    const row = document.createElement("tr");
    [item.reference, item.zone, item.operator, item.date, item.duration].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(item.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Intervention ${item.reference}`,
      `Zone : ${item.zone}\nOpérateur : ${item.operator}\nDate : ${item.date}\nDurée : ${item.duration}\nStatut : ${item.status}${item.statut === "annulee" ? `\nMotif d'annulation : ${item.motifAnnulation || "—"}` : ""}`)));
    const canCancel = item.statut === "enregistree" && (state.role === "Administrateur" || (myId != null && item.utilisateurId === myId));
    if (canCancel) actions.append(actionButton("Annuler", "table-action danger-text", async () => {
      const motif = await askText({
        title: `Annuler l'intervention ${item.reference}`,
        message: `${item.zone} · ${item.duration} · ${item.date}. L'intervention restera dans l'historique avec le statut « Annulée ».`,
        label: "Motif d'annulation (obligatoire)", required: true, confirmLabel: "Confirmer l'annulation"
      });
      if (motif === null) return;
      try { await dataGateway.cancelIntervention(item.id, motif); }
      catch (error) { notify(`Annulation refusée : ${error.message}`); return reloadInterventions(); }
      notify(`Intervention ${item.reference} annulée.`);
      await reloadInterventions();
    }));
    row.append(actions); body.append(row);
  });
}

function updateDashboard() {
  const pad = n => String(n).padStart(2, "0");
  $("#parcelCount").textContent = pad(state.parcels.length);
  $("#missionCount").textContent = pad(state.missions.length);
  $("#measurementCount").textContent = pad(state.measurements.length);
  $("#incidentCount").textContent = pad(state.incidents.filter(i => i.statut === "ouvert").length);
  $("#interventionTotal").textContent = String(state.interventions.filter(i => i.statut !== "annulee").length);
  const reportRobots = $("#reportRobotCount"); if (reportRobots) reportRobots.textContent = String(state.robots.length);
}

// Bandeau du tableau de bord : robot réel (connecté en priorité), d'après GET /api/robots.
function renderRobotStrip() {
  const label = $("#dashboardModeLabel");
  if (label) label.textContent = state.role ? "Connecté à l'API Axum" : "Non connecté";
  const robots = state.robots;
  const robot = robots.find(r => r.connecte) || robots.find(r => r.actif) || robots[0];
  const nameEl = $("#robotStripName"); const statusEl = $("#robotStripStatus");
  const activityEl = $("#robotStripActivity"); const countEl = $("#robotStripCount"); const indicator = $("#robotStripIndicator");
  if (nameEl) nameEl.textContent = robot ? robot.nom : "—";
  if (statusEl) {
    statusEl.textContent = robot ? robot.statutConnexion : "Aucun robot";
    statusEl.className = `status ${robot?.connecte ? "status-ok" : robot?.actif ? "status-warn" : "status-neutral"}`;
  }
  if (activityEl) activityEl.textContent = robot ? formatDateTime(robot.derniereActivite) : "—";
  if (countEl) {
    const connectes = robots.filter(r => r.connecte).length;
    countEl.textContent = robots.length ? `${robots.length} robot${robots.length > 1 ? "s" : ""} · ${connectes} connecté${connectes > 1 ? "s" : ""}` : "Aucun robot";
  }
  if (indicator) indicator.classList.toggle("indicator-off", !robot?.connecte);
}

function renderRobotsPage(robots) {
  const list = $("#robotsList");
  const countTag = $("#robotCountTag");
  const settingsStatus = $("#settingsRobotsStatus");
  if (!Array.isArray(robots) || !robots.length) {
    if (countTag) countTag.textContent = "Aucun robot enregistré";
    if (settingsStatus) settingsStatus.textContent = "Aucun robot enregistré";
    if (list) list.replaceChildren();
    return;
  }
  if (countTag) countTag.textContent = `${robots.length} robot${robots.length > 1 ? "s" : ""} enregistré${robots.length > 1 ? "s" : ""}`;
  if (settingsStatus) {
    const connectes = robots.filter(r => r.connecte).length;
    settingsStatus.textContent = `${robots.length} enregistré${robots.length > 1 ? "s" : ""} · ${connectes} connecté${connectes > 1 ? "s" : ""}`;
  }
  if (!list) return;
  list.replaceChildren();

  const statRow = (label, value) => {
    const row = document.createElement("div"); row.className = "summary-stat-row";
    const span = document.createElement("span"); span.textContent = label;
    const strong = document.createElement("strong"); strong.textContent = value;
    row.append(span, strong); return row;
  };
  const specBlock = (label, value) => {
    const div = document.createElement("div");
    const small = document.createElement("small"); small.textContent = label;
    const strong = document.createElement("strong"); strong.textContent = value;
    div.append(small, strong); return div;
  };

  robots.forEach(r => {
    const connexionLabel = r.statutConnexion || (r.connecte ? "Connecté" : "Hors ligne");
    const emblem = (r.nom || "R").replace(/[^A-Za-z0-9]/g, "").slice(0, 2).toUpperCase() || "R";

    const profile = document.createElement("article");
    profile.className = "panel robot-profile";
    const head = document.createElement("div"); head.className = "robot-profile-head";
    const emblemEl = document.createElement("div"); emblemEl.className = "robot-emblem"; emblemEl.textContent = emblem;
    const headInfo = document.createElement("div");
    const kicker = document.createElement("p"); kicker.className = "section-kicker"; kicker.textContent = "IDENTIFICATION";
    const h2 = document.createElement("h2"); h2.textContent = r.nom;
    const desc = document.createElement("p"); desc.className = "panel-description"; desc.textContent = `Code série : ${r.codeSerie}`;
    headInfo.append(kicker, h2, desc);
    const statusBadgeEl = document.createElement("span");
    statusBadgeEl.className = `status ${r.connecte ? "status-ok" : r.actif ? "status-warn" : "status-bad"}`;
    statusBadgeEl.textContent = connexionLabel;
    head.append(emblemEl, headInfo, statusBadgeEl);

    const specs = document.createElement("div"); specs.className = "robot-specs";
    specs.append(
      specBlock("Identifiant", r.nom),
      specBlock("Code série", r.codeSerie),
      specBlock("Contrôleur", "ESP32"),
      specBlock("Connexion actuelle", connexionLabel)
    );
    profile.append(head, specs);

    const info = document.createElement("article");
    info.className = "panel";
    const infoKicker = document.createElement("p"); infoKicker.className = "section-kicker"; infoKicker.textContent = "ÉTAT OPÉRATIONNEL";
    const infoTitle = document.createElement("h2"); infoTitle.textContent = "Informations reçues du robot";
    info.append(
      infoKicker, infoTitle,
      statRow("Connexion", connexionLabel),
      statRow("Batterie", r.niveauBatterie != null ? `${r.niveauBatterie}%` : "—"),
      statRow("Position", r.dernierePosition || "Non renseignée"),
      statRow("Force du signal", r.forceSignal != null ? `${r.forceSignal} dBm` : "—"),
      statRow("Dernière activité", formatDateTime(r.derniereActivite)),
      statRow("Robot actif", r.actif ? "Oui" : "Non")
    );

    const grid = document.createElement("div");
    grid.className = "content-grid";
    grid.append(profile, info);
    list.append(grid);
  });
}

const SVG_NS = "http://www.w3.org/2000/svg";
function svgEl(tag, attrs) {
  const el = document.createElementNS(SVG_NS, tag);
  Object.entries(attrs).forEach(([k, v]) => el.setAttribute(k, v));
  return el;
}

function renderHumidityChart(mesures) {
  const areaFill = $("#humidityAreaFill");
  const areaLine = $("#humidityAreaLine");
  const points = $("#humidityPoints");
  const valueLabels = $("#humidityValueLabels");
  const xLabels = $("#humidityXLabels");
  const emptyLabel = $("#humidityEmptyLabel");
  const subtitle = $("#humidityChartSubtitle");
  const footnote = $("#humidityChartFootnote");
  if (!areaFill || !areaLine || !points || !valueLabels || !xLabels) return;

  points.replaceChildren();
  valueLabels.replaceChildren();
  xLabels.replaceChildren();

  const valid = (Array.isArray(mesures) ? mesures : []).filter(m => m.indiceRelatif != null);

  if (!valid.length) {
    areaFill.setAttribute("d", "");
    areaLine.setAttribute("d", "");
    if (emptyLabel) emptyLabel.style.display = "";
    if (subtitle) subtitle.textContent = "Aucune mesure reçue pour le moment";
    if (footnote) footnote.textContent = "Le graphique s'affichera dès la réception des premières mesures du robot.";
    return;
  }
  if (emptyLabel) emptyLabel.style.display = "none";
  if (subtitle) subtitle.textContent = `${valid.length} dernière${valid.length > 1 ? "s" : ""} mesure${valid.length > 1 ? "s" : ""} reçue${valid.length > 1 ? "s" : ""}`;
  if (footnote) footnote.textContent = "L'indice de 0 à 100 est une échelle de décision, calculée à partir des mesures réelles. Il ne représente pas un pourcentage réel d'humidité.";

  const left = 72, right = 712, top = 48, bottom = 252;
  const xFor = i => valid.length === 1 ? (left + right) / 2 : left + (i * (right - left)) / (valid.length - 1);
  const yFor = v => bottom - (Math.min(100, Math.max(0, v)) / 100) * (bottom - top);

  const coords = valid.map((m, i) => [xFor(i), yFor(m.indiceRelatif)]);
  const linePath = coords.map(([x, y], i) => `${i === 0 ? "M" : "L"}${x} ${y}`).join(" ");
  const fillPath = `${linePath} L${coords[coords.length - 1][0]} ${bottom} L${coords[0][0]} ${bottom} Z`;
  areaLine.setAttribute("d", linePath);
  areaFill.setAttribute("d", fillPath);

  valid.forEach((m, i) => {
    const [x, y] = coords[i];
    points.append(svgEl("circle", { cx: x, cy: y, r: 5 }));
    const label = svgEl("text", { x, y: Math.max(top + 14, y - 15) });
    label.textContent = Math.round(m.indiceRelatif);
    valueLabels.append(label);
    const xLabel = svgEl("text", { x, y: 280 });
    const date = parseServerDate(m.dateHeure);
    xLabel.textContent = date ? date.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" }) : "—";
    xLabels.append(xLabel);
  });
}

function renderActivityFeed(activites) {
  const list = $("#activityList"); if (!list) return;
  list.replaceChildren();
  if (!Array.isArray(activites) || !activites.length) {
    const li = document.createElement("li");
    const time = document.createElement("span"); time.className = "activity-time"; time.textContent = "—";
    const content = document.createElement("div");
    const title = document.createElement("strong"); title.textContent = "Aucune activité enregistrée";
    content.append(title); li.append(time, content); list.append(li);
    return;
  }
  const icons = { mesure: "Mesure reçue", mission: "Mission", arrosage: "Intervention enregistrée", incident: "Incident signalé" };
  activites.slice(0, 8).forEach(a => {
    const li = document.createElement("li");
    const time = document.createElement("span"); time.className = "activity-time";
    time.textContent = /^\d{4}-\d{2}-\d{2}/.test(a.horodatage || "") ? formatDateTime(a.horodatage) : (a.horodatage || "—");
    const content = document.createElement("div");
    const title = document.createElement("strong"); title.textContent = a.titre || icons[a.type] || "Activité";
    const detail = document.createElement("small"); detail.textContent = a.detail || "";
    content.append(title, detail);
    li.append(time, content);
    list.append(li);
  });
}

function renderMonthlyChart(mois) {
  const area = $("#monthlyBarArea"); const axis = $("#monthlyBarAxis"); const footnote = $("#monthlyChartFootnote");
  if (!area) return;
  if (!Array.isArray(mois) || !mois.length) {
    area.replaceChildren();
    if (footnote) footnote.textContent = "Aucune mission enregistrée pour le moment.";
    return;
  }
  // Barres = missions terminées du mois (`terminees`) ; `total` (missions enregistrées) en information secondaire.
  const terminees = m => Number(m.terminees) || 0;
  const maxTotal = Math.max(1, ...mois.map(terminees));
  const axisTop = Math.max(5, Math.ceil(maxTotal / 5) * 5);
  if (axis) {
    axis.replaceChildren();
    for (let v = axisTop; v >= 0; v -= axisTop / 4) {
      const span = document.createElement("span"); span.textContent = String(Math.round(v)); axis.append(span);
    }
  }
  area.replaceChildren();
  const grid = document.createElement("div"); grid.className = "bar-grid";
  for (let i = 0; i < 5; i++) grid.append(document.createElement("i"));
  area.append(grid);
  mois.forEach(m => {
    const column = document.createElement("div"); column.className = "bar-column";
    const bar = document.createElement("b");
    const hauteur = Math.min(100, Math.round(terminees(m) / axisTop * 100));
    bar.style.height = `${hauteur}%`;
    column.title = `${terminees(m)} mission(s) terminée(s) sur ${Number(m.total) || 0} enregistrée(s)`;
    const done = document.createElement("strong"); done.textContent = String(terminees(m));
    const total = document.createElement("small"); total.textContent = `sur ${Number(m.total) || 0}`;
    const label = document.createElement("span"); label.textContent = m.moisLabel || m.mois_label || m.mois;
    column.append(bar, done, total, label);
    area.append(column);
  });
  if (footnote) footnote.textContent = "Missions à l'état « terminée » par mois (« sur N » : toutes les missions enregistrées du mois), calculées côté serveur.";
}

async function renderSeuilsTable() {
  const body = $("#seuilsRows"); const note = $("#seuilsNote");
  if (!body) return;
  const isAdmin = state.role === "Administrateur";
  if (note) note.textContent = isAdmin
    ? "Chaque modification est historisée dans le journal des seuils (audit). Une zone sans seuil personnalisé utilise le seuil par défaut du serveur (30 / 70)."
    : "Connectez-vous en tant qu'Administrateur pour modifier les seuils par zone.";
  body.replaceChildren();
  if (!state.zones.length) return emptyRow(body, 4, "Aucune zone enregistrée.");
  state.zones.forEach(zone => {
    const seuil = state.seuils[zone.id];
    const row = document.createElement("tr");
    row.append(cell(`${zoneLabel(zone)}${seuil?.defaut ? " (seuil par défaut)" : ""}`));
    if (!seuil) {
      const td = cell("Seuil indisponible"); td.colSpan = 3; row.append(td); body.append(row); return;
    }
    const makeInput = value => {
      const input = document.createElement("input");
      input.type = "number"; input.min = "0"; input.max = "100"; input.step = "0.1";
      input.value = value; input.disabled = !isAdmin; input.className = "seuil-input";
      return input;
    };
    const basseInput = makeInput(seuil.basse); const hauteInput = makeInput(seuil.haute);
    const basseTd = document.createElement("td"); basseTd.append(basseInput); row.append(basseTd);
    const hauteTd = document.createElement("td"); hauteTd.append(hauteInput); row.append(hauteTd);

    const actionTd = document.createElement("td");
    if (isAdmin) {
      actionTd.append(actionButton("Enregistrer", "table-action", async () => {
        const basse = parseFloat(basseInput.value); const haute = parseFloat(hauteInput.value);
        if (Number.isNaN(basse) || Number.isNaN(haute) || basse >= haute) {
          return notify("Le seuil bas doit être strictement inférieur au seuil haut.");
        }
        try {
          await dataGateway.setSeuil(zone.id, basse, haute);
        } catch (err) {
          return notify(`Échec de mise à jour des seuils : ${err.message}`);
        }
        notify(`Seuils de ${zone.name} mis à jour et historisés.`);
        await loadSeuils();
        renderSeuilsTable(); renderMeasurements(); renderGauge();
        renderSeuilsHistory().catch(e => console.warn("Erreur rafraîchissement historique des seuils:", e));
      }));
    } else {
      actionTd.textContent = "—";
    }
    row.append(actionTd);
    body.append(row);
  });
}

async function renderSeuilsHistory() {
  const body = $("#seuilsHistoryRows"); if (!body) return;
  let history;
  try {
    history = await dataGateway.getSeuilHistory();
  } catch (error) {
    body.replaceChildren();
    const row = document.createElement("tr");
    const msg = cell(`Historique indisponible : ${error.message}`);
    msg.colSpan = 5; msg.className = "empty-row";
    row.append(msg); body.append(row);
    return;
  }
  body.replaceChildren();
  if (!Array.isArray(history) || !history.length) {
    const row = document.createElement("tr");
    const msg = cell("Aucune modification de seuil enregistrée pour le moment.");
    msg.colSpan = 5; msg.className = "empty-row";
    row.append(msg); body.append(row);
    return;
  }
  history.forEach(entry => {
    const zone = findZoneById(entry.zoneId);
    const label = entry.zoneNom ? `${entry.zoneNom}${entry.parcelleNom ? ` · ${entry.parcelleNom}` : ""}` : (zone ? zoneLabel(zone) : `Zone #${entry.zoneId}`);
    const ancien = `${formatIndex(entry.ancienneValeurBasse)} – ${formatIndex(entry.ancienneValeurHaute)}`;
    const nouveau = `${formatIndex(entry.nouvelleValeurBasse)} – ${formatIndex(entry.nouvelleValeurHaute)}`;
    const date = formatDateTime(entry.dateModification);
    const row = document.createElement("tr");
    [label, entry.utilisateurNom, ancien, nouveau, date].forEach(v => row.append(cell(v)));
    body.append(row);
  });
}

function measurementDecisionText(measure, recommendation) {
  const decision = decisionFor(measure);
  if (decision === "invalid") return "Mesure invalide — aucune recommandation";
  if (decision === "unknown") return "Seuil de la zone indisponible";
  const seuil = state.seuils[measure.zoneId];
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

function renderMeasurements() {
  const body = $("#measurementRows"); if (!body) return; body.replaceChildren();
  const recoByMesure = new Map(state.recommendations.map(r => [r.mesureId, r]));
  if (!state.measurements.length) emptyRow(body, 6, "Aucune mesure reçue du serveur.");
  state.measurements.forEach(m => {
    const row = document.createElement("tr");
    [m.reference, m.zone, m.date, m.valid ? formatIndex(m.index) : "—"].forEach(v => row.append(cell(v)));
    const validity = document.createElement("td"); validity.append(statusBadge(m.valid ? "Valide" : "Invalide")); row.append(validity);
    row.append(cell(measurementDecisionText(m, recoByMesure.get(m.id))));
    body.append(row);
  });
  // Donut : seules les mesures valides dont la zone a un seuil connu sont comptées.
  const counts = { low: 0, mid: 0, high: 0 };
  state.measurements.forEach(m => { const d = decisionFor(m); if (d in counts) counts[d]++; });
  const total = counts.low + counts.mid + counts.high;
  $("#decLow").textContent = counts.low; $("#decMid").textContent = counts.mid; $("#decHigh").textContent = counts.high;
  $("#donutTotal").textContent = total;
  const a = total ? counts.high / total * 100 : 0, b = total ? a + counts.mid / total * 100 : 0;
  $("#decisionDonut").style.background = total ? `conic-gradient(#39734b 0 ${a}%, #3287b5 ${a}% ${b}%, #91a9bb ${b}% 100%)` : "#25434a";
  renderGauge();
}

function renderRecommendations() {
  const pendingBody = $("#pendingRecoRows"); const decidedBody = $("#decidedRecoRows");
  if (!pendingBody || !decidedBody) return;
  pendingBody.replaceChildren(); decidedBody.replaceChildren();
  const reference = r => `REC-${String(r.id).padStart(3, "0")}`;
  const zoneText = r => `${r.zoneNom || `Zone #${r.zoneId}`} · ${r.parcelleNom || "Parcelle inconnue"}`;
  const pending = state.recommendations.filter(r => r.decision === "en_attente");
  const decided = state.recommendations.filter(r => r.decision !== "en_attente")
    .sort((x, y) => (parseServerDate(y.decideLe)?.getTime() || 0) - (parseServerDate(x.decideLe)?.getTime() || 0));
  if (!pending.length) emptyRow(pendingBody, 5, "Aucune recommandation en attente de décision.");
  pending.forEach(r => {
    const row = document.createElement("tr");
    [reference(r), zoneText(r), `MES-${String(r.mesureId).padStart(3, "0")} · indice ${formatIndex(r.indiceRelatif)} (seuil bas ${formatIndex(r.seuilBas)})`, formatDateTime(r.dateHeure)].forEach(v => row.append(cell(v)));
    const actions = document.createElement("td");
    const decide = decision => async () => {
      const validate = decision === "validee";
      const commentaire = await askText({
        title: `${validate ? "Valider" : "Rejeter"} la recommandation ${reference(r)}`,
        message: `${zoneText(r)} · indice ${formatIndex(r.indiceRelatif)} (seuil bas ${formatIndex(r.seuilBas)}).${validate ? "\nValider ne déclenche aucun arrosage ; l'intervention réelle s'enregistre dans Irrigation et interventions." : ""}`,
        label: "Commentaire (facultatif)", required: false,
        confirmLabel: validate ? "Confirmer la validation" : "Confirmer le rejet"
      });
      if (commentaire === null) return;
      try { await dataGateway.decideRecommendation(r.id, decision, commentaire); }
      catch (error) { notify(`Décision refusée : ${error.message}`); return reloadRecommendations(); }
      notify(`Recommandation ${reference(r)} ${validate ? "validée" : "rejetée"}. Aucun arrosage n'a été déclenché.`);
      await reloadRecommendations();
    };
    actions.append(actionButton("Valider", "table-action", decide("validee")), actionButton("Rejeter", "table-action danger-text", decide("rejetee")));
    row.append(actions); pendingBody.append(row);
  });
  if (!decided.length) emptyRow(decidedBody, 6, "Aucune décision enregistrée pour le moment.");
  decided.forEach(r => {
    const row = document.createElement("tr");
    [reference(r), zoneText(r)].forEach(v => row.append(cell(v)));
    const decisionTd = document.createElement("td"); decisionTd.append(statusBadge(DECISION_LABELS[r.decision] || r.decision)); row.append(decisionTd);
    [r.decidePar || "—", formatDateTime(r.decideLe), r.commentaire || "—"].forEach(v => row.append(cell(v)));
    decidedBody.append(row);
  });
}

function refreshGaugeZones() {
  const select = $("#gaugeZone"); if (!select) return;
  const previous = select.value; select.replaceChildren();
  state.zones.forEach(zone => {
    const option = document.createElement("option"); option.value = String(zone.id); option.textContent = zoneLabel(zone); select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
  else {
    const withMeasures = state.zones.find(zone => state.measurements.some(m => m.zoneId === zone.id && m.valid));
    if (withMeasures) select.value = String(withMeasures.id);
  }
}

// Jauge d'étalonnage : bandes et graduations issues des seuils de la zone choisie,
// repères = dernières mesures valides de cette zone.
function renderGauge() {
  const select = $("#gaugeZone"); const scale = $("#measurementScale"); const markers = $("#measurementMarkers");
  const footnote = $("#gaugeFootnote");
  if (!select || !scale || !markers) return;
  const zone = findZoneById(select.value);
  const seuil = zone ? state.seuils[zone.id] : null;
  const bands = { high: $(".band-high"), middle: $(".band-middle"), low: $(".band-low") };
  scale.replaceChildren(); markers.replaceChildren();
  const setBand = (el, top, height) => { if (el) { el.style.top = `${top}%`; el.style.height = `${height}%`; el.style.bottom = "auto"; el.hidden = !seuil; } };
  if (!zone || !seuil) {
    Object.values(bands).forEach(el => { if (el) el.hidden = true; });
    ["legendLowRange", "legendMidRange", "legendHighRange"].forEach(id => { $(`#${id}`).textContent = "—"; });
    if (footnote) footnote.textContent = zone ? "Seuil de la zone indisponible : aucune lecture possible." : "Aucune zone enregistrée.";
    return;
  }
  const basse = Math.min(100, Math.max(0, seuil.basse)); const haute = Math.min(100, Math.max(0, seuil.haute));
  setBand(bands.high, 0, 100 - haute);
  setBand(bands.middle, 100 - haute, haute - basse);
  setBand(bands.low, 100 - basse, basse);
  [100, haute, basse, 0].forEach(value => {
    const span = document.createElement("span"); span.textContent = formatIndex(value); span.style.top = `${100 - value}%`; scale.append(span);
  });
  $("#legendLowRange").textContent = `0 à ${formatIndex(basse)}`;
  $("#legendMidRange").textContent = `${formatIndex(basse)} à ${formatIndex(haute)}`;
  $("#legendHighRange").textContent = `${formatIndex(haute)} à 100`;
  const recent = state.measurements
    .filter(m => m.zoneId === zone.id && m.valid && m.index != null)
    .sort((x, y) => y.timestamp - x.timestamp)
    .slice(0, 5)
    .reverse();
  recent.forEach((m, i) => {
    const dot = document.createElement("span"); dot.className = "measurement-marker";
    dot.title = `${m.reference} · indice ${formatIndex(m.index)} · ${m.date}`;
    dot.style.top = `${100 - Math.min(100, Math.max(0, m.index))}%`;
    dot.style.left = `${recent.length === 1 ? 50 : 15 + i * (70 / (recent.length - 1))}%`;
    markers.append(dot);
  });
  if (footnote) {
    footnote.textContent = `${zoneLabel(zone)} : seuil bas ${formatIndex(seuil.basse)}, seuil haut ${formatIndex(seuil.haute)}${seuil.defaut ? " (seuils par défaut, aucun seuil personnalisé)" : ""}. `
      + (recent.length ? `${recent.length} dernière${recent.length > 1 ? "s" : ""} mesure${recent.length > 1 ? "s" : ""} valide${recent.length > 1 ? "s" : ""} affichée${recent.length > 1 ? "s" : ""}, de la plus ancienne à la plus récente.` : "Aucune mesure valide pour cette zone.");
  }
}

function renderIncidents() {
  const body = $("#incidentRows"); if (!body) return; body.replaceChildren();
  if (!state.incidents.length) return emptyRow(body, 6, "Aucun incident enregistré sur le serveur.");
  state.incidents.forEach(inc => {
    const row = document.createElement("tr");
    [inc.reference, inc.robot, inc.type, inc.date].forEach(v => row.append(cell(v)));
    const status = document.createElement("td"); status.append(statusBadge(inc.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Examiner", "table-action", () => openInformation(`Incident ${inc.reference}`,
      `Robot : ${inc.robot}\nMission : ${inc.missionId != null ? `MIS-${String(inc.missionId).padStart(3, "0")}` : "—"}\nType : ${inc.type}\nDate : ${inc.date}\nÉtat : ${inc.status}\n\n${inc.details}`
      + (inc.statut === "resolu" ? `\n\nRésolution (${formatDateTime(inc.resoluLe)}) : ${inc.resolution || "—"}` : ""))));
    if (inc.statut === "ouvert") actions.append(actionButton("Marquer résolu", "table-action", async () => {
      const resolution = await askText({
        title: `Résoudre l'incident ${inc.reference}`,
        message: `${inc.type} · ${inc.robot} · ${inc.date}. Le redémarrage du robot reste une action distincte.`,
        label: "Texte de résolution (obligatoire)", required: true, confirmLabel: "Confirmer la résolution"
      });
      if (resolution === null) return;
      try { await dataGateway.resolveIncident(inc.id, resolution); }
      catch (error) { notify(`Résolution refusée : ${error.message}`); return reloadIncidents(); }
      notify(`Incident ${inc.reference} marqué comme résolu.`);
      await reloadIncidents();
    }));
    row.append(actions); body.append(row);
  });
}

function applyBranding() {
  try {
    const prefs = JSON.parse(localStorage.getItem(settingsKey) || "{}");
    if (prefs.appName) { $$(".app-name, .login-brand strong").forEach(el => { el.textContent = prefs.appName; }); document.title = `${prefs.appName} | UCC`; }
    if (prefs.institution) $$(".institution-name, .login-brand small").forEach(el => { el.textContent = prefs.institution; });
  } catch { /* valeurs par défaut */ }
}

function refreshMissionParcelOptions() {
  const select = $("#missionParcel"); if (!select) return;
  const current = select.value; select.replaceChildren();
  state.parcels.filter(parcel => zonesOfParcel(parcel.id).length >= 3).forEach(parcel => {
    const option = document.createElement("option"); option.value = String(parcel.id);
    option.textContent = `${parcel.name} — ${zonesOfParcel(parcel.id).length} zones`; select.append(option);
  });
  if ([...select.options].some(option => option.value === current)) select.value = current;
  refreshMissionZones();
}

function applySearch(input) {
  const table = document.getElementById(input.dataset.search); if (!table) return;
  const query = input.value.trim().toLocaleLowerCase("fr");
  $$('tbody tr', table).forEach(row => { row.hidden = !row.textContent.toLocaleLowerCase("fr").includes(query); });
}

function exportTable(tableSelector, filename) {
  const table = $(tableSelector); if (!table) return;
  const skip = $$('th', table).map((th, i) => /^actions?$/i.test(th.textContent.trim()) ? i : -1).filter(i => i >= 0);
  const rows = $$('tr', table).map(row => $$('th,td', row).filter((_, i) => !skip.includes(i)).map(item => `"${item.textContent.replaceAll('"', '""')}"`).join(";"));
  const blob = new Blob(["\uFEFF" + rows.join("\r\n")], { type: "text/csv;charset=utf-8;" });
  const url = URL.createObjectURL(blob); const link = document.createElement("a");
  link.href = url; link.download = filename; document.body.append(link); link.click(); link.remove(); URL.revokeObjectURL(url);
}

async function loadApiData() {
  if (!DATA_CONFIG.API_BASE_URL) return notify("Mode API : renseignez l'adresse du serveur dans script.js.");
  if (!getAuthToken()) return;
  const safe = (promise, label) => promise.catch(e => {
    // 401 : la session expirée est déjà signalée à l'utilisateur, inutile de répéter l'avertissement.
    if (e.status !== 401) console.warn(`Erreur chargement ${label}:`, e);
    return null;
  });
  const [
    parcels, zones, cultures, interventions, missions, measurements, incidents, synthese,
    monthlyMissions, recentActivities, sensors, robots, humidityHistory, recommendations
  ] = await Promise.all([
    safe(dataGateway.listParcels(), "parcelles"),
    safe(dataGateway.listZones(), "zones"),
    safe(dataGateway.listCultures(), "cultures"),
    safe(dataGateway.listInterventions(), "interventions"),
    safe(dataGateway.listMissions(), "missions"),
    safe(dataGateway.listMeasurements(), "mesures"),
    safe(dataGateway.listIncidents(), "incidents"),
    safe(dataGateway.getDashboard(), "synthèse"),
    safe(dataGateway.getMonthlyMissions(), "missions mensuelles"),
    safe(dataGateway.getRecentActivities(), "activités récentes"),
    safe(dataGateway.listSensors(), "capteurs"),
    safe(dataGateway.listRobots(), "robots"),
    safe(dataGateway.getHumidityHistory(7), "historique d'humidité"),
    safe(dataGateway.listRecommendations(), "recommandations")
  ]);
  // Session expirée pendant le chargement : l'état a été purgé, rien à afficher.
  if (!getAuthToken()) return;

  if (Array.isArray(parcels)) state.parcels = parcels;
  if (Array.isArray(zones)) state.zones = zones;
  if (Array.isArray(cultures)) state.cultures = cultures;
  if (Array.isArray(interventions)) state.interventions = interventions;
  if (Array.isArray(missions)) state.missions = missions;
  if (Array.isArray(measurements)) state.measurements = measurements;
  if (Array.isArray(incidents)) state.incidents = incidents;
  if (Array.isArray(robots)) state.robots = robots;
  if (Array.isArray(sensors)) state.sensors = sensors;
  if (Array.isArray(recommendations)) state.recommendations = recommendations;
  await loadSeuils();
  if (!getAuthToken()) return;

  if (state.role === "Administrateur") await Promise.all([reloadUsers(), reloadAccountRequests()]);

  renderParcels();
  renderZones();
  renderMissions();
  renderInterventions();
  renderIncidents();
  renderSensors();
  refreshMissionParcelOptions();
  refreshZoneParcelOptions();
  refreshInterventionZones();
  refreshCultureOptions();
  refreshMissionRobots();
  refreshGaugeZones();
  renderMeasurements();
  renderRecommendations();
  renderRobotStrip();
  renderRobotsPage(state.robots);
  renderMonthlyChart(monthlyMissions);
  renderActivityFeed(recentActivities);
  renderHumidityChart(humidityHistory);
  renderSeuilsTable().catch(e => console.warn("Erreur affichage des seuils par zone:", e));
  renderSeuilsHistory().catch(e => console.warn("Erreur chargement historique des seuils:", e));
  updateDashboard();

  if (synthese) {
    const pad = n => String(n).padStart(2, "0");
    if (synthese.totalParcelles != null) $("#parcelCount").textContent = pad(synthese.totalParcelles);
    if (synthese.totalMissions != null) $("#missionCount").textContent = pad(synthese.totalMissions);
    if (synthese.totalMesures != null) $("#measurementCount").textContent = pad(synthese.totalMesures);
    if (synthese.incidentsOuverts != null) $("#incidentCount").textContent = pad(synthese.incidentsOuverts);
    if (synthese.totalArrosagesManuels != null) $("#interventionTotal").textContent = String(synthese.totalArrosagesManuels);
  }
  notify("Données synchronisées avec le serveur Axum.");
}

// Navigation et recherche
$("#navigation").addEventListener("click", event => { const button = event.target.closest("[data-page]"); if (button) showPage(button.dataset.page); });
$$('[data-go]').forEach(button => button.addEventListener("click", () => showPage(button.dataset.go)));
$$('[data-search]').forEach(input => input.addEventListener("input", () => applySearch(input)));
$("#menuToggle").addEventListener("click", () => $("#sidebar").classList.toggle("open"));

// Annulation sécurisée des boîtes de dialogue
[
  ["#parcelModal", "#parcelForm", "la création de la parcelle", "#addParcelBtn"],
  ["#missionModal", "#missionForm", "la planification de la mission", "#planMissionBtn"],
  ["#interventionModal", "#interventionForm", "l'enregistrement de l'intervention", "#addInterventionBtn"],
  ["#zoneModal", "#zoneForm", "l'ajout de la zone", "#addZoneBtn"],
  ["#sensorModal", "#sensorForm", "l'enregistrement du capteur", "#addSensorBtn"],
  ["#userModal", "#userForm", "l'ajout de l'utilisateur", "#addUserBtn"]
].forEach(([dialogSelector, formSelector, operation, openerSelector]) => {
  const dialog = $(dialogSelector);
  const form = $(formSelector);
  if (!dialog || !form) return;
  const readForm = () => [...form.elements]
    .filter(el => el.name && !el.disabled)
    .map(el => [el.name, el.type === "checkbox" ? el.checked : el.value]);
  const captureBaseline = () => { form.dataset.openingValues = JSON.stringify(readForm()); };
  const cancelSafely = event => {
    if (event) event.preventDefault();
    const openingValues = form.dataset.openingValues || JSON.stringify(readForm());
    const changed = JSON.stringify(readForm()) !== openingValues;
    if (changed && !window.confirm(`Voulez-vous vraiment annuler ${operation} ? Les informations saisies seront perdues.`)) return;
    form.reset();
    dialog.close();
    const opener = $(openerSelector);
    if (opener && !opener.hidden) opener.focus();
  };
  dialog.addEventListener("click", event => {
    if (event.target === dialog) cancelSafely(event);
    else if (event.target.closest("[data-modal-cancel]")) cancelSafely(event);
  });
  dialog.addEventListener("cancel", cancelSafely);
  dialog.addEventListener("close", () => { form.dataset.openingValues = ""; });
  dialog.dataset.captureBaseline = "true";
  dialog._captureOpeningValues = captureBaseline;
});

// Parcelles
$("#addParcelBtn").addEventListener("click", () => {
  const form = $("#parcelForm"); form.reset();
  $("#parcelModal")._captureOpeningValues();
  $("#parcelModal").showModal();
});
$("#parcelForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("parcels")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form);
  const parcel = {
    name: String(data.get("name")).trim(),
    localisation: String(data.get("localisation")).trim(),
    crop: String(data.get("crop")).trim(),
    zones: Number(data.get("zones"))
  };
  if (!parcel.name || !parcel.localisation || !parcel.crop || !Number.isInteger(parcel.zones) || parcel.zones < 1 || parcel.zones > 99) {
    return notify("Vérifiez le nom, la localisation, la culture et le nombre de zones.");
  }
  let result;
  try { result = await dataGateway.createParcel(parcel); }
  catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
  form.reset(); $("#parcelModal").close();
  if (result.failures.length) {
    openInformation("Parcelle créée partiellement", `La parcelle ${result.parcelle.nom} a été créée, mais certaines zones ont été refusées par le serveur :\n${result.failures.join("\n")}`);
  } else {
    notify(`Parcelle ${result.parcelle.nom} et ses ${parcel.zones} zone(s) créées sur le serveur.`);
  }
  try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
});

$("#missionParcel").addEventListener("change", refreshMissionZones);
$("#gaugeZone").addEventListener("change", renderGauge);

// Missions : Planification connectée à Axum (SQ05)
$("#planMissionBtn").addEventListener("click", () => {
  refreshMissionParcelOptions(); refreshMissionRobots();
  if (!$("#missionParcel").options.length) return notify("Aucune parcelle ne possède au moins trois zones pour une mission.");
  if (!$("#missionRobot").options.length) return notify("Aucun robot enregistré sur le serveur : impossible de planifier une mission.");
  const form = $("#missionForm");
  form.reset();
  refreshMissionZones();
  $("#missionModal")._captureOpeningValues();
  $("#missionModal").showModal();
});
$("#missionForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("missions")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form);
  const parcel = state.parcels.find(item => item.id === Number(data.get("parcel")));
  const robot = state.robots.find(item => item.id === Number(data.get("robot")));
  if (!parcel) return notify("Parcelle introuvable : choisissez une parcelle enregistrée.");
  if (!robot) return notify("Robot introuvable : choisissez un robot enregistré.");
  const zoneIds = data.getAll("zones").map(Number);
  const zones = zoneIds.map(findZoneById);
  if (zones.some(zone => !zone || zone.parcelId !== parcel.id)) return notify("Une zone cochée n'est pas reconnue pour cette parcelle : action refusée.");
  if (zones.length < 3) return notify("Une mission doit contenir au moins trois zones (SQ05).");
  // Ordre de parcours réel des zones dans la parcelle.
  zones.sort((a, b) => (a.ordreParcours || 0) - (b.ordreParcours || 0));
  try {
    await dataGateway.createMission({ robotId: robot.id, zoneIds: zones.map(zone => zone.id) });
  } catch (error) {
    return notify(`Planification impossible : ${error.message}`);
  }
  notify(`Mission planifiée sur le serveur pour ${robot.nom}.`);
  form.reset(); $("#missionModal").close();
  await reloadMissions();
});

// Interventions : Enregistrement connecté à POST /api/arrosages-manuels (SQ13)
$("#addInterventionBtn").addEventListener("click", () => {
  if (!canAccess("interventions")) return notify("Votre compte ne peut pas enregistrer d'intervention.");
  refreshInterventionZones();
  if (!$("#interventionZone").options.length) return notify("Aucune zone active disponible.");
  const form = $("#interventionForm"); form.reset();
  $("#interventionModal")._captureOpeningValues();
  $("#interventionModal").showModal();
});
$("#interventionForm").addEventListener("submit", async event => {
  event.preventDefault();
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form);
  const zone = findZoneById(data.get("zone"));
  if (!zone) return notify("Zone introuvable : rechargez la page et choisissez une zone enregistrée sur le serveur.");
  const durationMinutes = Number(data.get("duration"));
  if (!Number.isInteger(durationMinutes) || durationMinutes <= 0) return notify("La durée doit être un nombre entier de minutes strictement positif.");
  try {
    await dataGateway.createIntervention({ zoneId: zone.id, durationMinutes });
  } catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
  notify(`Intervention enregistrée sur le serveur pour ${zoneLabel(zone)}.`);
  form.reset(); $("#interventionModal").close();
  await reloadInterventions();
});

// Zones agricoles : Création connectée à POST /api/zones (SQ06)
$("#addZoneBtn").addEventListener("click", () => {
  refreshZoneParcelOptions(); refreshCultureOptions();
  if (!$("#zoneParcelSelect").options.length) return notify("Ajoutez d'abord une parcelle.");
  if ($("#zoneCultureSelect").options.length <= 1) return notify("Aucune culture enregistrée : créez une parcelle avec sa culture d'abord.");
  const form = $("#zoneForm"); form.reset(); refreshZoneParcelOptions(); refreshCultureOptions();
  $("#zoneModal")._captureOpeningValues(); $("#zoneModal").showModal();
});
$("#zoneForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("zones")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form);
  const parcel = state.parcels.find(item => item.id === Number(data.get("parcelId")));
  const culture = state.cultures.find(item => item.id === Number(data.get("cultureId")));
  const name = String(data.get("name")).trim();
  const localisation = String(data.get("localisation") || "").trim();
  if (!parcel) return notify("Parcelle introuvable : choisissez une parcelle enregistrée.");
  if (!culture) return notify("Choisissez explicitement la culture de la zone.");
  if (!name) return notify("Indiquez le nom de la zone.");
  if (zonesOfParcel(parcel.id).some(zone => zone.name.toLocaleLowerCase("fr") === name.toLocaleLowerCase("fr"))) return notify("Cette zone existe déjà dans cette parcelle.");
  try {
    await dataGateway.createZone({ parcelId: parcel.id, name, cultureId: culture.id, localisation });
  } catch (error) { return notify(`Création impossible : ${error.message}`); }
  notify(`Zone ${name} (${culture.name}) créée dans ${parcel.name}.`);
  form.reset(); $("#zoneModal").close();
  try { await reloadReferentials(); } catch (error) { notify(`Rechargement impossible : ${error.message}`); }
});

// Capteurs : inventaire
$("#addSensorBtn").addEventListener("click", () => {
  refreshMissionRobots();
  if (!$("#sensorRobot").options.length) return notify("Aucun robot enregistré sur le serveur : impossible d'associer un capteur.");
  const form = $("#sensorForm"); form.reset(); $("#sensorModal")._captureOpeningValues(); $("#sensorModal").showModal();
});
$("#sensorForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("sensors")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form); const id = String(data.get("hardwareId")).trim().toUpperCase();
  if (state.sensors.some(sensor => sensor.id.toUpperCase() === id)) return notify("Cet identifiant de capteur existe déjà.");
  const type = String(data.get("type"));
  const robot = state.robots.find(item => item.id === Number(data.get("robotId")));
  if (!robot) return notify("Robot introuvable : choisissez un robot enregistré.");
  try {
    await dataGateway.createSensor({ id, type, robotId: robot.id });
  } catch (err) {
    return notify(`Enregistrement du capteur refusé : ${err.message}`);
  }
  notify(`Capteur ${id} enregistré sur le serveur pour ${robot.nom}.`);
  form.reset(); $("#sensorModal").close();
  await reloadSensors();
});

// Gestion des Utilisateurs (Administrateur)
$("#addUserBtn")?.addEventListener("click", () => {
  const form = $("#userForm");
  if (form && $("#userModal")) {
    form.reset();
    $("#userModal")._captureOpeningValues();
    $("#userModal").showModal();
  } else {
    openInformation("Gestion des utilisateurs", "La gestion des comptes s'effectue via le service d'authentification du backend Axum.");
  }
});

$("#userForm")?.addEventListener("submit", async event => {
  event.preventDefault();
  const form = event.currentTarget;
  if (!form.reportValidity()) return;
  const data = new FormData(form);
  const newUser = {
    nom: String(data.get("name")).trim(),
    identifiantConnexion: String(data.get("login")).trim(),
    motDePasse: String(data.get("password")),
    role: String(data.get("role"))
  };
  try {
    const res = await dataGateway.createUser(newUser);
    notify(`Compte ${res?.utilisateur?.identifiantConnexion || newUser.identifiantConnexion} créé sur le serveur.`);
    form.reset();
    $("#userModal")?.close();
    await reloadUsers();
  } catch (error) {
    notify(`Création utilisateur impossible : ${error.message}`);
  }
});

$$('[data-message]').forEach(button => button.addEventListener("click", () => openInformation("Information", button.dataset.message)));
$("#printBtn").addEventListener("click", () => window.print());
$("#exportBtn").addEventListener("click", () => {
  const kind = $("#exportSelect").value;
  exportTable({ missions: "#missionTable", interventions: "#interventionTable", measurements: "#measurementTable", incidents: "#incidentTable" }[kind], `roboagri-kin-${kind}.csv`);
  notify(`Export CSV préparé : ${$("#exportSelect").selectedOptions[0].textContent.toLowerCase()}.`);
});

$("#exportServerBtn").addEventListener("click", async () => {
  const token = getAuthToken();
  if (!token) return notify("Connectez-vous pour générer le rapport consolidé.");
  try {
    const response = await fetch(`${DATA_CONFIG.API_BASE_URL.replace(/\/$/, "")}/rapports/export?format=csv`, {
      headers: { Authorization: `Bearer ${token}` }
    });
    if (!response.ok) throw new Error(`Erreur serveur (${response.status}).`);
    const blob = await response.blob();
    const url = URL.createObjectURL(blob);
    const link = document.createElement("a");
    link.href = url; link.download = "roboagri-kin-rapport-consolide.csv";
    document.body.append(link); link.click(); link.remove();
    URL.revokeObjectURL(url);
    notify("Rapport consolidé généré par le serveur (synthèse, mesures, incidents).");
  } catch (error) {
    notify(`Échec de génération du rapport consolidé : ${error.message}`);
  }
});

// Page d'accueil publique, connexion et demande de compte.
// Sans session, seule la vue #accueil est affichée : l'application est masquée (attribut hidden).
const landing = $("#accueil");
const appShell = $("#appShell");
const loginForm = $("#loginForm");
const requestForm = $("#accountRequestForm");

function setLoginMessage(message) {
  const el = $("#loginMessage"); if (!el) return;
  el.textContent = message; el.hidden = !message;
}

function setRequestFeedback(error, success) {
  const errEl = $("#requestMessage"); const okEl = $("#requestSuccess");
  if (errEl) { errEl.textContent = error || ""; errEl.hidden = !error; }
  if (okEl) { okEl.textContent = success || ""; okEl.hidden = !success; }
}

// mode : "login", "request" ou null (présentation seule) ; message : affiché dans le formulaire de connexion.
function showLanding(mode = null, message = "") {
  appShell.hidden = true;
  landing.hidden = false;
  loginForm.hidden = mode !== "login";
  requestForm.hidden = mode !== "request";
  if (mode === "login") {
    loginForm.reset();
    setLoginMessage(message);
    loginForm.querySelector("input[name=username]")?.focus();
  }
  if (mode === "request") requestForm.querySelector("input[name=nom]")?.focus();
  checkServiceHealth();
}

function showApp() {
  landing.hidden = true;
  appShell.hidden = false;
}

$("#showLoginBtn").addEventListener("click", () => showLanding("login"));
$("#showRequestBtn").addEventListener("click", () => { setRequestFeedback("", ""); showLanding("request"); });
$$("[data-landing]").forEach(button => button.addEventListener("click", () => {
  if (button.dataset.landing === "request") setRequestFeedback("", "");
  showLanding(button.dataset.landing);
}));

// État du service (route publique GET /api/health, aucune donnée protégée).
async function checkServiceHealth() {
  const el = $("#landingHealth"); if (!el) return;
  try {
    const response = await fetch(`${DATA_CONFIG.API_BASE_URL.replace(/\/$/, "")}/health`);
    const payload = await response.json().catch(() => null);
    const ok = response.ok && payload?.status === "ok";
    el.textContent = ok ? "État du service : en ligne" : "État du service : indisponible";
    el.classList.toggle("is-ok", ok); el.classList.toggle("is-down", !ok);
  } catch {
    el.textContent = "État du service : injoignable";
    el.classList.remove("is-ok"); el.classList.add("is-down");
  }
}

loginForm.addEventListener("submit", async event => {
  event.preventDefault();
  if (!loginForm.reportValidity()) return;
  const data = new FormData(loginForm);
  const username = String(data.get("username")).trim();
  const password = String(data.get("password"));

  setLoginMessage("");
  try {
    const authResult = await dataGateway.login(username, password);
    const token = authResult.token || authResult.jeton;
    if (!token) throw new Error("Le serveur n'a pas retourné de jeton JWT.");

    // Le rôle affiché provient exclusivement du backend : il n'est ni choisi
    // ni modifiable par l'utilisateur depuis l'interface.
    const role = authResult.role === "administrateur" ? "Administrateur" : "Gestionnaire";

    setAuthSession(token, {
      nom: authResult.nom || username,
      identifiant: authResult.identifiantConnexion,
      role
    });

    sessionExpiredHandled = false;
    state.role = role;
    state.user = { nom: authResult.nom || username, identifiant: authResult.identifiantConnexion };
    renderCurrentUser();
    refreshRoleAccess();
    loginForm.reset();
    showApp();
    showPage("dashboard");
    notify(`Bienvenue ${authResult.nom || username} (${role}). Connecté à l'API.`);
  } catch (error) {
    // 401 du login : message neutre du serveur (identique pour un compte désactivé ou une demande non approuvée).
    const message = error.status === 401 ? (error.message || "Identifiants incorrects.") : error.message;
    setLoginMessage(`Échec d'authentification : ${message}`);
    return;
  }
  loadApiData().catch(error => notify(`Synchronisation partielle : ${error.message}`));
});

requestForm.addEventListener("submit", async event => {
  event.preventDefault();
  setRequestFeedback("", "");
  if (!requestForm.reportValidity()) return;
  const data = new FormData(requestForm);
  const motDePasse = String(data.get("motDePasse"));
  if (motDePasse !== String(data.get("confirmation"))) {
    return setRequestFeedback("Les deux mots de passe saisis ne sont pas identiques.", "");
  }
  try {
    await dataGateway.requestAccount({
      nom: String(data.get("nom")).trim(),
      identifiantConnexion: String(data.get("identifiant")).trim(),
      motDePasse,
      motif: String(data.get("motif") || "").trim()
    });
  } catch (error) {
    // 400 / 409 / 429 : message du serveur.
    return setRequestFeedback(`Demande refusée : ${error.message}`, "");
  }
  requestForm.reset();
  setRequestFeedback("", "Votre demande a été transmise. Un administrateur doit l'approuver avant que vous puissiez vous connecter.");
});

function clearSessionState() {
  Object.assign(state, emptyCollections());
  state.user = null;
  state.role = null;
  renderParcels(); renderZones(); renderMissions(); renderInterventions(); renderMeasurements();
  renderIncidents(); renderSensors(); renderUsers(); renderAccountRequests(); refreshMissionParcelOptions(); refreshZoneParcelOptions();
  refreshInterventionZones(); refreshCultureOptions(); refreshMissionRobots(); refreshGaugeZones(); renderRecommendations();
  renderRobotStrip(); renderRobotsPage([]); renderActivityFeed([]); renderMonthlyChart([]); renderHumidityChart([]);
  renderSeuilsTable(); $("#seuilsHistoryRows")?.replaceChildren();
  updateDashboard(); renderCurrentUser(); refreshRoleAccess();
  ["parcelCount", "missionCount", "measurementCount", "incidentCount", "interventionTotal", "reportRobotCount"].forEach(id => { const el = $(`#${id}`); if (el) el.textContent = "—"; });
  // Fermer les fenêtres ouvertes ; la saisie de texte est annulée par son bouton pour libérer sa promesse.
  $$("dialog[open]").forEach(dialog => {
    const cancel = dialog.querySelector("[data-text-cancel]");
    if (cancel) cancel.click(); else dialog.close();
  });
}

// 401 d'un utilisateur connecté : jeton expiré ou révoqué (compte désactivé, etc.).
let sessionExpiredHandled = false;
function handleSessionExpired() {
  if (sessionExpiredHandled) return;
  sessionExpiredHandled = true;
  clearAuthSession();
  clearSessionState();
  showLanding("login", "Session expirée, veuillez vous reconnecter.");
}

$("#logoutBtn").addEventListener("click", () => {
  clearAuthSession();
  clearSessionState();
  showLanding();
  notify("Vous avez été déconnecté.");
});

// Le lien de la marque ne mène au tableau de bord qu'avec une session ; sinon, retour à l'accueil.
$(".brand").addEventListener("click", event => {
  event.preventDefault();
  if (getAuthToken() && state.role) showPage("dashboard"); else showLanding();
});

// Démarrage : sans jeton → page d'accueil ; avec jeton → application (le premier appel API
// valide le jeton ; un 401 renvoie à l'accueil avec le message de session expirée).
const savedActivePage = state.activePage;
renderParcels();
renderZones();
renderSensors();
renderMissions();
renderInterventions();
renderMeasurements();
renderIncidents();
renderUsers();
refreshMissionParcelOptions();
refreshZoneParcelOptions();
refreshInterventionZones();
updateDashboard();
refreshRoleAccess();
showPage("dashboard");

if (getAuthToken()) {
  try {
    const savedUser = JSON.parse(localStorage.getItem(USER_KEY) || "{}");
    if (savedUser.role) {
      state.role = savedUser.role;
      state.user = { nom: savedUser.nom, identifiant: savedUser.identifiant };
      renderCurrentUser();
      refreshRoleAccess();
      if (canAccess(savedActivePage)) showPage(savedActivePage);
    }
  } catch { /* utilisateur mémorisé illisible : le serveur tranchera via le jeton */ }
  showApp();
  loadApiData().catch(error => notify(`Synchronisation partielle : ${error.message}`));
} else {
  showLanding();
}

// Préférences de l'interface
const settingsKey = "roboagri_kin_preferences";
function loadPreferences() {
  try {
    const prefs = JSON.parse(localStorage.getItem(settingsKey) || "{}");
    if (prefs.appName) $("#settingAppName").value = prefs.appName;
    if (prefs.institution) $("#settingInstitution").value = prefs.institution;
    $("#settingCompact").checked = Boolean(prefs.compact);
    document.body.classList.toggle("compact-tables", Boolean(prefs.compact));
  } catch { /* valeurs par défaut */ }
}

$("#saveSettingsBtn").addEventListener("click", () => {
  const prefs = { appName: $("#settingAppName").value.trim(), institution: $("#settingInstitution").value.trim(), compact: $("#settingCompact").checked };
  if (!prefs.appName || !prefs.institution) return notify("Renseignez le nom de l'application et l'établissement.");
  try {
    localStorage.setItem(settingsKey, JSON.stringify(prefs));
    document.body.classList.toggle("compact-tables", prefs.compact);
    applyBranding();
    notify("Préférences enregistrées.");
  } catch {
    notify("Impossible d'enregistrer les préférences.");
  }
});

loadPreferences();
applyBranding();
