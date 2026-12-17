// Gabarit commun des pages internes : barre latérale (menu filtré selon le rôle, pastille des demandes
// de compte), barre haute (fil d'Ariane, utilisateur, rôle, Déconnexion confirmée) et pied de page.
// Le menu n'est écrit qu'ici. Chaque page contient seulement <div id="gabarit"></div> et son <main>.
import { $, $$, el, notify } from "./dom.js?v=20261217-1";
import { ROLES, TOUS_LES_ROLES, deconnexion, getAuthToken, lireMessageTransmis } from "./session.js?v=20261217-1";
import { confirmerAction } from "./dialogues.js?v=20261217-1";
import { listAccountRequests } from "../services/authentification.js?v=20261217-1";

// Entrées du menu, dans l'ordre d'affichage. `fichier` est relatif au dossier pages/.
export const PAGES = [
  // Espace administrateur = configuration ; espace gestionnaire = exploitation au quotidien.
  { page: "tableau-de-bord", titre: "Tableau de bord", roles: TOUS_LES_ROLES },
  { page: "utilisateurs", titre: "Utilisateurs", roles: [ROLES.ADMIN], pastille: true },
  { page: "parcelles", titre: "Parcelles et cultures", roles: [ROLES.ADMIN] },
  { page: "zones", titre: "Zones agricoles", roles: [ROLES.ADMIN] },
  { page: "capteurs", titre: "Capteurs", roles: [ROLES.ADMIN] },
  { page: "etalonnage", titre: "Étalonnage et seuils", roles: [ROLES.ADMIN] },
  { page: "missions", titre: "Missions", roles: [ROLES.GESTIONNAIRE] },
  { page: "mesures", titre: "Mesures et recommandations", roles: [ROLES.GESTIONNAIRE] },
  { page: "interventions", titre: "Irrigation et interventions", roles: [ROLES.GESTIONNAIRE] },
  { page: "incidents", titre: "Incidents", roles: [ROLES.GESTIONNAIRE] },
  { page: "robots", titre: "Robots et pilotage", roles: TOUS_LES_ROLES },
  { page: "rapports", titre: "Rapports et statistiques", roles: TOUS_LES_ROLES },
  { separateur: true },
  { page: "parametres", titre: "Paramètres", roles: [ROLES.ADMIN] }
];

const PREFERENCES_KEY = "roboagri_kin_preferences";

export function lirePreferences() {
  try { return JSON.parse(localStorage.getItem(PREFERENCES_KEY) || "{}"); }
  catch { return {}; }
}

export function enregistrerPreferences(prefs) {
  localStorage.setItem(PREFERENCES_KEY, JSON.stringify(prefs));
}

// Préférences locales : nom de l'application, établissement, tableaux compacts (toutes les pages).
export function appliquerPreferences() {
  const prefs = lirePreferences();
  document.body.classList.toggle("compact-tables", Boolean(prefs.compact));
  if (prefs.appName) {
    $$(".app-name, .login-brand strong").forEach(element => { element.textContent = prefs.appName; });
    const titrePage = PAGES.find(p => p.page === document.body.dataset.page)?.titre;
    document.title = titrePage ? `${titrePage} · ${prefs.appName} | UCC` : `${prefs.appName} | UCC`;
  }
  if (prefs.institution) $$(".institution-name, .login-brand small").forEach(element => { element.textContent = prefs.institution; });
}

function barreLaterale(pageCourante, role) {
  const lienMarque = el("a", { className: "brand", href: getAuthToken() ? "tableau-de-bord.html" : "../index.html", "aria-label": "ROBOAGRI-KIN accueil" },
    el("img", { className: "brand-logo", src: "../assets/agri-kin.jpeg", alt: "Logo KIN AGRI TECH" }),
    el("span", { className: "brand-copy" }, el("strong", { className: "app-name" }, "ROBOAGRI-KIN"), el("small", {}, "UCC · Gestion agricole")));
  const navigation = el("nav", { className: "navigation", id: "navigation", "aria-label": "Navigation principale" });
  PAGES.forEach(entree => {
    if (entree.separateur) return navigation.append(el("div", { className: "nav-separator" }));
    if (!entree.roles.includes(role)) return;
    const lien = el("a", { className: "nav-link", href: `${entree.page}.html` }, entree.pastille ? `${entree.titre} ` : entree.titre);
    if (entree.pastille) lien.append(el("span", { className: "nav-badge", id: "requestBadge", hidden: true, "aria-label": "Demandes de compte en attente" }));
    if (entree.page === pageCourante) { lien.classList.add("active"); lien.setAttribute("aria-current", "page"); }
    navigation.append(lien);
  });
  const pied = el("div", { className: "sidebar-footer" }, el("span", { className: "footer-line" }), el("strong", {}, "UCC"),
    el("small", {}, el("span", { className: "institution-name" }, "Université Catholique du Congo"), el("br"), "Interface frontend · 2026"));
  return el("aside", { className: "sidebar", id: "sidebar" }, lienMarque, el("div", { className: "nav-caption" }, role === ROLES.ADMIN ? "ESPACE ADMINISTRATEUR" : "ESPACE GESTIONNAIRE"), navigation, pied);
}

