// Page Paramètres (administrateur) : préférences locales de l'interface et état des services.
import { ROLES, exigerSession } from "../noyau/session.js?v=20261113-1";
import { appliquerPreferences, construireGabarit, enregistrerPreferences, lirePreferences, terminerChargement } from "../noyau/gabarit.js?v=20261113-1";
import { safe } from "../noyau/api.js?v=20261113-1";
import { $, notify } from "../noyau/dom.js?v=20261113-1";
import { listRobots } from "../services/missions.js?v=20261113-1";

// Garde d'accès avant tout rendu ; le démarrage est en fin de module.
const session = exigerSession({ roles: [ROLES.ADMIN] });

function loadPreferences() {
  const prefs = lirePreferences();
  if (prefs.appName) $("#settingAppName").value = prefs.appName;
  if (prefs.institution) $("#settingInstitution").value = prefs.institution;
  $("#settingCompact").checked = Boolean(prefs.compact);
}

function renderRobotsStatus(robots) {
  const settingsStatus = $("#settingsRobotsStatus"); if (!settingsStatus) return;
  if (!robots.length) { settingsStatus.textContent = "Aucun robot enregistré"; return; }
  const connectes = robots.filter(r => r.connecte).length;
  settingsStatus.textContent = `${robots.length} enregistré${robots.length > 1 ? "s" : ""} · ${connectes} connecté${connectes > 1 ? "s" : ""}`;
}

function brancherEcouteurs() {
  $("#saveSettingsBtn").addEventListener("click", () => {
    const prefs = { appName: $("#settingAppName").value.trim(), institution: $("#settingInstitution").value.trim(), compact: $("#settingCompact").checked };
    if (!prefs.appName || !prefs.institution) return notify("Renseignez le nom de l'application et l'établissement.");
    try {
      enregistrerPreferences(prefs);
      appliquerPreferences();
      notify("Préférences enregistrées.");
    } catch {
      notify("Impossible d'enregistrer les préférences.");
    }
  });
}

async function charger() {
  const robots = await safe(listRobots(), "robots");
  renderRobotsStatus(Array.isArray(robots) ? robots : []);
  terminerChargement();
}

if (session) {
  construireGabarit(session);
  loadPreferences();
  brancherEcouteurs();
  charger().catch(error => notify(`Synchronisation partielle : ${error.message}`));
}
