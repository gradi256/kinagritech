"use strict";

/* ROBOAGRI-KIN — Frontend HTML/CSS/JS.
   Mode connecté : synchronisé avec l'API REST Axum & SQLx (kin_agri_tech).
   Le robot unique est ROBO-01.
*/

const ROBOT_ID = "ROBO-01";
const STORAGE_KEY = "roboagri_kin_frontend_v5";
const TOKEN_KEY = "roboagri_kin_jwt_token";
const USER_KEY = "roboagri_kin_user";

const DATA_CONFIG = {
  DATA_MODE: "api", // Mode "api" connecté au backend Axum
  API_BASE_URL: "http://127.0.0.1:8080/api",
  REQUEST_TIMEOUT_MS: 12000
};

// Gestion de la session et du jeton JWT
function getAuthToken() {
  return localStorage.getItem(TOKEN_KEY) || sessionStorage.getItem(TOKEN_KEY) || "";
}

function setAuthSession(token, user) {
  localStorage.setItem(TOKEN_KEY, token);
  if (user) localStorage.setItem(USER_KEY, JSON.stringify(user));
  sessionStorage.setItem("roboagri_demo_session", "1");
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
    const response = await fetch(`${DATA_CONFIG.API_BASE_URL.replace(/\/$/, "")}${path}`, {
      ...options,
      headers,
      signal: controller.signal
    });
    const payload = response.status === 204 ? null : await response.json().catch(() => null);
    if (!response.ok) {
      if (response.status === 401) {
        clearAuthSession();
        $("#loginDialog")?.showModal();
      }
      const errMsg = payload?.message || payload?.error || `Erreur serveur (${response.status}).`;
      throw new Error(errMsg);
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
      body: JSON.stringify({
        identifiantConnexion: username,
        motDePasse: password
      })
    });
  },

  listUsers: async () => {
    return apiRequest("/utilisateurs");
  },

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
    const [parcelles, zones] = await Promise.all([
      apiRequest("/parcelles"),
      apiRequest("/zones").catch(() => [])
    ]);
    return (parcelles || []).map(p => {
      const pZones = (zones || []).filter(z => z.parcelle_id === p.id || z.parcelleId === p.id);
      const cropName = pZones.length > 0 ? (pZones[0].culture_nom || pZones[0].cultureNom || "Culture variée") : "Non définie";
      return {
        id: p.id,
        code: `PAR-${String(p.id).padStart(3, "0")}`,
        name: p.nom,
        localisation: p.localisation,
        crop: cropName,
        zones: pZones.length,
        status: "Active"
      };
    });
  },

  createParcel: async parcel => {
    // 1. Détermination ou création de la culture
    let cultureId = 1;
    try {
      const cultures = await apiRequest("/cultures").catch(() => []);
      const matched = cultures.find(c => c.nom.toLowerCase() === parcel.crop.toLowerCase());
      if (matched) {
        cultureId = matched.id;
      } else {
        const createdCulture = await apiRequest("/cultures", {
          method: "POST",
          body: JSON.stringify({ nom: parcel.crop, type: "Vivrière" })
        });
        cultureId = createdCulture.id;
      }
    } catch (e) {
      console.warn("Utilisation de la culture par défaut", e);
    }

    // 2. Création de la parcelle
    const createdParcelle = await apiRequest("/parcelles", {
      method: "POST",
      body: JSON.stringify({
        nom: parcel.name,
        localisation: "Kinshasa Sud"
      })
    });

    // 3. Création des zones rattachées
    const numZones = Number(parcel.zones) || 1;
    for (let i = 1; i <= numZones; i++) {
      try {
        await apiRequest("/zones", {
          method: "POST",
          body: JSON.stringify({
            nom: `Zone ${String(i).padStart(2, "0")}`,
            ordreParcours: i,
            parcelleId: createdParcelle.id,
            cultureId: cultureId,
            localisation: `Parcelle ${createdParcelle.nom}`
          })
        });
      } catch (err) {
        console.warn(`Création zone ${i} échouée :`, err);
      }
    }

    return {
      id: createdParcelle.id,
      code: `PAR-${String(createdParcelle.id).padStart(3, "0")}`,
      name: createdParcelle.nom,
      localisation: createdParcelle.localisation,
      crop: parcel.crop,
      zones: numZones,
      status: "Active"
    };
  },

  deleteParcel: async codeOrId => {
    const id = typeof codeOrId === "number" ? codeOrId : parseInt(String(codeOrId).replace(/^PAR-/, ""), 10);
    return apiRequest(`/parcelles/${id}`, { method: "DELETE" });
  },

  listZones: async () => {
    const zones = await apiRequest("/zones");
    return (zones || []).map(z => ({
      id: z.id,
      code: `ZON-${String(z.id).padStart(3, "0")}`,
      name: z.nom,
      parcelCode: `PAR-${String(z.parcelleId || z.parcelle_id).padStart(3, "0")}`,
      parcelleNom: z.parcelleNom || z.parcelle_nom,
      cultureNom: z.cultureNom || z.culture_nom || "—",
      status: "Active"
    }));
  },

  createZone: async ({ parcelCode, name }) => {
    const parcelId = parseInt(String(parcelCode).replace(/^PAR-/, ""), 10);
    const cultures = await apiRequest("/cultures").catch(() => [{ id: 1 }]);
    const cultureId = cultures[0]?.id || 1;
    const existingZones = await apiRequest(`/zones?parcelle_id=${parcelId}`).catch(() => []);
    const nextOrdre = (existingZones.length || 0) + 1;

    const res = await apiRequest("/zones", {
      method: "POST",
      body: JSON.stringify({
        nom: name,
        ordreParcours: nextOrdre,
        parcelleId: parcelId,
        cultureId: cultureId,
        localisation: `Parcelle PAR-${parcelId}`
      })
    });
    return {
      id: res.id,
      code: `ZON-${String(res.id).padStart(3, "0")}`,
      name: res.nom,
      parcelCode: `PAR-${String(res.parcelle_id || res.parcelleId || parcelId).padStart(3, "0")}`,
      status: "Active"
    };
  },

  // Module 3 : Missions
  listMissions: async () => {
    const missions = await apiRequest("/missions");
    return (missions || []).map(m => {
      const statusMap = {
        planifiee: "Planifiée",
        "planifiée": "Planifiée",
        en_cours: "En cours",
        terminee: "Terminée",
        "terminée": "Terminée",
        interrompue: "Interrompue"
      };
      const nbZones = m.totalEtapes || 3;
      return {
        id: m.id,
        reference: `MIS-${String(m.id).padStart(3, "0")}`,
        parcel: `Mission #${m.id}`,
        robot: m.robotNom || "ROBO-01",
        zones: Array.from({ length: Number(nbZones) }, (_, i) => `Zone ${i + 1}`),
        date: m.dateCreation ? new Date(m.dateCreation).toLocaleDateString("fr-FR") : new Date().toLocaleDateString("fr-FR"),
        status: statusMap[m.etat] || m.etat
      };
    });
  },

  createMission: async ({ parcel, zones }) => {
    const selectedParcel = state.parcels.find(p => p.name === parcel);
    const parcelZones = state.zones.filter(z => !selectedParcel || z.parcelCode === selectedParcel.code);
    
    let zoneItems = [];
    zones.forEach((zName, index) => {
      const match = parcelZones.find(pz => pz.name === zName);
      if (match && match.id) {
        zoneItems.push({ zoneId: match.id, ordre: index + 1 });
      } else {
        zoneItems.push({ zoneId: index + 1, ordre: index + 1 });
      }
    });

    const res = await apiRequest("/missions", {
      method: "POST",
      body: JSON.stringify({
        robotId: 1,
        zones: zoneItems
      })
    });

    return {
      id: res.id,
      reference: `MIS-${String(res.id).padStart(3, "0")}`,
      parcel: parcel,
      robot: res.robotNom || "ROBO-01",
      zones: zones,
      date: new Date().toLocaleDateString("fr-FR"),
      status: "Planifiée"
    };
  },

  getMissionDetail: async id => {
    return apiRequest(`/missions/${id}`);
  },

  // Module 4 : Mesures & Incidents
  listMeasurements: async () => {
    const mesures = await apiRequest("/mesures");
    return (mesures || []).map(m => {
      const valid = m.statut === "valide";
      const dt = m.horodatage ? new Date(m.horodatage).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" }) : "—";
      return {
        reference: `MES-${String(m.id).padStart(3, "0")}`,
        zone: `Zone ${String(m.zone_id).padStart(2, "0")}`,
        date: dt,
        index: Math.round(m.indice_relatif),
        valid: valid,
        note: valid ? "" : "Mesure invalide (écart de contrôle)"
      };
    });
  },

  listIncidents: async () => {
    const incidents = await apiRequest("/rapports/incidents");
    return (incidents || []).map(inc => {
      const dt = inc.horodatage ? new Date(inc.horodatage).toLocaleDateString("fr-FR") : "—";
      return {
        reference: `INC-${String(inc.id).padStart(3, "0")}`,
        robot: inc.robotNom || "ROBO-01",
        type: inc.typeIncident || "Incident",
        date: dt,
        status: "Ouvert",
        details: inc.description
      };
    });
  },

  // Module 5 : Irrigation & Interventions
  listInterventions: async () => {
    const list = await apiRequest("/arrosages-manuels");
    return (list || []).map(item => ({
      id: item.id,
      reference: `INT-${String(item.id).padStart(3, "0")}`,
      zone: `${item.zoneNom || ("Zone " + item.zoneId)} · ${item.parcelleNom || "Parcelle"}`,
      operator: item.utilisateurNom || "Opérateur",
      duration: `${item.dureeMinutes} min`,
      volume: "Non renseigné",
      status: "Enregistrée"
    }));
  },

  createIntervention: async intervention => {
    let targetZoneId = 1;
    const parts = intervention.zone.split("·").map(s => s.trim());
    const zName = parts[0];
    const match = state.zones.find(z => z.name === zName || `${z.name} · ${z.parcelleNom}` === intervention.zone);
    if (match && match.id) {
      targetZoneId = match.id;
    }

    const res = await apiRequest("/arrosages-manuels", {
      method: "POST",
      body: JSON.stringify({
        zoneId: targetZoneId,
        dureeMinutes: intervention.durationMinutes
      })
    });

    return {
      reference: `INT-${String(res.id).padStart(3, "0")}`,
      zone: intervention.zone,
      operator: state.user?.nom || "Opérateur",
      duration: `${res.duree_minutes || intervention.durationMinutes} min`,
      volumeLitres: null,
      status: "Enregistrée"
    };
  },

  // Module 6 : Supervision
  getDashboard: async () => {
    return apiRequest("/rapports/synthese");
  },

  getRobotStatus: async (robotId = 1) => {
    return apiRequest(`/robot/status?robot_id=${robotId}`);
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
      robot: ROBOT_ID,
      status: c.statut,
      lastSignal: c.dernierSignal || "Non disponible"
    }));
  },

  createSensor: async sensor => {
    const res = await apiRequest("/capteurs", {
      method: "POST",
      body: JSON.stringify({
        hardwareId: sensor.id,
        type: sensor.type,
        robotId: 1
      })
    });
    return {
      id: res.code,
      dbId: res.id,
      type: res.typeCapteur,
      robot: ROBOT_ID,
      status: res.statut,
      lastSignal: res.dernierSignal || "Non disponible"
    };
  },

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
  sensors: "Capteurs", robot: "Robots", users: "Utilisateurs", assistant: "Assistant intelligent",
  settings: "Paramètres"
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
  users: ["Administrateur"],
  assistant: ["Administrateur", "Gestionnaire"]
};

