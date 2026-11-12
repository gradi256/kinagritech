// Page Utilisateurs (administrateur) : comptes, création, activation/désactivation, demandes de compte.
import { ROLES, currentUserIdFromToken, exigerSession } from "../noyau/session.js?v=20261113-1";
import { construireGabarit, majPastille, terminerChargement } from "../noyau/gabarit.js?v=20261113-1";
import { $, actionButton, activerAffichageMotsDePasse, cell, emptyRow, notify, statusBadge } from "../noyau/dom.js?v=20261113-1";
import { annulationSecurisee, askText, confirmer, openInformation } from "../noyau/dialogues.js?v=20261113-1";
import { formatDateTime } from "../noyau/dates.js?v=20261113-1";
import { createUser, decideAccountRequest, listAccountRequests, listUsers, setUserStatus } from "../services/authentification.js?v=20261113-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: [ROLES.ADMIN] });

const state = { users: [], accountRequests: [] };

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
      if (!confirmer(question)) return;
      try { await setUserStatus(u.id, nextActif); }
      catch (error) { return notify(`Action refusée par le serveur : ${error.message}`); }
      notify(`Compte ${u.identifiantConnexion} ${nextActif ? "réactivé" : "désactivé"}.`);
      await reloadUsers();
    }));
    row.append(actions);
    body.append(row);
  });
}

// Demandes de compte : en attente (Approuver / Rejeter) et historique traité ; pastille du menu.
function renderAccountRequests() {
  const pendingBody = $("#pendingRequestsRows"); const processedBody = $("#processedRequestsRows");
  const pending = state.accountRequests.filter(d => d.statut === "en_attente");
  const processed = state.accountRequests.filter(d => d.statut !== "en_attente");
  majPastille(state.accountRequests);
  if (pendingBody) {
    pendingBody.replaceChildren();
    if (!pending.length) emptyRow(pendingBody, 5, "Aucune demande de compte en attente.");
    pending.forEach(d => {
      const row = document.createElement("tr");
      [d.nom, d.identifiantConnexion, d.motif || "—", formatDateTime(d.creeLe)].forEach(value => row.append(cell(value)));
      const actions = document.createElement("td");
      actions.append(actionButton("Approuver", "table-action", async () => {
        if (!confirmer(`Approuver la demande de « ${d.identifiantConnexion} » ? Un compte gestionnaire actif sera créé.`)) return;
        try { await decideAccountRequest(d.id, "approuvee"); }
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
        try { await decideAccountRequest(d.id, "rejetee", motif); }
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

async function reloadUsers() {
  try { state.users = await listUsers() || []; }
  catch (error) { notify(`Rechargement des utilisateurs impossible : ${error.message}`); }
  renderUsers();
}

async function reloadAccountRequests() {
  try { state.accountRequests = await listAccountRequests() || []; }
  catch (error) { if (error.status !== 401) notify(`Chargement des demandes de compte impossible : ${error.message}`); }
  renderAccountRequests();
}

function brancherEcouteurs() {
  const captureUtilisateur = annulationSecurisee("#userModal", "#userForm", "l'ajout de l'utilisateur", "#addUserBtn");
  $("#addUserBtn")?.addEventListener("click", () => {
    const form = $("#userForm");
    if (form && $("#userModal")) {
      form.reset();
      captureUtilisateur();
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
      const res = await createUser(newUser);
      notify(`Compte ${res?.utilisateur?.identifiantConnexion || newUser.identifiantConnexion} créé sur le serveur.`);
      form.reset();
      $("#userModal")?.close();
      await reloadUsers();
    } catch (error) {
      notify(`Création utilisateur impossible : ${error.message}`);
    }
  });
}

async function charger() {
  await Promise.all([reloadUsers(), reloadAccountRequests()]);
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  activerAffichageMotsDePasse($("#userForm"));
  renderUsers();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
