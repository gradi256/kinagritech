// Modales génériques : information, saisie de texte (commentaire, motif, résolution), confirmation,
// et annulation sécurisée des modales de formulaire propres à chaque page.
import { $, $$, el } from "./dom.js?v=20261113-1";

const entete = (kicker, titre, idTitre, attributFermer) => el("div", { className: "modal-heading" },
  el("div", {}, el("p", { className: "section-kicker" }, kicker), el("h2", { id: idTitre }, titre)),
  el("button", { className: "modal-close", type: "button", ...attributFermer, "aria-label": "Fermer" }, "×"));

// Fenêtre d'information (même structure que l'ancien #genericModal).
function fenetreInformation() {
  let dialog = $("#genericModal");
  if (dialog) return dialog;
  const fermer = el("button", { className: "modal-close", value: "cancel", "aria-label": "Fermer" }, "×");
  dialog = el("dialog", { className: "modal", id: "genericModal" },
    el("form", { method: "dialog" },
      el("div", { className: "modal-heading" },
        el("div", {}, el("p", { className: "section-kicker" }, "ROBOAGRI-KIN"), el("h2", { id: "genericModalTitle" }, "Information")),
        fermer),
      el("p", { id: "genericModalText", className: "modal-message" }),
      el("div", { className: "modal-actions" }, el("button", { className: "button button-primary", value: "cancel" }, "Fermer"))));
  document.body.append(dialog);
  return dialog;
}

export function openInformation(title, message) {
  const dialog = fenetreInformation();
  $("#genericModalTitle").textContent = title;
  $("#genericModalText").textContent = message;
  dialog.showModal();
}

// Fenêtre de saisie de texte (même structure que l'ancien #textPromptModal).
function fenetreSaisie() {
  let dialog = $("#textPromptModal");
  if (dialog) return dialog;
  dialog = el("dialog", { className: "modal", id: "textPromptModal" },
    el("form", { id: "textPromptForm", noValidate: true },
      entete("CONFIRMATION", "Confirmation", "textPromptTitle", { "data-text-cancel": true }),
      el("p", { id: "textPromptMessage", className: "modal-message" }),
      el("label", {}, el("span", { id: "textPromptLabel" }, "Texte"), el("textarea", { name: "text", id: "textPromptInput", rows: 3, maxLength: 500 })),
      el("div", { className: "modal-actions" },
        el("button", { className: "button button-secondary", type: "button", "data-text-cancel": true }, "Annuler"),
        el("button", { className: "button button-primary", type: "submit", id: "textPromptConfirm" }, "Confirmer"))));
  document.body.append(dialog);
  return dialog;
}

// Saisie de texte avec confirmation explicite ; résout null en cas d'annulation.
export function askText({ title, message, label, required, confirmLabel }) {
  return new Promise(resolve => {
    const dialog = fenetreSaisie(); const form = $("#textPromptForm"); const input = $("#textPromptInput");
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

// Confirmation d'une action sensible (boîte de confirmation du navigateur, comme auparavant).
export const confirmer = message => window.confirm(message);

// Fenêtre de confirmation de l'application (déconnexion, suppression) : Annuler / action.
function fenetreConfirmation() {
  let dialog = $("#confirmModal");
  if (dialog) return dialog;
  dialog = el("dialog", { className: "modal", id: "confirmModal", "aria-labelledby": "confirmModalTitle" },
    el("form", { id: "confirmForm", method: "dialog" },
      entete("CONFIRMATION", "Confirmation", "confirmModalTitle", { value: "cancel" }),
      el("p", { id: "confirmModalText", className: "modal-message" }),
      el("div", { className: "modal-actions" },
        el("button", { className: "button button-secondary", value: "cancel", id: "confirmModalCancel" }, "Annuler"),
        el("button", { className: "button button-primary", value: "confirm", id: "confirmModalOk" }, "Confirmer"))));
  document.body.append(dialog);
  return dialog;
}

// Confirmation par modale ; résout true seulement si l'utilisateur choisit l'action.
// Échap, « Annuler » ou × : false. Le focus initial est sur « Annuler ».
export function confirmerAction({ titre, message, libelleConfirmer = "Confirmer", danger = false }) {
  return new Promise(resolve => {
    const dialog = fenetreConfirmation();
    $("#confirmModalTitle").textContent = titre;
    $("#confirmModalText").textContent = message;
    const ok = $("#confirmModalOk");
    ok.textContent = libelleConfirmer;
    ok.classList.toggle("button-danger", danger);
    dialog.returnValue = "";
    dialog.addEventListener("close", () => resolve(dialog.returnValue === "confirm"), { once: true });
    dialog.showModal();
    $("#confirmModalCancel").focus();
  });
}

// Annulation sécurisée d'une modale de formulaire : confirmation si des valeurs ont été saisies.
// Retourne la fonction qui mémorise les valeurs à l'ouverture.
export function annulationSecurisee(dialogSelector, formSelector, operation, openerSelector) {
  const dialog = $(dialogSelector);
  const form = $(formSelector);
  if (!dialog || !form) return () => {};
  const readForm = () => [...form.elements]
    .filter(element => element.name && !element.disabled)
    .map(element => [element.name, element.type === "checkbox" ? element.checked : element.value]);
  const captureBaseline = () => { form.dataset.openingValues = JSON.stringify(readForm()); };
  const cancelSafely = event => {
    if (event) event.preventDefault();
    const openingValues = form.dataset.openingValues || JSON.stringify(readForm());
    const changed = JSON.stringify(readForm()) !== openingValues;
    if (changed && !confirmer(`Voulez-vous vraiment annuler ${operation} ? Les informations saisies seront perdues.`)) return;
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
  return captureBaseline;
}
