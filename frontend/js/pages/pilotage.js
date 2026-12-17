// Pilotage direct du robot (ESP32) depuis le navigateur : déplacement, bras, humidité du sol.
// Les ordres sont de simples requêtes GET vers http://<ip-esp32>/cmd, /bras, /reglage, /etat, /envoyer.
import { $, notify } from "../noyau/dom.js?v=20261113-1";

const CLE_IP = "agrikin.esp32.ip";
const PERIODE_ORDRE_MS = 200;   // l'ESP32 s'arrête seul au-delà de 700 ms sans ordre

let base = "";
let connecte = false;
let direction = "stop";
let minuterie = null;
const dirBras = [0, 0, 0];
let minuterieBras = null;
let pollEtat = null;

const url = (chemin, params = {}) => {
  const q = new URLSearchParams(params).toString();
  return `${base}${chemin}${q ? `?${q}` : ""}`;
};

async function appeler(chemin, params) {
  const ctrl = new AbortController();
  const t = setTimeout(() => ctrl.abort(), 2500);
  try {
    const rep = await fetch(url(chemin, params), { cache: "no-store", signal: ctrl.signal });
    if (!rep.ok) throw new Error(`HTTP ${rep.status}`);
    return await rep.json();
  } finally { clearTimeout(t); }
}

function etatConnexion(ok, texte) {
  connecte = ok;
  const tag = $("#pilotState"); if (tag) tag.textContent = texte;
  document.querySelector(".pilot-grid")?.classList.toggle("off", !ok);
}

function afficherEtat(j) {
  if (!j) return;
  $("#pilotHum").textContent = j.humidite;
  $("#pilotRaw").textContent = j.valeurBrute;
  $("#pilotSoilState").textContent = j.humidite < 30 ? "Sol sec" : j.humidite >= 60 ? "Sol humide" : "Humidité modérée";
  [1, 2, 3].forEach(i => { if (j[`a${i}`] !== undefined) $(`#pilotA${i}`).textContent = j[`a${i}`]; });
  if (j.envoi) $("#pilotSendState").textContent = j.envoi;
  etatConnexion(true, `Connecté · ${j.mouvement} · WiFi maison ${j.wifiMaison ? "OK" : "non connecté"}`);
}

async function rafraichir() {
  try { afficherEtat(await appeler("/etat")); }
  catch { etatConnexion(false, "Pas de réponse du robot"); }
}

