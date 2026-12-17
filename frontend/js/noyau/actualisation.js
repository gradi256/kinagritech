// Actualisation automatique d'une page : rappelle `charger` à intervalle régulier, sans recharger la page.
// - en pause quand l'onglet est masqué (reprise immédiate au retour) ;
// - jamais deux chargements en même temps ;
// - saute le tour si une fenêtre modale est ouverte ou si l'utilisateur saisit dans un champ,
//   pour ne pas perturber un formulaire en cours ;
// - réapplique les filtres de recherche après chaque rafraîchissement ;
// - silencieuse en cas d'erreur réseau (la page garde ses dernières données).
import { $$ } from "./dom.js?v=20261217-1";

export const PERIODE_ACTUALISATION_MS = 5000;

const saisieEnCours = () => {
  const actif = document.activeElement;
  return Boolean(actif && ["INPUT", "TEXTAREA", "SELECT"].includes(actif.tagName) && !actif.hasAttribute("data-search") && actif.type !== "range");
};

export function actualiserAuto(charger, periode = PERIODE_ACTUALISATION_MS) {
  let enCours = false;
  const tour = async () => {
    if (enCours || document.hidden || document.querySelector("dialog[open]") || saisieEnCours()) return;
    enCours = true;
    try {
      await charger();
      $$("[data-search]").forEach(champ => { if (champ.value) champ.dispatchEvent(new Event("input")); });
    } catch { /* silencieux : on réessaie au prochain tour */ }
    finally { enCours = false; }
  };
  const minuterie = setInterval(tour, periode);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) tour(); });
  return () => clearInterval(minuterie);
}