const initialState = {
  role: "Administrateur",
  user: { nom: "Administrateur Système", identifiant: "admin" },
  users: [
    { identifiant_connexion: "admin", nom: "Administrateur Système", role: "administrateur" }
  ],
  parcels: [
    { code: "PAR-001", name: "Parcelle A", crop: "Maïs", zones: 3, status: "Active" },
    { code: "PAR-002", name: "Parcelle B", crop: "Manioc", zones: 4, status: "Active" },
    { code: "PAR-003", name: "Parcelle C", crop: "Haricot", zones: 4, status: "Désactivée" }
  ],
  missions: [
    { reference: "MIS-024", parcel: "Parcelle A", robot: ROBOT_ID, zones: ["Zone 01", "Zone 02", "Zone 03"], date: "03/11/2026", status: "Terminée" },
    { reference: "MIS-023", parcel: "Parcelle B", robot: ROBOT_ID, zones: ["Zone 01", "Zone 02", "Zone 03", "Zone 04"], date: "02/11/2026", status: "Terminée" },
    { reference: "MIS-022", parcel: "Parcelle A", robot: ROBOT_ID, zones: ["Zone 01", "Zone 02", "Zone 03"], date: "01/11/2026", status: "Interrompue" }
  ],
  interventions: [
    { reference: "INT-018", zone: "Zone 02 · Parcelle A", operator: "Opérateur 01", duration: "18 min", volume: "Non renseigné", status: "Enregistrée" },
    { reference: "INT-017", zone: "Zone 01 · Parcelle A", operator: "Opérateur 01", duration: "12 min", volume: "20 L", status: "Enregistrée" }
  ],
  zones: [
    { code: "ZON-001", name: "Zone 01", parcelCode: "PAR-001", status: "Active" },
    { code: "ZON-002", name: "Zone 02", parcelCode: "PAR-001", status: "Active" },
    { code: "ZON-003", name: "Zone 03", parcelCode: "PAR-001", status: "Active" },
    { code: "ZON-004", name: "Zone 01", parcelCode: "PAR-002", status: "Active" },
    { code: "ZON-005", name: "Zone 02", parcelCode: "PAR-002", status: "Active" },
    { code: "ZON-006", name: "Zone 03", parcelCode: "PAR-002", status: "Active" },
    { code: "ZON-007", name: "Zone 04", parcelCode: "PAR-002", status: "Active" },
    { code: "ZON-008", name: "Zone 01", parcelCode: "PAR-003", status: "Active" },
    { code: "ZON-009", name: "Zone 02", parcelCode: "PAR-003", status: "Active" },
    { code: "ZON-010", name: "Zone 03", parcelCode: "PAR-003", status: "Active" },
    { code: "ZON-011", name: "Zone 04", parcelCode: "PAR-003", status: "Active" }
  ],
  measurements: [
    { reference: "MES-104", zone: "Zone 02 · Parcelle A", date: "03/11/2026 · 09:42", index: 24, valid: true },
    { reference: "MES-103", zone: "Zone 01 · Parcelle A", date: "03/11/2026 · 08:55", index: 48, valid: true },
    { reference: "MES-102", zone: "Zone 03 · Parcelle A", date: "02/11/2026 · 15:20", index: 76, valid: true },
    { reference: "MES-101", zone: "Zone 02 · Parcelle A", date: "02/11/2026 · 11:10", index: null, valid: false, note: "Marqueur non reconnu" }
  ],
  incidents: [
    { reference: "INC-008", type: "Perte de connexion", date: "03/11/2026", status: "Ouvert", details: "Vérifier la cause, puis confirmer la résolution avant toute demande de redémarrage." },
    { reference: "INC-007", type: "Obstacle détecté", date: "02/11/2026", status: "Résolu", details: "Incident résolu : le robot a été redémarré après vérification." }
  ],
  sensors: [
    { id: "CAP-001", type: "Humidité du sol", robot: ROBOT_ID, status: "À connecter", lastSignal: "Non disponible" },
    { id: "CAP-002", type: "Distance / obstacle", robot: ROBOT_ID, status: "À connecter", lastSignal: "Non disponible" }
  ],
  nextParcel: 4, nextMission: 25, nextIntervention: 19, nextZone: 12, activePage: "dashboard"
};