async function connecter() {
  const ip = $("#pilotIp").value.trim().replace(/^https?:\/\//, "").replace(/\/+$/, "");
  if (!/^[a-zA-Z0-9.\-]+(:\d+)?$/.test(ip)) { notify("Adresse IP invalide."); return; }
  base = `http://${ip}`;
  etatConnexion(false, "Connexion…");
  try {
    const j = await appeler("/etat");
    localStorage.setItem(CLE_IP, ip);
    afficherEtat(j);
    $("#pilotSpeed").value = j.vitesse || 180; $("#pilotSpeedV").textContent = $("#pilotSpeed").value;
    $("#pilotBal").value = j.equilibre || 0; $("#pilotBalV").textContent = $("#pilotBal").value;
    $("#pilotArm").value = j.vb || 90; $("#pilotArmV").textContent = $("#pilotArm").value;
    clearInterval(pollEtat); pollEtat = setInterval(rafraichir, 1000);
  } catch {
    etatConnexion(false, "Robot injoignable");
    notify(location.protocol === "https:"
      ? "Le navigateur bloque l'accès au robot depuis une page https. Ouvrez l'application en http://."
      : "Robot injoignable : vérifiez l'IP et que vous êtes sur le même WiFi.");
  }
}

// ---- Déplacement ----
async function envoyerOrdre() {
  if (!connecte) return;
  try { afficherEtat(await appeler("/cmd", { d: direction, v: $("#pilotSpeed").value })); }
  catch { etatConnexion(false, "Pas de réponse du robot"); }
}
function demarrer(d) {
  if (direction === d) return;
  direction = d; envoyerOrdre();
  clearInterval(minuterie); minuterie = null;
  if (d !== "stop") minuterie = setInterval(envoyerOrdre, PERIODE_ORDRE_MS);
}
function stopper() {
  clearInterval(minuterie); minuterie = null;
  direction = "stop"; envoyerOrdre();
  document.querySelectorAll(".pilot-pad button.on").forEach(b => b.classList.remove("on"));
}

// ---- Bras ----
async function envoyerBras(extra = {}) {
  if (!connecte) return;
  try { afficherEtat(await appeler("/bras", { d1: dirBras[0], d2: dirBras[1], d3: dirBras[2], vb: $("#pilotArm").value, ...extra })); }
  catch { etatConnexion(false, "Pas de réponse du robot"); }
}
function majMinuterieBras() {
  const actif = dirBras.some(d => d !== 0);
  if (actif && !minuterieBras) minuterieBras = setInterval(() => envoyerBras(), 150);
  if (!actif && minuterieBras) { clearInterval(minuterieBras); minuterieBras = null; }
}
function mouvementBras(i, d) {
  if (dirBras[i] === d) return;
  dirBras[i] = d; majMinuterieBras(); envoyerBras();
}
function stopBras() {
  if (dirBras.some(d => d !== 0)) {
    dirBras.fill(0); majMinuterieBras(); envoyerBras();
    document.querySelectorAll(".pilot-servo button.on").forEach(b => b.classList.remove("on"));
  }
}

function maintenir(bouton, debut, fin) {
  bouton.addEventListener("pointerdown", e => { e.preventDefault(); bouton.classList.add("on"); debut(); });
  ["pointerup", "pointerleave", "pointercancel"].forEach(t => bouton.addEventListener(t, () => {
    if (bouton.classList.contains("on")) { bouton.classList.remove("on"); fin(); }
  }));
}

export function initPilotage() {
  if (!$("#pilotage")) return;
  const ipSauvee = localStorage.getItem(CLE_IP);
  if (ipSauvee) $("#pilotIp").value = ipSauvee;
  etatConnexion(false, "Non connecté");

  $("#pilotConnect").addEventListener("click", connecter);
  $("#pilotIp").addEventListener("keydown", e => { if (e.key === "Enter") connecter(); });

  document.querySelectorAll(".pilot-pad button").forEach(b => maintenir(b, () => demarrer(b.dataset.d), stopper));
  document.querySelectorAll(".pilot-servo button").forEach(b => {
    const i = Number(b.dataset.s) - 1, d = Number(b.dataset.sens);
    maintenir(b, () => mouvementBras(i, d), () => mouvementBras(i, 0));
  });

  const touches = { ArrowUp: "avancer", ArrowDown: "reculer", ArrowLeft: "gauche", ArrowRight: "droite" };
  const saisie = e => ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName) && e.target.type !== "range";
  document.addEventListener("keydown", e => {
    if (!connecte || saisie(e)) return;
    if (touches[e.key]) { e.preventDefault(); demarrer(touches[e.key]); }
    if (e.key === " ") { e.preventDefault(); stopper(); }
  });
  document.addEventListener("keyup", e => { if (touches[e.key] && touches[e.key] === direction) stopper(); });

  $("#pilotSpeed").addEventListener("input", e => { $("#pilotSpeedV").textContent = e.target.value; });
  $("#pilotSpeed").addEventListener("change", envoyerOrdre);
  $("#pilotBal").addEventListener("input", e => { $("#pilotBalV").textContent = e.target.value; });
  $("#pilotBal").addEventListener("change", async e => { try { await appeler("/reglage", { eq: e.target.value }); } catch { /* signalé par le rafraîchissement */ } });
  $("#pilotArm").addEventListener("input", e => { $("#pilotArmV").textContent = e.target.value; });
  $("#pilotArm").addEventListener("change", () => envoyerBras());
  $("#pilotCenter").addEventListener("click", () => { dirBras.fill(0); majMinuterieBras(); envoyerBras({ centre: 1 }); });

  $("#pilotSend").addEventListener("click", async () => {
    $("#pilotSendState").textContent = "Envoi en cours…";
    try { await appeler("/envoyer"); setTimeout(rafraichir, 1500); }
    catch { $("#pilotSendState").textContent = "Pas de réponse du robot."; }
  });

  // Sécurité : tout s'arrête si l'onglet perd le focus ou est masqué.
  const toutArreter = () => { stopper(); stopBras(); };
  window.addEventListener("blur", toutArreter);
  document.addEventListener("visibilitychange", () => { if (document.hidden) toutArreter(); });
  window.addEventListener("pagehide", toutArreter);

  if (ipSauvee) connecter();
}
