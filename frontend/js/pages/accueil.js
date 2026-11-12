// Page d'accueil publique : présentation, connexion et demande de compte (aucune donnée protégée).
// Avec une session valide, redirection vers le tableau de bord.
import { URL_TABLEAU_DE_BORD, lireMessageTransmis, sessionValide, setAuthSession, transmettreMessage } from "../noyau/session.js?v=20261113-1";
import { appliquerPreferences } from "../noyau/gabarit.js?v=20261113-1";
import { $, $$, activerAffichageMotsDePasse, notify } from "../noyau/dom.js?v=20261113-1";
import { login, requestAccount } from "../services/authentification.js?v=20261113-1";
import { etatService } from "../services/supervision.js?v=20261113-1";

const landing = $("#accueil");
const loginForm = $("#loginForm");
const requestForm = $("#accountRequestForm");

function setLoginMessage(message) {
  const element = $("#loginMessage"); if (!element) return;
  element.textContent = message; element.hidden = !message;
}

function setRequestFeedback(error, success) {
  const errEl = $("#requestMessage"); const okEl = $("#requestSuccess");
  if (errEl) { errEl.textContent = error || ""; errEl.hidden = !error; }
  if (okEl) { okEl.textContent = success || ""; okEl.hidden = !success; }
}

// mode : "login", "request" ou null (présentation seule) ; message : affiché dans le formulaire de connexion.
function showLanding(mode = null, message = "") {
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

// État du service (route publique GET /api/health, aucune donnée protégée).
async function checkServiceHealth() {
  const element = $("#landingHealth"); if (!element) return;
  try {
    const ok = await etatService();
    element.textContent = ok ? "État du service : en ligne" : "État du service : indisponible";
    element.classList.toggle("is-ok", ok); element.classList.toggle("is-down", !ok);
  } catch {
    element.textContent = "État du service : injoignable";
    element.classList.remove("is-ok"); element.classList.add("is-down");
  }
}

function brancherEcouteurs() {
  $("#showLoginBtn").addEventListener("click", () => showLanding("login"));
  $("#showRequestBtn").addEventListener("click", () => { setRequestFeedback("", ""); showLanding("request"); });
  $$("[data-landing]").forEach(button => button.addEventListener("click", () => {
    if (button.dataset.landing === "request") setRequestFeedback("", "");
    showLanding(button.dataset.landing);
  }));

  loginForm.addEventListener("submit", async event => {
    event.preventDefault();
    if (!loginForm.reportValidity()) return;
    const data = new FormData(loginForm);
    const username = String(data.get("username")).trim();
    const password = String(data.get("password"));

    setLoginMessage("");
    try {
      const authResult = await login(username, password);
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
      loginForm.reset();
      transmettreMessage("bienvenue", `Bienvenue ${authResult.nom || username} (${role}). Connecté à l'API.`);
      window.location.assign(URL_TABLEAU_DE_BORD);
    } catch (error) {
      // 401 du login : message neutre du serveur (identique pour un compte désactivé ou une demande non approuvée).
      const message = error.status === 401 ? (error.message || "Identifiants incorrects.") : error.message;
      setLoginMessage(`Échec d'authentification : ${message}`);
    }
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
      await requestAccount({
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
}

// Démarrage : session valide → tableau de bord ; sinon accueil, avec le message transmis éventuel
// (déconnexion, session expirée : formulaire de connexion ouvert).
if (sessionValide()) {
  window.location.replace(URL_TABLEAU_DE_BORD);
} else {
  appliquerPreferences();
  activerAffichageMotsDePasse();
  brancherEcouteurs();
  delete document.body.dataset.garde;
  const message = lireMessageTransmis();
  if (message?.type === "expiree") showLanding("login", message.texte);
  else {
    showLanding();
    if (message?.texte) notify(message.texte);
  }
}