function loadState() {
  try {
    const saved = JSON.parse(localStorage.getItem(STORAGE_KEY));
    if (!saved || typeof saved !== "object") return structuredClone(initialState);
    return {
      ...structuredClone(initialState), ...saved,
      parcels: Array.isArray(saved.parcels) ? saved.parcels : structuredClone(initialState.parcels),
      missions: Array.isArray(saved.missions) ? saved.missions : structuredClone(initialState.missions),
      interventions: Array.isArray(saved.interventions) ? saved.interventions : structuredClone(initialState.interventions),
      zones: Array.isArray(saved.zones) && saved.zones.length ? saved.zones : structuredClone(initialState.zones),
      sensors: Array.isArray(saved.sensors) && saved.sensors.length ? saved.sensors : structuredClone(initialState.sensors),
      measurements: Array.isArray(saved.measurements) ? saved.measurements : structuredClone(initialState.measurements),
      incidents: Array.isArray(saved.incidents) ? saved.incidents : structuredClone(initialState.incidents),
      users: Array.isArray(saved.users) ? saved.users : structuredClone(initialState.users),
      nextZone: Number.isInteger(saved.nextZone) && saved.nextZone > 0 ? saved.nextZone : initialState.nextZone
    };
  } catch { return structuredClone(initialState); }
}

const state = loadState();
const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
let toastTimer;

function persistState() {
  try {
    const { role, ...persistentData } = state;
    localStorage.setItem(STORAGE_KEY, JSON.stringify(persistentData));
  } catch { notify("Stockage local indisponible : les changements ne seront pas conservés après fermeture."); }
}

function notify(message) {
  const toast = $("#toast");
  if (!toast) return;
  toast.textContent = message;
  toast.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => { toast.hidden = true; }, 3200);
}

function canAccess(page) { return Boolean(permissions[page]?.includes(state.role)); }

function showPage(page) {
  if (!titles[page]) return;
  if (!canAccess(page)) return notify("Accès refusé : votre compte ne possède pas les permissions nécessaires pour cette page.");
  state.activePage = page;
  $$(".page").forEach(section => section.classList.toggle("active", section.id === `page-${page}`));
  $$(".nav-link").forEach(button => {
    const active = button.dataset.page === page;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page"); else button.removeAttribute("aria-current");
  });
  $("#breadcrumb").textContent = titles[page];
  $("#sidebar").classList.remove("open");
}

function refreshRoleAccess() {
  $$(".nav-link[data-page]").forEach(button => { button.hidden = !canAccess(button.dataset.page); });
  $$(".page[data-roles]").forEach(section => { section.hidden = !canAccess(section.id.replace("page-", "")); });
  $$('[data-roles]:not(.nav-link):not(.page)').forEach(control => {
    control.hidden = !control.dataset.roles.split(",").map(role => role.trim()).includes(state.role);
  });
  if (!canAccess(state.activePage)) showPage("dashboard");
}

function renderCurrentUser() {
  const nameEl = $("#currentUserName");
  const roleEl = $("#currentUserRole");
  const avatarEl = $("#currentUserAvatar");
  if (!nameEl || !roleEl) return;
  const nom = state.user?.nom || "—";
  nameEl.textContent = nom;
  roleEl.textContent = state.role === "Administrateur" ? "Administrateur" : "Gestionnaire";
  if (avatarEl) avatarEl.textContent = nom.trim().charAt(0).toUpperCase() || "U";
}

function cell(value) { const td = document.createElement("td"); td.textContent = value ?? "—"; return td; }

const STATUS_TONES = {
  ok: ["active", "actif", "terminée", "enregistrée", "valide", "résolu"],
  warn: ["planifiée", "planifiée (locale)", "en cours", "à connecter", "ouvert", "interrompue"],
  bad: ["désactivée", "annulée", "invalide"]
};

function statusBadge(value) {
  const key = String(value).toLocaleLowerCase("fr");
  const tone = Object.keys(STATUS_TONES).find(name => STATUS_TONES[name].includes(key)) || "neutral";
  const span = document.createElement("span"); span.className = `status status-${tone}`; span.textContent = value; return span;
}