function barreHaute(titre, session) {
  const nom = session.utilisateur?.nom || "—";
  const menuToggle = el("button", { className: "menu-toggle", id: "menuToggle", "aria-label": "Ouvrir le menu" }, "☰");
  const logout = el("button", { className: "logout-button", id: "logoutBtn", type: "button" }, "⏻ Déconnexion");
  menuToggle.addEventListener("click", () => $("#sidebar").classList.toggle("open"));
  // Déconnexion volontaire : confirmation (la déconnexion forcée sur 401 n'en demande pas).
  logout.addEventListener("click", async () => {
    const confirme = await confirmerAction({
      titre: "Déconnexion", message: "Voulez-vous vraiment vous déconnecter ?", libelleConfirmer: "Se déconnecter"
    });
    if (confirme) deconnexion();
  });
  return el("header", { className: "topbar" },
    el("div", { className: "topbar-left" }, menuToggle,
      el("div", {}, el("span", { className: "eyebrow" }, session.role === ROLES.ADMIN ? "ROBOAGRI-KIN / ADMINISTRATION" : "ROBOAGRI-KIN / EXPLOITATION"), el("div", { className: "breadcrumb", id: "breadcrumb" }, titre))),
    el("div", { className: "topbar-right" },
      el("div", { className: "current-user", id: "currentUserLabel" }, el("strong", { id: "currentUserName" }, nom), el("small", { id: "currentUserRole" }, session.role || "—")),
      logout,
      el("span", { className: "user-avatar", "aria-hidden": "true", id: "currentUserAvatar" }, nom.trim().charAt(0).toUpperCase() || "U")));
}

// Pastille du menu : nombre de demandes de compte en attente (administrateur uniquement).
export function majPastille(demandes) {
  const badge = $("#requestBadge"); if (!badge) return;
  const enAttente = demandes.filter(d => d.statut === "en_attente").length;
  badge.textContent = String(enAttente);
  badge.hidden = enAttente === 0;
}

let messageEnAttente = null;

// Construit le gabarit autour du <main> de la page, puis rend la page visible.
export function construireGabarit(session) {
  const pageCourante = document.body.dataset.page;
  const titre = PAGES.find(p => p.page === pageCourante)?.titre || "";
  $("#gabarit").replaceChildren(barreLaterale(pageCourante, session.role));
  const main = $("main");
  main.prepend(barreHaute(titre, session));
  main.append(el("footer", { className: "main-footer" }, el("span", {}, "ROBOAGRI-KIN · UCC"), el("span", { id: "footerConnectionStatus" }, "Connecté au backend Axum (Mode API)")));
  // Contrôles réservés à certains rôles (attribut data-roles="Administrateur,Gestionnaire").
  $$("main [data-roles]").forEach(control => {
    control.hidden = !control.dataset.roles.split(",").map(role => role.trim()).includes(session.role);
  });
  appliquerPreferences();
  delete document.body.dataset.garde;

  const message = lireMessageTransmis();
  if (message?.type === "bienvenue") notify(message.texte);
  else if (message?.texte) messageEnAttente = message.texte;

  // La page Utilisateurs charge elle-même les demandes et met la pastille à jour.
  if (session.role === ROLES.ADMIN && pageCourante !== "utilisateurs") {
    listAccountRequests().then(demandes => majPastille(demandes || [])).catch(error => {
      if (error.status !== 401) notify(`Chargement des demandes de compte impossible : ${error.message}`);
    });
  }
}

// Fin du chargement des données de la page (même message qu'auparavant), puis message transmis éventuel.
let premierChargement = true;
export function terminerChargement() {
  if (!getAuthToken() || !premierChargement) return;   // les actualisations automatiques restent silencieuses
  premierChargement = false;
  notify("Données synchronisées avec le serveur Axum.");
  if (messageEnAttente) { notify(messageEnAttente); messageEnAttente = null; }
}