const zoneLabel = zone => {
  const p = state.parcels.find(item => item.code === zone.parcelCode);
  return `${zone.name} · ${p?.name || zone.parcelleNom || "?"}`;
};

const activeZonesOf = parcelCode => state.zones.filter(zone => zone.parcelCode === parcelCode && zone.status === "Active");
const decisionOf = index => index < 30 ? "low" : index > 70 ? "high" : "mid";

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
  state.parcels.forEach(parcel => {
    const row = document.createElement("tr");
    const countZones = state.zones.filter(z => z.parcelCode === parcel.code).length;
    [parcel.code, parcel.name, parcel.crop, String(countZones).padStart(2, "0")].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(parcel.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation("Détail de la parcelle", `${parcel.code} · ${parcel.name} · ${parcel.crop} · ${countZones} zone(s) · ${parcel.status}.`)));
    actions.append(actionButton(parcel.status === "Active" ? "Désactiver" : "Réactiver", "table-action", () => {
      parcel.status = parcel.status === "Active" ? "Désactivée" : "Active";
      persistState(); renderParcels(); renderZones(); refreshMissionParcelOptions(); refreshZoneParcelOptions(); updateDashboard();
      notify(`La parcelle ${parcel.name} est maintenant ${parcel.status.toLowerCase()}.`);
    }));
    actions.append(actionButton("Supprimer", "table-action danger-text", async () => {
      const linkedMissions = state.missions.filter(m => m.parcel === parcel.name);
      if (linkedMissions.length) {
        return notify(`Suppression refusée : ${parcel.name} est liée à ${linkedMissions.length} mission(s). Désactivez-la pour la conserver dans l'historique.`);
      }
      const linkedZones = state.zones.filter(zone => zone.parcelCode === parcel.code);
      if (linkedZones.length) return notify(`Suppression refusée : ${parcel.name} possède ${linkedZones.length} zone(s). Désactivez la parcelle pour conserver le référentiel.`);
      const accepted = window.confirm(`Voulez-vous vraiment supprimer la parcelle « ${parcel.name} » (${parcel.code}) ? Cette action est définitive.`);
      if (!accepted) return;
      if (DATA_CONFIG.DATA_MODE === "api") {
        try { await dataGateway.deleteParcel(parcel.code); }
        catch (error) { return notify(`Suppression impossible : ${error.message}`); }
      }
      state.parcels = state.parcels.filter(p => p.code !== parcel.code);
      persistState(); renderParcels(); renderZones(); refreshMissionParcelOptions(); refreshZoneParcelOptions(); updateDashboard();
      notify(`La parcelle ${parcel.name} a été supprimée.`);
    }));
    row.append(actions); body.append(row);
  });
  updateDashboard();
}

function renderZones() {
  const body = $("#zoneRows"); if (!body) return; body.replaceChildren();
  if (!state.zones.length) {
    const row = document.createElement("tr"); const empty = cell("Aucune zone enregistrée. Utilisez « Ajouter une zone » pour commencer.");
    empty.colSpan = 6; empty.className = "empty-row"; row.append(empty); body.append(row); return;
  }
  state.zones.forEach(zone => {
    const parcel = state.parcels.find(item => item.code === zone.parcelCode);
    const row = document.createElement("tr");
    [zone.code, zone.name, parcel?.name || zone.parcelleNom || "Parcelle", parcel?.crop || zone.cultureNom || "—"].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(zone.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Zone ${zone.code}`, `${zone.name}\nParcelle : ${parcel?.name || zone.parcelleNom || "indisponible"}\nCulture : ${parcel?.crop || zone.cultureNom || "—"}\nStatut : ${zone.status}`)));
    actions.append(actionButton(zone.status === "Active" ? "Désactiver" : "Réactiver", "table-action", () => {
      zone.status = zone.status === "Active" ? "Désactivée" : "Active";
      persistState(); renderZones(); renderParcels(); refreshMissionParcelOptions(); refreshInterventionZones(); notify(`${zone.name} est maintenant ${zone.status.toLowerCase()}.`);
    }));
    row.append(actions); body.append(row);
  });
}

function renderSensors() {
  const body = $("#sensorRows"); if (!body) return; body.replaceChildren();
  const connectedCountEl = $("#sensorsConnectedCount");
  const transmissionEl = $("#sensorsTransmission");
  const historyEl = $("#sensorsHistoryNote");
  const connected = state.sensors.filter(s => (s.status || "").toLowerCase().includes("connect")).length;
  if (connectedCountEl) connectedCountEl.textContent = `${connected} / ${state.sensors.length}`;
  if (transmissionEl) transmissionEl.textContent = connected > 0 ? "Active" : "Aucune";
  if (historyEl) historyEl.textContent = state.sensors.length ? "Disponible (inventaire serveur)" : "Aucun capteur enregistré";

  if (!state.sensors.length) {
    const row = document.createElement("tr"); const empty = cell("Aucun capteur dans l’inventaire. Utilisez « Enregistrer un capteur » pour en ajouter un.");
    empty.colSpan = 6; empty.className = "empty-row"; row.append(empty); body.append(row); return;
  }
  state.sensors.forEach(sensor => {
    const row = document.createElement("tr");
    [sensor.id, sensor.type, sensor.robot || ROBOT_ID, sensor.status, sensor.lastSignal || "Non disponible"].forEach(value => row.append(cell(value)));
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => openInformation(`Capteur ${sensor.id}`, `Type : ${sensor.type}\nRobot : ${sensor.robot || ROBOT_ID}\nÉtat : ${sensor.status}\nDernier signal : ${sensor.lastSignal || "Non disponible"}\n\nCapteur configuré pour le suivi des missions de mesure.`)));
    row.append(actions); body.append(row);
  });
}

function renderUsers() {
  const body = $("#usersRows"); if (!body) return; body.replaceChildren();
  const list = state.users && state.users.length ? state.users : [
    { identifiant_connexion: "admin", nom: "Administrateur Système", role: "administrateur" }
  ];
  list.forEach(u => {
    const row = document.createElement("tr");
    const id = u.identifiantConnexion || u.identifiant_connexion || `USR-${u.id}`;
    const name = u.nom || "Utilisateur";
    const roleLabel = (u.role === "administrateur" || u.role === "Administrateur") ? "Administrateur" : (u.role === "gestionnaire" ? "Gestionnaire" : u.role);
    [id, name, roleLabel].forEach(val => row.append(cell(val)));
    const stTd = document.createElement("td");
    stTd.append(statusBadge("Actif"));
    row.append(stTd);
    body.append(row);
  });
}

function refreshInterventionZones() {
  const select = $("#interventionZone"); if (!select) return;
  select.replaceChildren();
  state.zones.filter(zone => zone.status === "Active").forEach(zone => {
    const option = document.createElement("option"); option.value = zoneLabel(zone); option.textContent = zoneLabel(zone); select.append(option);
  });
}

function refreshMissionZones() {
  const box = $("#missionZones"); if (!box) return; box.replaceChildren();
  const parcel = state.parcels.find(p => p.name === $("#missionParcel").value);
  if (!parcel) return;
  activeZonesOf(parcel.code).forEach(zone => {
    const label = document.createElement("label"); label.className = "check-chip";
    const input = document.createElement("input"); input.type = "checkbox"; input.name = "zones"; input.value = zone.name;
    label.append(input, document.createTextNode(` ${zone.name}`)); box.append(label);
  });
}

function refreshZoneParcelOptions() {
  const select = $("#zoneParcelSelect"); if (!select) return;
  const previous = select.value; select.replaceChildren();
  state.parcels.filter(parcel => parcel.status === "Active").forEach(parcel => {
    const option = document.createElement("option"); option.value = parcel.code; option.textContent = `${parcel.name} — ${parcel.crop}`; select.append(option);
  });
  if ([...select.options].some(option => option.value === previous)) select.value = previous;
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
      ? detail.incidents.map(i => `  • ${i.type_incident} — ${i.description}`).join("\n")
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
  state.missions.forEach(mission => {
    const row = document.createElement("tr");
    [mission.reference, mission.robot || ROBOT_ID, `${mission.parcel} · ${mission.zones.length} zones`, mission.date].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(mission.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Consulter", "table-action", () => showMissionDetail(mission)));
    row.append(actions); body.append(row);
  });
  $("#missionCount").textContent = String(state.missions.length).padStart(2, "0");
}

function renderInterventions() {
  const body = $("#interventionRows"); if (!body) return; body.replaceChildren();
  state.interventions.forEach(item => {
    const row = document.createElement("tr");
    [item.reference, item.zone, item.operator, item.duration, item.volume || "Non renseigné"].forEach(value => row.append(cell(value)));
    const status = document.createElement("td"); status.append(statusBadge(item.status)); row.append(status);
    const actions = document.createElement("td");
    // Pas de bouton « Annuler » : le backend n'a pas d'endpoint de modification/suppression
    // pour les arrosages manuels (statut toujours « Enregistrée », aucune annulation possible).
    actions.textContent = "—";
    row.append(actions); body.append(row);
  });
}

function updateDashboard() {
  const pad = n => String(n).padStart(2, "0");
  $("#parcelCount").textContent = pad(state.parcels.filter(p => p.status === "Active").length);
  $("#missionCount").textContent = pad(state.missions.length);
  $("#measurementCount").textContent = pad(state.measurements.length);
  $("#incidentCount").textContent = pad(state.incidents.filter(i => i.status === "Ouvert").length);
  $("#interventionTotal").textContent = String(state.interventions.length);
}

function renderRobotStrip(telemetrie) {
  const label = $("#dashboardModeLabel");
  if (label) label.textContent = "Connecté à l'API Axum";
  if (!telemetrie) return;
  const statusEl = $("#robotStripStatus");
  if (statusEl) {
    statusEl.textContent = telemetrie.statutConnexion || (telemetrie.actif ? "Connecté (Nominal)" : "Inactif");
    statusEl.className = `status ${telemetrie.actif ? "status-ok" : "status-neutral"}`;
  }
  const activityEl = $("#robotStripActivity");
  if (activityEl && telemetrie.derniereActivite) {
    activityEl.textContent = new Date(telemetrie.derniereActivite).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" });
  }
  const indicator = $("#robotStripIndicator");
  if (indicator) indicator.classList.toggle("indicator-off", !telemetrie.actif);
}

function renderRobotsPage(robots) {
  const list = $("#robotsList");
  const countTag = $("#robotCountTag");
  const stripCount = $("#robotStripCount");
  const settingsStatus = $("#settingsRobotsStatus");
  if (!Array.isArray(robots) || !robots.length) {
    if (countTag) countTag.textContent = "Aucun robot enregistré";
    if (stripCount) stripCount.textContent = "Aucun robot configuré";
    if (settingsStatus) settingsStatus.textContent = "Aucun robot enregistré";
    return;
  }
  if (countTag) countTag.textContent = `${robots.length} robot${robots.length > 1 ? "s" : ""} enregistré${robots.length > 1 ? "s" : ""}`;
  if (stripCount) stripCount.textContent = `${robots.length} robot${robots.length > 1 ? "s" : ""} configuré${robots.length > 1 ? "s" : ""}`;
  if (settingsStatus) {
    const actifs = robots.filter(r => r.actif).length;
    settingsStatus.textContent = `${robots.length} enregistré${robots.length > 1 ? "s" : ""} · ${actifs} connecté${actifs > 1 ? "s" : ""}`;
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
    const connexionLabel = r.actif ? "Connectée (API Axum)" : "Non connectée";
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
    statusBadgeEl.className = `status ${r.actif ? "status-ok" : "status-neutral"}`;
    statusBadgeEl.textContent = r.statutConnexion;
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
      statRow("Batterie", `${r.niveauBatterie}%`),
      statRow("Position", r.dernierePosition || "Non renseignée"),
      statRow("Dernier signal", `${r.forceSignal} dBm`)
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
    const date = m.dateHeure ? new Date(m.dateHeure) : null;
    xLabel.textContent = date && !Number.isNaN(date.getTime())
      ? date.toLocaleDateString("fr-FR", { day: "2-digit", month: "2-digit" })
      : "—";
    xLabels.append(xLabel);
  });
}

function renderActivityFeed(activites) {
  const list = $("#activityList"); if (!list || !Array.isArray(activites) || !activites.length) return;
  list.replaceChildren();
  const icons = { mesure: "Mesure reçue", mission: "Mission", arrosage: "Intervention enregistrée", incident: "Incident signalé" };
  activites.slice(0, 8).forEach(a => {
    const li = document.createElement("li");
    const time = document.createElement("span"); time.className = "activity-time";
    time.textContent = /^\d{4}-\d{2}-\d{2}/.test(a.horodatage || "")
      ? new Date(a.horodatage).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" })
      : (a.horodatage || "—");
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
  if (!area || !Array.isArray(mois) || !mois.length) return;
  const maxTotal = Math.max(1, ...mois.map(m => Number(m.total) || 0));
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
    const hauteur = Math.min(100, Math.round((Number(m.total) || 0) / axisTop * 100));
    bar.style.height = `${hauteur}%`;
    const total = document.createElement("strong"); total.textContent = String(m.total ?? 0);
    const label = document.createElement("span"); label.textContent = m.moisLabel || m.mois_label || m.mois;
    column.append(bar, total, label);
    area.append(column);
  });
  if (footnote) footnote.textContent = "Missions réellement enregistrées par mois, calculées côté serveur.";
}

async function renderSeuilsTable() {
  const body = $("#seuilsRows"); const note = $("#seuilsNote");
  if (!body) return;
  const isAdmin = state.role === "Administrateur";
  if (note) note.textContent = isAdmin
    ? "Chaque modification est historisée dans le journal des seuils (audit)."
    : "Connectez-vous en tant qu'Administrateur pour modifier les seuils par zone.";
  if (!state.zones.length) {
    body.replaceChildren();
    return;
  }
  const seuils = await Promise.all(
    state.zones.map(zone => dataGateway.getSeuil(zone.id).catch(() => ({ valeurBasse: 30, valeurHaute: 70 })))
  );
  body.replaceChildren();
  state.zones.forEach((zone, index) => {
    const seuil = seuils[index] || { valeurBasse: 30, valeurHaute: 70 };
    const row = document.createElement("tr");
    row.append(cell(`${zone.name} · ${zone.parcelleNom || zone.parcelCode}`));

    const basseTd = document.createElement("td");
    const basseInput = document.createElement("input");
    basseInput.type = "number"; basseInput.min = "0"; basseInput.max = "100"; basseInput.step = "0.1";
    basseInput.value = seuil.valeurBasse; basseInput.disabled = !isAdmin; basseInput.className = "seuil-input";
    basseTd.append(basseInput); row.append(basseTd);

    const hauteTd = document.createElement("td");
    const hauteInput = document.createElement("input");
    hauteInput.type = "number"; hauteInput.min = "0"; hauteInput.max = "100"; hauteInput.step = "0.1";
    hauteInput.value = seuil.valeurHaute; hauteInput.disabled = !isAdmin; hauteInput.className = "seuil-input";
    hauteTd.append(hauteInput); row.append(hauteTd);

    const actionTd = document.createElement("td");
    if (isAdmin) {
      actionTd.append(actionButton("Enregistrer", "table-action", async () => {
        const basse = parseFloat(basseInput.value); const haute = parseFloat(hauteInput.value);
        if (Number.isNaN(basse) || Number.isNaN(haute) || basse >= haute) {
          return notify("Le seuil bas doit être strictement inférieur au seuil haut.");
        }
        try {
          await dataGateway.setSeuil(zone.id, basse, haute);
          notify(`Seuils de ${zone.name} mis à jour et historisés.`);
          renderSeuilsHistory().catch(e => console.warn("Erreur rafraîchissement historique des seuils:", e));
        } catch (err) {
          notify(`Échec de mise à jour des seuils : ${err.message}`);
        }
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
    const zone = state.zones.find(z => z.id === entry.zoneId);
    const zoneLabel = zone ? `${zone.name} · ${zone.parcelleNom || zone.parcelCode}` : `Zone #${entry.zoneId}`;
    const ancien = `${entry.ancienneValeurBasse}% – ${entry.ancienneValeurHaute}%`;
    const nouveau = `${entry.nouvelleValeurBasse}% – ${entry.nouvelleValeurHaute}%`;
    const date = entry.dateModification ? new Date(entry.dateModification).toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" }) : "—";
    const row = document.createElement("tr");
    [zoneLabel, entry.utilisateurNom, ancien, nouveau, date].forEach(v => row.append(cell(v)));
    body.append(row);
  });
}

function renderMeasurements() {
  const body = $("#measurementRows"); if (!body) return; body.replaceChildren();
  const labels = { low: "Insuffisant — recommandation enregistrée", mid: "Aucune action", high: "Humidité suffisante" };
  state.measurements.forEach(m => {
    const row = document.createElement("tr");
    [m.reference, m.zone, m.date, m.valid ? m.index : "—"].forEach(v => row.append(cell(v)));
    const validity = document.createElement("td"); validity.append(statusBadge(m.valid ? "Valide" : "Invalide")); row.append(validity);
    row.append(cell(m.valid ? labels[decisionOf(m.index)] : (m.note || "Mesure ignorée")));
    body.append(row);
  });
  const valid = state.measurements.filter(m => m.valid);
  const counts = { low: 0, mid: 0, high: 0 };
  valid.forEach(m => counts[decisionOf(m.index)]++);
  $("#decLow").textContent = counts.low; $("#decMid").textContent = counts.mid; $("#decHigh").textContent = counts.high;
  $("#donutTotal").textContent = valid.length;
  const total = valid.length || 1, a = counts.high / total * 100, b = a + counts.mid / total * 100;
  $("#decisionDonut").style.background = valid.length ? `conic-gradient(#39734b 0 ${a}%, #3287b5 ${a}% ${b}%, #91a9bb ${b}% 100%)` : "#25434a";
  const markers = $("#measurementMarkers"); if (!markers) return; markers.replaceChildren();
  valid.slice(0, 3).forEach((m, i) => {
    const dot = document.createElement("span"); dot.className = "measurement-marker"; dot.title = `Indice ${m.index}`;
    dot.style.top = `${100 - m.index}%`; dot.style.left = `${36 + i * 15}%`; markers.append(dot);
  });
}

function renderIncidents() {
  const body = $("#incidentRows"); if (!body) return; body.replaceChildren();
  state.incidents.forEach(inc => {
    const row = document.createElement("tr");
    [inc.reference, inc.robot || ROBOT_ID, inc.type, inc.date].forEach(v => row.append(cell(v)));
    const status = document.createElement("td"); status.append(statusBadge(inc.status)); row.append(status);
    const actions = document.createElement("td");
    actions.append(actionButton("Examiner", "table-action", () => openInformation(`Incident ${inc.reference}`, inc.details)));
    if (inc.status === "Ouvert" && state.role !== "Administrateur") actions.append(actionButton("Marquer résolu", "table-action", () => {
      if (!window.confirm(`Confirmer la résolution de ${inc.reference} ? Le redémarrage du robot reste une action distincte.`)) return;
      inc.status = "Résolu"; inc.details = "Incident marqué comme résolu par un utilisateur autorisé."; persistState(); renderIncidents(); updateDashboard(); notify("Incident marqué comme résolu.");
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
  state.parcels.filter(parcel => parcel.status === "Active" && activeZonesOf(parcel.code).length >= 3).forEach(parcel => {
    const option = document.createElement("option"); option.value = parcel.name; option.textContent = `${parcel.name} — ${parcel.crop}`; select.append(option);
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
  if (DATA_CONFIG.DATA_MODE !== "api") return;
  if (!DATA_CONFIG.API_BASE_URL) return notify("Mode API : renseignez l'adresse du serveur dans script.js.");
  const token = getAuthToken();
  if (!token) return;

  try {
    const [
      parcels, zones, interventions, missions, measurements, incidents, synthese,
      robotStatus, monthlyMissions, recentActivities, sensors, robots, humidityHistory
    ] = await Promise.all([
      dataGateway.listParcels().catch(e => { console.warn("Erreur chargement parcelles:", e); return null; }),
      dataGateway.listZones().catch(e => { console.warn("Erreur chargement zones:", e); return null; }),
      dataGateway.listInterventions().catch(e => { console.warn("Erreur chargement interventions:", e); return null; }),
      dataGateway.listMissions().catch(e => { console.warn("Erreur chargement missions:", e); return null; }),
      dataGateway.listMeasurements().catch(e => { console.warn("Erreur chargement mesures:", e); return null; }),
      dataGateway.listIncidents().catch(e => { console.warn("Erreur chargement incidents:", e); return null; }),
      dataGateway.getDashboard().catch(e => { console.warn("Erreur chargement synthèse:", e); return null; }),
      dataGateway.getRobotStatus(1).catch(e => { console.warn("Erreur chargement télémétrie robot:", e); return null; }),
      dataGateway.getMonthlyMissions().catch(e => { console.warn("Erreur chargement missions mensuelles:", e); return null; }),
      dataGateway.getRecentActivities().catch(e => { console.warn("Erreur chargement activités récentes:", e); return null; }),
      dataGateway.listSensors().catch(e => { console.warn("Erreur chargement capteurs:", e); return null; }),
      dataGateway.listRobots().catch(e => { console.warn("Erreur chargement liste des robots:", e); return null; }),
      dataGateway.getHumidityHistory(7).catch(e => { console.warn("Erreur chargement historique d'humidité:", e); return null; })
    ]);

    if (Array.isArray(parcels)) state.parcels = parcels;
    if (Array.isArray(zones)) state.zones = zones;
    if (Array.isArray(interventions)) state.interventions = interventions;
    if (Array.isArray(missions)) state.missions = missions;
    if (Array.isArray(measurements)) state.measurements = measurements;
    if (Array.isArray(incidents)) state.incidents = incidents;
    if (Array.isArray(sensors)) state.sensors = sensors;

    if (state.role === "Administrateur") {
      try {
        const users = await dataGateway.listUsers();
        if (Array.isArray(users)) state.users = users;
        renderUsers();
      } catch (err) {
        console.warn("Erreur chargement utilisateurs (admin):", err);
      }
    }

    renderParcels();
    renderZones();
    renderMissions();
    renderInterventions();
    renderMeasurements();
    renderIncidents();
    renderSensors();
    refreshMissionParcelOptions();
    refreshZoneParcelOptions();
    refreshInterventionZones();
    renderRobotStrip(robotStatus);
    renderRobotsPage(robots);
    renderMonthlyChart(monthlyMissions);
    renderActivityFeed(recentActivities);
    renderHumidityChart(humidityHistory);
    renderSeuilsTable().catch(e => console.warn("Erreur chargement seuils par zone:", e));
    renderSeuilsHistory().catch(e => console.warn("Erreur chargement historique des seuils:", e));

    if (synthese) {
      const pad = n => String(n).padStart(2, "0");
      if (synthese.totalParcelles != null) $("#parcelCount").textContent = pad(synthese.totalParcelles);
      if (synthese.totalMissions != null) $("#missionCount").textContent = pad(synthese.totalMissions);
      if (synthese.totalMesures != null) $("#measurementCount").textContent = pad(synthese.totalMesures);
      if (synthese.incidentsSignales != null) $("#incidentCount").textContent = pad(synthese.incidentsSignales);
      if (synthese.totalArrosagesManuels != null) $("#interventionTotal").textContent = String(synthese.totalArrosagesManuels);
    } else {
      updateDashboard();
    }

    notify("Données synchronisées avec le serveur Axum.");
  } catch (error) {
    notify(`Synchronisation API partielle : ${error.message}`);
  }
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
  const parcel = { name: String(data.get("name")).trim(), crop: String(data.get("crop")).trim(), zones: Number(data.get("zones")), status: "Active" };
  if (!parcel.name || !parcel.crop || !Number.isInteger(parcel.zones) || parcel.zones < 1 || parcel.zones > 99) return notify("Vérifiez les informations de la parcelle.");
  if (DATA_CONFIG.DATA_MODE === "api") {
    try {
      const saved = await dataGateway.createParcel(parcel);
      state.parcels.unshift(saved);
      notify("Parcelle et ses zones créées avec succès sur le serveur.");
    } catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
  } else {
    const code = `PAR-${String(state.nextParcel++).padStart(3, "0")}`;
    state.parcels.push({ ...parcel, code });
    for (let i = 1; i <= parcel.zones; i++) state.zones.push({ code: `ZON-${String(state.nextZone++).padStart(3, "0")}`, name: `Zone ${String(i).padStart(2, "0")}`, parcelCode: code, status: "Active" });
  }
  persistState(); renderParcels(); renderZones(); refreshMissionParcelOptions(); refreshZoneParcelOptions(); refreshInterventionZones(); form.reset(); $("#parcelModal").close();
});

$("#missionParcel").addEventListener("change", refreshMissionZones);

// Missions : Planification connectée à Axum (SQ05)
$("#planMissionBtn").addEventListener("click", () => {
  refreshMissionParcelOptions();
  if (!state.parcels.some(parcel => parcel.status === "Active" && activeZonesOf(parcel.code).length >= 3)) return notify("Aucune parcelle active ne possède au moins trois zones pour cette mission.");
  const form = $("#missionForm");
  form.reset();
  refreshMissionZones();
  $("#missionModal")._captureOpeningValues();
  $("#missionModal").showModal();
});
$("#missionForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("missions")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const activeParcel = state.parcels.find(parcel => parcel.name === new FormData(form).get("parcel") && parcel.status === "Active");
  const zones = new FormData(form).getAll("zones").map(String);
  if (!activeParcel) return notify("Choisissez une parcelle active.");
  if (zones.length < 3) return notify("Une mission doit contenir au moins trois zones valides (SQ05).");

  if (DATA_CONFIG.DATA_MODE === "api") {
    try {
      const created = await dataGateway.createMission({ parcel: activeParcel.name, zones });
      state.missions.unshift(created);
      notify("Mission planifiée avec succès sur le serveur pour ROBO-01.");
    } catch (error) {
      return notify(`Planification impossible : ${error.message}`);
    }
  } else {
    state.missions.unshift({ reference: `MIS-${String(state.nextMission++).padStart(3, "0")}`, parcel: activeParcel.name, robot: ROBOT_ID, zones, date: new Date().toLocaleDateString("fr-FR"), status: "Planifiée" });
    notify("Mission enregistrée localement.");
  }
  persistState(); renderMissions(); updateDashboard(); form.reset(); $("#missionModal").close();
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
  const data = new FormData(form); const volumeValue = String(data.get("volume")).trim();
  const intervention = {
    zone: String(data.get("zone")).trim(),
    operator: state.user?.nom || "Opérateur 01",
    durationMinutes: Number(data.get("duration")),
    volumeLitres: volumeValue ? Number(volumeValue) : null,
    status: "Enregistrée"
  };
  if (!intervention.zone || !Number.isFinite(intervention.durationMinutes) || intervention.durationMinutes <= 0 || (volumeValue && (!Number.isFinite(intervention.volumeLitres) || intervention.volumeLitres < 0))) return notify("Vérifiez la durée et le volume.");

  if (DATA_CONFIG.DATA_MODE === "api") {
    try {
      const saved = await dataGateway.createIntervention(intervention);
      state.interventions.unshift(saved);
      notify("Intervention d'irrigation enregistrée sur le serveur.");
    } catch (error) { return notify(`Enregistrement impossible : ${error.message}`); }
  } else {
    state.interventions.unshift({ reference: `INT-${String(state.nextIntervention++).padStart(3, "0")}`, zone: intervention.zone, operator: intervention.operator, duration: `${intervention.durationMinutes} min`, volume: intervention.volumeLitres === null ? "Non renseigné" : `${intervention.volumeLitres} L`, status: intervention.status });
    notify("Intervention enregistrée localement.");
  }
  persistState(); renderInterventions(); updateDashboard(); form.reset(); $("#interventionModal").close();
});

// Zones agricoles : Création connectée à POST /api/zones (SQ06)
$("#addZoneBtn").addEventListener("click", () => {
  refreshZoneParcelOptions();
  if (!$("#zoneParcelSelect").options.length) return notify("Ajoutez d'abord une parcelle active.");
  const form = $("#zoneForm"); form.reset(); refreshZoneParcelOptions();
  $("#zoneModal")._captureOpeningValues(); $("#zoneModal").showModal();
});
$("#zoneForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("zones")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form); const parcel = state.parcels.find(item => item.code === data.get("parcelCode") && item.status === "Active");
  const name = String(data.get("name")).trim();
  if (!parcel || !name) return notify("Choisissez une parcelle active et indiquez le nom de la zone.");
  if (state.zones.some(zone => zone.parcelCode === parcel.code && zone.name.toLocaleLowerCase("fr") === name.toLocaleLowerCase("fr"))) return notify("Cette zone existe déjà dans cette parcelle.");

  if (DATA_CONFIG.DATA_MODE === "api") {
    try {
      const created = await dataGateway.createZone({ parcelCode: parcel.code, name });
      state.zones.push(created);
      parcel.zones = state.zones.filter(zone => zone.parcelCode === parcel.code).length;
      notify("Zone créée et rattachée avec succès sur le serveur.");
    } catch (error) {
      return notify(`Création impossible : ${error.message}`);
    }
  } else {
    state.zones.push({ code: `ZON-${String(state.nextZone++).padStart(3, "0")}`, name, parcelCode: parcel.code, status: "Active" });
    parcel.zones = state.zones.filter(zone => zone.parcelCode === parcel.code).length;
    notify("Zone enregistrée localement.");
  }
  persistState(); renderZones(); renderParcels(); refreshMissionParcelOptions(); refreshInterventionZones();
  form.reset(); $("#zoneModal").close();
});

// Capteurs : inventaire
$("#addSensorBtn").addEventListener("click", () => {
  const form = $("#sensorForm"); form.reset(); $("#sensorModal")._captureOpeningValues(); $("#sensorModal").showModal();
});
$("#sensorForm").addEventListener("submit", async event => {
  event.preventDefault(); if (!canAccess("sensors")) return notify("Action non autorisée.");
  const form = event.currentTarget; if (!form.reportValidity()) return;
  const data = new FormData(form); const id = String(data.get("hardwareId")).trim().toUpperCase();
  if (state.sensors.some(sensor => sensor.id.toUpperCase() === id)) return notify("Cet identifiant de capteur existe déjà.");
  const type = String(data.get("type"));
  try {
    const saved = await dataGateway.createSensor({ id, type });
    state.sensors.push(saved);
    notify("Capteur enregistré auprès du serveur et ajouté à l'inventaire.");
  } catch (err) {
    state.sensors.push({ id, type, robot: ROBOT_ID, status: "À connecter", lastSignal: "Non disponible" });
    notify(`Capteur ajouté localement (échec serveur : ${err.message}).`);
  }
  persistState(); renderSensors(); form.reset(); $("#sensorModal").close();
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
    notify("Compte utilisateur créé avec succès sur le backend.");
    if (res.utilisateur) state.users.push(res.utilisateur);
    renderUsers();
    form.reset();
    $("#userModal")?.close();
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

// Connexion sécurisée avec JWT et Backend Axum
const loginDialog = $("#loginDialog");
const loginForm = $("#loginForm");

loginForm.addEventListener("submit", async event => {
  event.preventDefault();
  if (!loginForm.reportValidity()) return;
  const data = new FormData(loginForm);
  const username = String(data.get("username")).trim();
  const password = String(data.get("password"));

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

    state.role = role;
    state.user = { nom: authResult.nom || username, identifiant: authResult.identifiantConnexion };
    renderCurrentUser();
    refreshRoleAccess();
    loginForm.dataset.submitting = "1";
    loginDialog.close();
    showPage("dashboard");
    notify(`Bienvenue ${authResult.nom || username} (${role}). Connecté à l'API.`);
    await loadApiData();
  } catch (error) {
    notify(`Échec d'authentification : ${error.message}`);
  }
});

loginDialog.addEventListener("cancel", event => event.preventDefault());
loginDialog.addEventListener("close", () => {
  if (!getAuthToken() && !sessionStorage.getItem("roboagri_demo_session") && !loginForm.dataset.submitting) {
    loginDialog.showModal();
  }
});

function clearSessionState() {
  state.parcels = [];
  state.zones = [];
  state.missions = [];
  state.interventions = [];
  state.measurements = [];
  state.incidents = [];
  state.sensors = [];
  state.users = [];
  state.user = null;
  renderParcels();
  renderZones();
  renderMissions();
  renderInterventions();
  renderMeasurements();
  renderIncidents();
  renderSensors();
  renderUsers();
  updateDashboard();
  renderCurrentUser();
}

$("#logoutBtn").addEventListener("click", () => {
  clearAuthSession();
  clearSessionState();
  delete loginForm.dataset.submitting;
  loginForm.reset();
  loginDialog.showModal();
  notify("Vous avez été déconnecté.");
});

// Démarrage de l'application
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
    }
  } catch (e) { console.warn(e); }
  loadApiData();
} else {
  loginDialog.showModal();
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
