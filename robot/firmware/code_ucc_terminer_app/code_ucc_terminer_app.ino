// ============================================================================
// AGRIKIN - Robot agricole connecte + bras robotique 3 servos
// ESP32 DevKit V1 + L298N + capteur capacitif d'humidite du sol + 3 servos
// Commande Wi-Fi + plateforme Web + affichage des mesures du sol
//
// Wi-Fi : RoboAgri-Kin
// Mot de passe : RoboAgri123
// Adresse : http://192.168.4.1
//
// Capteur capacitif : VCC -> 3.3V, GND -> GND, AOUT -> GPIO 34
// Servos du bras : signal -> GPIO 13, 18, 19
//   ALIMENTATION DES SERVOS : 5V separee (pas depuis l'ESP32),
//   avec le GND commun relie au GND de l'ESP32.
// Compatible Arduino-ESP32 2.x et 3.x (aucune bibliotheque Servo requise).
// ============================================================================

#include <Arduino.h>
#include <WiFi.h>
#include <WebServer.h>
#include <Preferences.h>
#include <HTTPClient.h>
#include <WiFiClientSecure.h>
#include <ArduinoJson.h>   // bibliotheque ArduinoJson v7 (Gestionnaire de bibliotheques)
#include <time.h>

// ---------------------------------------------------------------------------
// 1. BRANCHEMENTS MOTEURS (conserves depuis le programme fourni)
// ---------------------------------------------------------------------------
// Canal A du L298N
const int PIN_IN1 = 26;
const int PIN_IN2 = 27;
const int PIN_ENA = 25;

// Canal B du L298N
const int PIN_IN3 = 32;
const int PIN_IN4 = 33;
const int PIN_ENB = 14;

// Reglages par defaut du sens des moteurs
const bool DEFAUT_INVERSER_GAUCHE = false;
const bool DEFAUT_INVERSER_DROIT  = true;
const bool DEFAUT_ECHANGER_COTES  = true;
const int VERSION_REGLAGES = 3;

bool inverserGauche = false;
bool inverserDroit  = false;
bool echangerCotes  = false;

// ---------------------------------------------------------------------------
// 2. CAPTEUR D'HUMIDITE DU SOL
// ---------------------------------------------------------------------------
// Utiliser un capteur capacitif analogique.
// AOUT du capteur -> GPIO 34 de l'ESP32.
const int PIN_HUMIDITE = 34;

// Valeurs de calibration initiales : A AJUSTER avec vos propres mesures.
// Relever valeurBrute dans le moniteur serie avec le capteur dans un sol sec,
// puis dans un sol bien humide. Remplacer les deux valeurs ci-dessous.
int SOL_SEC = 3000;
int SOL_HUMIDE = 1300;

int valeurBrute = 0;
int humiditeSol = 0;
unsigned long derniereLectureCapteur = 0;
const unsigned long INTERVALLE_CAPTEUR_MS = 500;

void lireHumiditeSol() {
  long somme = 0;

  for (int i = 0; i < 8; i++) {
    somme += analogRead(PIN_HUMIDITE);
  }

  valeurBrute = somme / 8;

  // Fonctionne si la valeur brute diminue lorsque le sol devient humide.
  // Si votre capteur donne le comportement inverse, inversez SOL_SEC
  // et SOL_HUMIDE ou adaptez la formule apres calibration.
  if (SOL_SEC != SOL_HUMIDE) {
    humiditeSol = map(valeurBrute, SOL_SEC, SOL_HUMIDE, 0, 100);
    humiditeSol = constrain(humiditeSol, 0, 100);
  } else {
    humiditeSol = 0;
  }
}

// ---------------------------------------------------------------------------
// 3. REGLAGES GENERAUX
// ---------------------------------------------------------------------------
const int PWM_FREQ = 1000;
const int PWM_RES = 8;
const int VITESSE_DEFAUT = 180;
const unsigned long DELAI_SECURITE_MS = 700;
const int VITESSE_VIRAGE = 255;
const unsigned long DUREE_ELAN_MS = 200;

const char* WIFI_NOM = "RoboAgri-Kin";
const char* WIFI_MOT_DE_PASSE = "RoboAgri123";

// ---------------------------------------------------------------------------
// 3 bis. LIAISON AVEC L'APPLICATION AGRIKIN (WiFi de la maison -> backend)
// ---------------------------------------------------------------------------
// L'ESP32 garde son reseau RoboAgri-Kin (commande du robot) ET rejoint aussi
// le WiFi du routeur pour envoyer les mesures au backend.
const char* ROUTEUR_SSID = "NOM_DU_WIFI_MAISON";        // A MODIFIER
const char* ROUTEUR_MDP  = "MOT_DE_PASSE_WIFI_MAISON";  // A MODIFIER

// IP locale du PC qui lance le backend (pas "localhost"), port 8080
// En ligne : "https://VOTRE-APP.onrender.com"  |  En local : "http://IP-DU-PC:8080"
const char* SERVEUR_URL = "http://192.168.1.50:8080";   // A MODIFIER
const char* ROBOT_KEY   = "roboagri_esp32_secret_key_k1n_2026"; // = ROBOT_SECRET_KEY
const int   ROBOT_ID    = 1;                            // robots.id en base
const char* CAPTEUR_CODE = "sonde_capacitive_1";        // = capteurs.code

struct Etape { int id; int zoneId; int ordre; };
Etape etapes[32];
int nbEtapes = 0;
int etapeIdx = 0;
int missionId = 0;
int sequenceMesure = 0;
String bootId;
String dernierEnvoi = "Aucun envoi";
bool envoiDemande = false;

WebServer server(80);
Preferences memoire;

String mouvement = "stop";
int vitesse = VITESSE_DEFAUT;
unsigned long dernierOrdre = 0;

int equilibre = 0;
bool elanEnCours = false;
unsigned long debutElan = 0;

// ---------------------------------------------------------------------------
// 4. PWM COMPATIBLE ESP32 CORE 2.x ET 3.x
// ---------------------------------------------------------------------------
#if defined(ESP_ARDUINO_VERSION_MAJOR) && ESP_ARDUINO_VERSION_MAJOR >= 3
void pwmAttacher(int broche, int canal) {
  (void)canal;
  ledcAttach(broche, PWM_FREQ, PWM_RES);
}
void pwmEcrire(int broche, int canal, int valeur) {
  (void)canal;
  ledcWrite(broche, valeur);
}
#else
void pwmAttacher(int broche, int canal) {
  ledcSetup(canal, PWM_FREQ, PWM_RES);
  ledcAttachPin(broche, canal);
}
void pwmEcrire(int broche, int canal, int valeur) {
  (void)broche;
  ledcWrite(canal, valeur);
}
#endif

const int CANAL_ENA = 0;
const int CANAL_ENB = 1;

// ---------------------------------------------------------------------------
// 5. COMMANDE DES MOTEURS
// ---------------------------------------------------------------------------
void piloterCote(int pinA, int pinB, int pinEn, int canal,
                 bool inverser, int v) {
  v = constrain(v, -255, 255);
  if (inverser) v = -v;

  if (v > 0) {
    digitalWrite(pinA, HIGH);
    digitalWrite(pinB, LOW);
  } else if (v < 0) {
    digitalWrite(pinA, LOW);
    digitalWrite(pinB, HIGH);
  } else {
    digitalWrite(pinA, LOW);
    digitalWrite(pinB, LOW);
  }

  pwmEcrire(pinEn, canal, abs(v));
}

void canalA(int v, bool inv) {
  piloterCote(PIN_IN1, PIN_IN2, PIN_ENA, CANAL_ENA, inv, v);
}

void canalB(int v, bool inv) {
  piloterCote(PIN_IN3, PIN_IN4, PIN_ENB, CANAL_ENB, inv, v);
}

void moteurGauche(int v) {
  if (echangerCotes) canalB(v, inverserGauche);
  else canalA(v, inverserGauche);
}

void moteurDroit(int v) {
  if (echangerCotes) canalA(v, inverserDroit);
  else canalB(v, inverserDroit);
}

void arreter() {
  moteurGauche(0);
  moteurDroit(0);
}

void appliquerMouvement() {
  int v = elanEnCours ? 255 : vitesse;
  int vg = v;
  int vd = v;

  if (!elanEnCours) {
    if (equilibre > 0) vg = v * (100 - equilibre) / 100;
    if (equilibre < 0) vd = v * (100 + equilibre) / 100;
  }

  if (mouvement == "avancer") {
    moteurGauche(vg);
    moteurDroit(vd);
  } else if (mouvement == "reculer") {
    moteurGauche(-vg);
    moteurDroit(-vd);
  } else if (mouvement == "gauche") {
    moteurGauche(-VITESSE_VIRAGE);
    moteurDroit(VITESSE_VIRAGE);
  } else if (mouvement == "droite") {
    moteurGauche(VITESSE_VIRAGE);
    moteurDroit(-VITESSE_VIRAGE);
  } else {
    mouvement = "stop";
    elanEnCours = false;
    arreter();
  }
}

// ---------------------------------------------------------------------------
// 5 bis. BRAS ROBOTIQUE (3 servos)
// ---------------------------------------------------------------------------
// Meme principe que le programme a joysticks : tant qu'un bouton est maintenu,
// l'angle du servo augmente ou diminue progressivement ; au relachement, le
// servo garde sa position. Les servos sont pilotes en PWM 50 Hz par LEDC
// (pas de bibliotheque Servo, qui n'est pas fiable sur ESP32).

// Broches de signal des servos (GPIO libres, hors broches de demarrage)
const int PIN_SERVO[3] = {13, 18, 19};

// Canaux LEDC utilises avec le core 2.x (0 et 1 sont pris par les moteurs)
const int CANAL_SERVO[3] = {2, 3, 4};

// Mettre true pour inverser le sens d'un servo
const bool INVERSER_SERVO[3] = {false, false, false};

// Limites mecaniques de chaque servo : A REDUIRE selon votre bras
const int ANGLE_MIN[3] = {0, 0, 0};
const int ANGLE_MAX[3] = {180, 180, 180};
const int ANGLE_DEPART = 90;

const int SERVO_FREQ = 50;
const int SERVO_RES = 16;
const int SERVO_US_MIN = 544;    // impulsion pour 0 degre
const int SERVO_US_MAX = 2400;   // impulsion pour 180 degres
const unsigned long INTERVALLE_BRAS_MS = 15;

float posServo[3] = {ANGLE_DEPART, ANGLE_DEPART, ANGLE_DEPART};
int dirServo[3] = {0, 0, 0};          // -1, 0 ou +1 pour chaque servo
int vitesseBras = 90;                 // degres par seconde (reglable)
unsigned long dernierOrdreBras = 0;
unsigned long derniereMajBras = 0;

#if defined(ESP_ARDUINO_VERSION_MAJOR) && ESP_ARDUINO_VERSION_MAJOR >= 3
void servoAttacher(int broche, int canal) {
  (void)canal;
  ledcAttach(broche, SERVO_FREQ, SERVO_RES);
}
void servoPwmEcrire(int broche, int canal, uint32_t duty) {
  (void)canal;
  ledcWrite(broche, duty);
}
#else
void servoAttacher(int broche, int canal) {
  ledcSetup(canal, SERVO_FREQ, SERVO_RES);
  ledcAttachPin(broche, canal);
}
void servoPwmEcrire(int broche, int canal, uint32_t duty) {
  (void)broche;
  ledcWrite(canal, duty);
}
#endif

void ecrireServo(int i) {
  int angle = (int)(posServo[i] + 0.5);
  angle = constrain(angle, 0, 180);
  long us = map(angle, 0, 180, SERVO_US_MIN, SERVO_US_MAX);
  uint32_t duty = (uint32_t)((us * 65535UL) / 20000UL);
  servoPwmEcrire(PIN_SERVO[i], CANAL_SERVO[i], duty);
}

void centrerBras() {
  for (int i = 0; i < 3; i++) {
    dirServo[i] = 0;
    posServo[i] = constrain(ANGLE_DEPART, ANGLE_MIN[i], ANGLE_MAX[i]);
    ecrireServo(i);
  }
}

void arreterBras() {
  for (int i = 0; i < 3; i++) dirServo[i] = 0;
}

// Fait avancer les servos dont le bouton est maintenu.
void majBras() {
  unsigned long maintenant = millis();
  unsigned long dt = maintenant - derniereMajBras;
  if (dt < INTERVALLE_BRAS_MS) return;
  derniereMajBras = maintenant;
  if (dt > 50) dt = 50;  // evite un saut si le serveur a ete occupe

  float pas = vitesseBras * (float)dt / 1000.0;

  for (int i = 0; i < 3; i++) {
    if (dirServo[i] == 0) continue;
    int sens = INVERSER_SERVO[i] ? -dirServo[i] : dirServo[i];
    posServo[i] += sens * pas;
    if (posServo[i] < ANGLE_MIN[i]) posServo[i] = ANGLE_MIN[i];
    if (posServo[i] > ANGLE_MAX[i]) posServo[i] = ANGLE_MAX[i];
    ecrireServo(i);
  }
}

// ---------------------------------------------------------------------------
// 6. PLATEFORME WEB
// ---------------------------------------------------------------------------
const char PAGE[] PROGMEM = R"rawliteral(
<!doctype html>
<html lang="fr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,user-scalable=no">
<title>AgriKin - Robot agricole</title>
<style>
*{box-sizing:border-box}
body{font-family:Arial,sans-serif;background:#f2f5ed;color:#1d2a22;text-align:center;margin:0;padding:15px}
h1{font-size:25px;margin:8px 0}
h2{font-size:18px;margin:5px 0 12px}
#etatConnexion{font-size:13px;color:#53645a;margin-bottom:14px}
.conteneur{max-width:480px;margin:auto}
.carte{background:white;padding:16px;margin:12px auto;border-radius:16px;box-shadow:0 3px 12px #00000012}
.grilleCapteurs{display:grid;grid-template-columns:1fr 1fr;gap:10px}
.valeur{font-size:36px;font-weight:bold;color:#287a45}
.unite{font-size:15px}
.etatSol{font-weight:bold;margin-top:5px}
.brute{font-size:12px;color:#68756c}
.pad{display:grid;grid-template-columns:repeat(3, minmax(65px,90px));grid-template-rows:repeat(3,75px);gap:8px;justify-content:center}
button{font-size:27px;border:0;border-radius:13px;background:#2f7d4a;color:white;touch-action:none;cursor:pointer}
button:active,button.on{background:#d9530b}
#stop{background:#b3261e;font-size:16px;font-weight:bold}
.vit{margin:16px auto;max-width:310px;text-align:left;font-size:14px}
input[type=range]{width:100%;accent-color:#2f7d4a}
fieldset{max-width:340px;margin:14px auto;text-align:left;border:1px solid #d9d4c7;border-radius:10px;font-size:14px}
fieldset label{display:inline-block;margin:5px}
.note{font-size:12px;color:#66736a;line-height:1.4}
.pastille{display:inline-block;width:9px;height:9px;border-radius:50%;background:#22a05a;margin-right:5px}
.ligneServo{display:grid;grid-template-columns:1fr 110px 1fr;gap:8px;align-items:center;margin:10px 0}
.ligneServo button{height:58px}
.nomServo{font-size:13px;color:#53645a}
.angle{font-size:24px;font-weight:bold;color:#287a45}
#centre{background:#5b6b60;font-size:15px;font-weight:bold;padding:12px 16px;margin-top:6px}
</style>
</head>
<body>
<div class="conteneur">
<h1>🌱 Robot AgriKin</h1>
<div id="etatConnexion">Connexion au robot...</div>

<div class="carte">
  <h2>Surveillance du sol</h2>
  <div class="grilleCapteurs">
    <div>
      <div class="valeur"><span id="humidite">--</span><span class="unite"> %</span></div>
      <div class="etatSol" id="etatSol">En attente</div>
    </div>
    <div>
      <div class="valeur" style="font-size:25px" id="brute">----</div>
      <div class="brute">Valeur analogique brute</div>
    </div>
  </div>
  <p class="note">Mesure actualisee automatiquement. Le pourcentage depend de la calibration du capteur et du type de sol.</p>
</div>

<div class="carte">
  <h2>Commande du robot</h2>
  <div class="pad">
    <span></span><button data-d="avancer" aria-label="Avancer">▲</button><span></span>
    <button data-d="gauche" aria-label="Gauche">◀</button>
    <button id="stop" data-d="stop">STOP</button>
    <button data-d="droite" aria-label="Droite">▶</button>
    <span></span><button data-d="reculer" aria-label="Reculer">▼</button><span></span>
  </div>
  <p class="note">Maintenir une fleche pour avancer. Relacher pour arreter.</p>

  <div class="vit">
    Vitesse : <b id="vv">180</b> / 255
    <input id="v" type="range" min="80" max="255" value="180">
  </div>
  <div class="vit">
    Equilibre gauche/droite : <b id="eqv">0</b>
    <input id="eq" type="range" min="-60" max="60" value="0">
    <p class="note">Ajustement si le robot ne roule pas droit. Le reglage est memorise.</p>
  </div>

  <fieldset>
    <legend>Reglage du sens (robot souleve)</legend>
    <label><input type="checkbox" id="ig"> Inverser cote gauche</label><br>
    <label><input type="checkbox" id="id"> Inverser cote droit</label><br>
    <label><input type="checkbox" id="ech"> Echanger gauche/droite</label>
    <p class="note">Faire ces essais roues soulevees du sol.</p>
  </fieldset>
</div>

<div class="carte">
  <h2>Bras robotique</h2>
  <div class="ligneServo">
    <button data-s="1" data-sens="-1" aria-label="Servo 1 moins">−</button>
    <div><div class="nomServo">Servo 1</div><div class="angle"><span id="a1">90</span>°</div></div>
    <button data-s="1" data-sens="1" aria-label="Servo 1 plus">+</button>
  </div>
  <div class="ligneServo">
    <button data-s="2" data-sens="-1" aria-label="Servo 2 moins">−</button>
    <div><div class="nomServo">Servo 2</div><div class="angle"><span id="a2">90</span>°</div></div>
    <button data-s="2" data-sens="1" aria-label="Servo 2 plus">+</button>
  </div>
  <div class="ligneServo">
    <button data-s="3" data-sens="-1" aria-label="Servo 3 moins">−</button>
    <div><div class="nomServo">Servo 3</div><div class="angle"><span id="a3">90</span>°</div></div>
    <button data-s="3" data-sens="1" aria-label="Servo 3 plus">+</button>
  </div>
  <p class="note">Maintenir + ou − pour bouger le servo. Relacher pour garder la position.</p>

  <div class="vit">
    Vitesse du bras : <b id="vbv">90</b> °/s
    <input id="vb" type="range" min="20" max="200" value="90">
  </div>
  <button id="centre">Centrer le bras (90°)</button>
</div>

<div class="carte">
  <h2>Application AgriKin</h2>
  <button id="envoyer" style="font-size:16px;font-weight:bold;padding:14px 18px">Envoyer la mesure a l'application</button>
  <p class="note" id="etatEnvoi">-</p>
  <p class="note">Planter la sonde dans la zone, puis appuyer. La mesure est rattachee a l'etape courante de la mission.</p>
</div>

<div class="note">AgriKin - Systeme de surveillance et de commande agricole</div>
</div>

<script>
let dir='stop';
let minuterie=null;
const v=document.getElementById('v');
const vv=document.getElementById('vv');
const etatConnexion=document.getElementById('etatConnexion');

function envoyerCommande(){
  fetch('/cmd?d='+encodeURIComponent(dir)+'&v='+v.value,{cache:'no-store'})
    .then(r=>r.json())
    .then(j=>{
      etatConnexion.innerHTML='<span class="pastille"></span>Connecte - '+j.mouvement+
        ' - vitesse '+j.vitesse+' - appareils : '+j.clients;
    })
    .catch(()=>{etatConnexion.textContent='Pas de reponse du robot';});
}

function demarrer(d){
  if(dir===d) return;
  dir=d;
  envoyerCommande();
  clearInterval(minuterie);
  if(d!=='stop') minuterie=setInterval(envoyerCommande,200);
}

function stopper(){
  clearInterval(minuterie);
  dir='stop';
  envoyerCommande();
}

document.querySelectorAll('button[data-d]').forEach(b=>{
  b.addEventListener('pointerdown',e=>{
    e.preventDefault();
    b.classList.add('on');
    demarrer(b.dataset.d);
  });
  ['pointerup','pointerleave','pointercancel','lostpointercapture'].forEach(t=>{
    b.addEventListener(t,()=>{
      if(b.classList.contains('on')){
        b.classList.remove('on');
        stopper();
      }
    });
  });
});

const touches={ArrowUp:'avancer',ArrowDown:'reculer',ArrowLeft:'gauche',ArrowRight:'droite'};
document.addEventListener('keydown',e=>{
  if(touches[e.key]){
    e.preventDefault();
    demarrer(touches[e.key]);
  }
  if(e.key===' ') stopper();
});
document.addEventListener('keyup',e=>{
  if(touches[e.key]===dir) stopper();
});

v.addEventListener('input',()=>{vv.textContent=v.value;});
v.addEventListener('change',()=>envoyerCommande());

const eq=document.getElementById('eq');
const eqv=document.getElementById('eqv');
eq.addEventListener('input',()=>{eqv.textContent=eq.value;});
eq.addEventListener('change',()=>{
  fetch('/reglage?eq='+eq.value,{cache:'no-store'});
});

['ig','id','ech'].forEach(id=>{
  document.getElementById(id).addEventListener('change',e=>{
    stopper();
    fetch('/reglage?'+id+'='+(e.target.checked?1:0),{cache:'no-store'});
  });
});

// ---------- Bras robotique ----------
const dirBras=[0,0,0];
let minuterieBras=null;
const vb=document.getElementById('vb');
const vbv=document.getElementById('vbv');

function majAngles(j){
  if(j.a1===undefined) return;
  document.getElementById('a1').textContent=j.a1;
  document.getElementById('a2').textContent=j.a2;
  document.getElementById('a3').textContent=j.a3;
}

function envoyerBras(extra){
  let url='/bras?d1='+dirBras[0]+'&d2='+dirBras[1]+'&d3='+dirBras[2]+'&vb='+vb.value;
  if(extra) url+=extra;
  fetch(url,{cache:'no-store'})
    .then(r=>r.json())
    .then(majAngles)
    .catch(()=>{});
}

function majMinuterieBras(){
  const actif=dirBras.some(d=>d!==0);
  if(actif && !minuterieBras) minuterieBras=setInterval(()=>envoyerBras(),150);
  if(!actif && minuterieBras){
    clearInterval(minuterieBras);
    minuterieBras=null;
  }
}

function mouvementBras(i,d){
  if(dirBras[i]===d) return;
  dirBras[i]=d;
  majMinuterieBras();
  envoyerBras();
}

function stopBras(){
  if(dirBras.some(d=>d!==0)){
    dirBras.fill(0);
    majMinuterieBras();
    envoyerBras();
  }
}

document.querySelectorAll('button[data-s]').forEach(b=>{
  const i=parseInt(b.dataset.s)-1;
  const d=parseInt(b.dataset.sens);
  b.addEventListener('pointerdown',e=>{
    e.preventDefault();
    b.classList.add('on');
    mouvementBras(i,d);
  });
  ['pointerup','pointerleave','pointercancel','lostpointercapture'].forEach(t=>{
    b.addEventListener(t,()=>{
      if(b.classList.contains('on')){
        b.classList.remove('on');
        mouvementBras(i,0);
      }
    });
  });
});

vb.addEventListener('input',()=>{vbv.textContent=vb.value;});
vb.addEventListener('change',()=>envoyerBras());
document.getElementById('centre').addEventListener('click',()=>{
  dirBras.fill(0);
  majMinuterieBras();
  envoyerBras('&centre=1');
});

window.addEventListener('blur',stopBras);
document.addEventListener('visibilitychange',()=>{if(document.hidden) stopBras();});
// ---------- Fin bras robotique ----------

function actualiserEtat(){
  fetch('/etat',{cache:'no-store'})
    .then(r=>r.json())
    .then(j=>{
      document.getElementById('humidite').textContent=j.humidite;
      document.getElementById('brute').textContent=j.valeurBrute;

      let texte='Humidite moderee';
      if(j.humidite<30) texte='Sol sec';
      else if(j.humidite>=60) texte='Sol humide';
      document.getElementById('etatSol').textContent=texte;

      majAngles(j);

      etatConnexion.innerHTML='<span class="pastille"></span>Connecte - '+j.mouvement+
        ' - vitesse '+j.vitesse+' - appareils : '+j.clients;
    })
    .catch(()=>{
      document.getElementById('etatConnexion').textContent='Connexion interrompue';
    });
}

fetch('/etat').then(r=>r.json()).then(j=>{
  eq.value=j.equilibre;
  eqv.textContent=j.equilibre;
  document.getElementById('ig').checked=j.ig===1;
  document.getElementById('id').checked=j.id===1;
  document.getElementById('ech').checked=j.ech===1;
  vb.value=j.vb;
  vbv.textContent=j.vb;
  majAngles(j);
}).catch(()=>{});

document.getElementById('envoyer').addEventListener('click',()=>{
  document.getElementById('etatEnvoi').textContent='Envoi en cours...';
  fetch('/envoyer',{cache:'no-store'}).then(r=>r.json()).then(j=>{
    document.getElementById('etatEnvoi').textContent=j.envoi;
  }).catch(()=>{document.getElementById('etatEnvoi').textContent='Pas de reponse du robot';});
});

window.addEventListener('blur',stopper);
document.addEventListener('visibilitychange',()=>{if(document.hidden) stopper();});
setInterval(actualiserEtat,1000);
actualiserEtat();
envoyerCommande();
</script>
</body>
</html>
)rawliteral";

// ---------------------------------------------------------------------------
// 7. REPONSES DU SERVEUR
// ---------------------------------------------------------------------------
void ajouterCors() {
  server.sendHeader("Access-Control-Allow-Origin", "*");
}

String etatJson() {
  String j = "{";
  j += "\"mouvement\":\"" + mouvement + "\",";
  j += "\"vitesse\":" + String(vitesse) + ",";
  j += "\"equilibre\":" + String(equilibre) + ",";
  j += "\"ig\":" + String(inverserGauche ? 1 : 0) + ",";
  j += "\"id\":" + String(inverserDroit ? 1 : 0) + ",";
  j += "\"ech\":" + String(echangerCotes ? 1 : 0) + ",";
  j += "\"clients\":" + String(WiFi.softAPgetStationNum()) + ",";
  j += "\"humidite\":" + String(humiditeSol) + ",";
  j += "\"valeurBrute\":" + String(valeurBrute) + ",";
  j += "\"a1\":" + String((int)(posServo[0] + 0.5)) + ",";
  j += "\"a2\":" + String((int)(posServo[1] + 0.5)) + ",";
  j += "\"a3\":" + String((int)(posServo[2] + 0.5)) + ",";
  j += "\"vb\":" + String(vitesseBras) + ",";
  j += "\"wifiMaison\":" + String(WiFi.status() == WL_CONNECTED ? 1 : 0) + ",";
  j += "\"ipMaison\":\"" + WiFi.localIP().toString() + "\",";
  j += "\"envoi\":\"" + dernierEnvoi + "\",";
  j += "\"uptime_s\":" + String(millis() / 1000);
  j += "}";
  return j;
}

void pageAccueil() {
  server.send_P(200, "text/html", PAGE);
}

void commande() {
  String d = server.hasArg("d") ? server.arg("d") : "stop";

  if (d != "avancer" && d != "reculer" &&
      d != "gauche" && d != "droite") {
    d = "stop";
  }

  if (server.hasArg("v")) {
    vitesse = constrain(server.arg("v").toInt(), 0, 255);
  }

  if (d != mouvement) {
    Serial.printf("Ordre : %s (vitesse %d)\n", d.c_str(), vitesse);
    if (d == "avancer" || d == "reculer") {
      elanEnCours = true;
      debutElan = millis();
    }
  }

  mouvement = d;
  dernierOrdre = millis();
  appliquerMouvement();
  ajouterCors();
  server.send(200, "application/json", etatJson());
}

void bras() {
  for (int i = 0; i < 3; i++) {
    String nom = "d" + String(i + 1);
    if (server.hasArg(nom)) {
      dirServo[i] = constrain(server.arg(nom).toInt(), -1, 1);
    }
  }

  if (server.hasArg("vb")) {
    vitesseBras = constrain(server.arg("vb").toInt(), 20, 200);
  }

  if (server.hasArg("centre")) {
    centrerBras();
    Serial.println("Bras centre");
  }

  dernierOrdreBras = millis();
  ajouterCors();
  server.send(200, "application/json", etatJson());
}

void reglage() {
  if (server.hasArg("eq")) {
    equilibre = constrain(server.arg("eq").toInt(), -60, 60);
    memoire.putInt("equilibre", equilibre);
  }

  if (server.hasArg("ig")) {
    inverserGauche = server.arg("ig") == "1";
    memoire.putBool("invG", inverserGauche);
  }

  if (server.hasArg("id")) {
    inverserDroit = server.arg("id") == "1";
    memoire.putBool("invD", inverserDroit);
  }

  if (server.hasArg("ech")) {
    echangerCotes = server.arg("ech") == "1";
    memoire.putBool("ech", echangerCotes);
  }

  Serial.printf("Reglage : equilibre %d, invG %d, invD %d, echanger %d\n",
                equilibre, inverserGauche, inverserDroit, echangerCotes);

  arreter();
  mouvement = "stop";
  elanEnCours = false;
  ajouterCors();
  server.send(200, "application/json", etatJson());
}

void etat() {
  ajouterCors();
  server.send(200, "application/json", etatJson());
}

// ---------------------------------------------------------------------------
// 7 bis. ENVOI AU BACKEND
// ---------------------------------------------------------------------------
String horodatage() {
  struct tm t;
  if (!getLocalTime(&t, 1000)) return "1970-01-01T00:00:00Z";
  char b[25];
  strftime(b, sizeof b, "%Y-%m-%dT%H:%M:%SZ", &t);
  return String(b);
}

int requeteBackend(bool post, const String& chemin, const String& corps, String& reponse) {
  HTTPClient http;
  WiFiClientSecure clientTls;
  String adresse = String(SERVEUR_URL) + chemin;
  if (adresse.startsWith("https://")) {
    clientTls.setInsecure();   // HTTPS sans verification du certificat (suffisant pour ce projet)
    http.begin(clientTls, adresse);
  } else {
    http.begin(adresse);
  }
  http.setTimeout(8000);   // Render gratuit peut mettre du temps a se reveiller
  http.addHeader("Content-Type", "application/json");
  http.addHeader("X-Robot-Key", ROBOT_KEY);
  http.addHeader("X-Robot-Id", String(ROBOT_ID));
  int code = post ? http.POST(corps) : http.GET();
  reponse = code > 0 ? http.getString() : "";
  http.end();
  return code;
}

bool chargerMission() {
  String rep;
  int code = requeteBackend(false, "/api/robot/mission?robot_id=" + String(ROBOT_ID), "", rep);
  if (code != 200) {
    dernierEnvoi = code == 404 ? "Aucune mission active pour ce robot" : "Mission : erreur HTTP " + String(code);
    return false;
  }
  JsonDocument doc;
  if (deserializeJson(doc, rep)) { dernierEnvoi = "Mission illisible"; return false; }
  int nouvelle = doc["missionId"];
  if (nouvelle != missionId) { missionId = nouvelle; etapeIdx = 0; }
  nbEtapes = 0;
  for (JsonObject e : doc["etapes"].as<JsonArray>()) {
    if (nbEtapes >= 32) break;
    etapes[nbEtapes++] = { e["id"], e["zoneId"], e["ordre"] };
  }
  return nbEtapes > 0;
}

void heartbeat(bool fini) {
  JsonDocument doc;
  doc["robotId"] = ROBOT_ID;
  doc["missionId"] = missionId;
  doc["etat"] = fini ? "terminée" : "en_cours";
  int ordre = etapeIdx > 0 ? etapes[etapeIdx - 1].ordre : 0;
  doc["etapeOrdre"] = ordre;
  doc["forceSignal"] = WiFi.RSSI();
  String corps, rep;
  serializeJson(doc, corps);
  int code = requeteBackend(true, "/api/robot/heartbeat", corps, rep);
  Serial.printf("Heartbeat -> HTTP %d\n", code);
}

void envoyerMesureBackend() {
  if (WiFi.status() != WL_CONNECTED) { dernierEnvoi = "WiFi maison non connecte"; return; }
  if (missionId == 0 || etapeIdx >= nbEtapes) {
    if (!chargerMission()) return;
  }
  if (etapeIdx >= nbEtapes) { dernierEnvoi = "Mission deja terminee"; missionId = 0; return; }

  lireHumiditeSol();
  Etape &e = etapes[etapeIdx];

  JsonDocument doc;
  doc["versionSchema"] = "1.0";
  doc["typeEvenement"] = "mesure_humidite";
  doc["robotId"] = ROBOT_ID;
  doc["bootId"] = bootId;
  doc["missionId"] = missionId;
  doc["etapeId"] = e.id;
  doc["zoneId"] = e.zoneId;
  doc["capteurId"] = CAPTEUR_CODE;
  doc["numeroSequence"] = sequenceMesure + 1;
  doc["valeurBrute"] = valeurBrute;
  doc["indiceRelatif"] = humiditeSol;
  doc["statut"] = "valide";
  doc["horodatage"] = horodatage();
  String corps, rep;
  serializeJson(doc, corps);

  int code = requeteBackend(true, "/api/robot/events", corps, rep);
  Serial.printf("Mesure zone %d : %d%% -> HTTP %d %s\n", e.zoneId, humiditeSol, code, rep.c_str());

  if (code == 200 || code == 201) {
    sequenceMesure++;
    etapeIdx++;
    bool fini = etapeIdx >= nbEtapes;
    dernierEnvoi = "Zone " + String(e.zoneId) + " : " + String(humiditeSol) + "% envoye" +
                   (fini ? " (mission terminee)" : " (etape suivante prete)");
    heartbeat(fini);
    if (fini) missionId = 0;
  } else if (code < 0) {
    dernierEnvoi = "Serveur injoignable (" + String(SERVEUR_URL) + ")";
  } else {
    dernierEnvoi = "Refuse par le serveur : HTTP " + String(code);
  }
}

void envoyer() {
  ajouterCors();
  envoiDemande = true;   // execute dans loop() pour ne pas bloquer le serveur ici
  server.send(200, "application/json", "{\"envoi\":\"Envoi demande, patientez...\"}");
}

// ---------------------------------------------------------------------------
// 8. INITIALISATION
// ---------------------------------------------------------------------------
void setup() {
  Serial.begin(115200);

  pinMode(PIN_IN1, OUTPUT);
  pinMode(PIN_IN2, OUTPUT);
  pinMode(PIN_IN3, OUTPUT);
  pinMode(PIN_IN4, OUTPUT);

  pinMode(PIN_HUMIDITE, INPUT);
  analogReadResolution(12);

  pwmAttacher(PIN_ENA, CANAL_ENA);
  pwmAttacher(PIN_ENB, CANAL_ENB);
  arreter();

  // Bras robotique : les servos se placent a ANGLE_DEPART au demarrage
  for (int i = 0; i < 3; i++) {
    servoAttacher(PIN_SERVO[i], CANAL_SERVO[i]);
    posServo[i] = constrain(ANGLE_DEPART, ANGLE_MIN[i], ANGLE_MAX[i]);
    ecrireServo(i);
  }

  memoire.begin("agrikin", false);

  if (memoire.getInt("version", 0) != VERSION_REGLAGES) {
    memoire.remove("invG");
    memoire.remove("invD");
    memoire.remove("ech");
    memoire.putInt("version", VERSION_REGLAGES);
    Serial.println("Anciens reglages de sens effaces (nouvelle version)");
  }

  equilibre = memoire.getInt("equilibre", 0);
  inverserGauche = memoire.getBool("invG", DEFAUT_INVERSER_GAUCHE);
  inverserDroit = memoire.getBool("invD", DEFAUT_INVERSER_DROIT);
  echangerCotes = memoire.getBool("ech", DEFAUT_ECHANGER_COTES);

  lireHumiditeSol();

  Serial.printf("Calibration capteur - sec: %d, humide: %d\n",
                SOL_SEC, SOL_HUMIDE);
  Serial.printf("Mesure initiale - brut: %d, humidite: %d%%\n",
                valeurBrute, humiditeSol);

  bootId = "boot_" + String((uint32_t)esp_random(), HEX);

  WiFi.mode(WIFI_AP_STA);
  WiFi.begin(ROUTEUR_SSID, ROUTEUR_MDP);   // non bloquant : le robot reste commandable
  configTime(0, 0, "pool.ntp.org");
  if (WiFi.softAP(WIFI_NOM, WIFI_MOT_DE_PASSE)) {
    Serial.println();
    Serial.print("Reseau Wi-Fi cree : ");
    Serial.println(WIFI_NOM);
    Serial.print("Mot de passe : ");
    Serial.println(WIFI_MOT_DE_PASSE);
    Serial.print("Plateforme Web : http://");
    Serial.println(WiFi.softAPIP());
  } else {
    Serial.println("ERREUR : creation du reseau Wi-Fi impossible");
  }

  server.on("/", pageAccueil);
  server.on("/cmd", commande);
  server.on("/bras", bras);
  server.on("/etat", etat);
  server.on("/envoyer", envoyer);
  server.on("/reglage", reglage);
  server.onNotFound([]() {
    server.send(404, "text/plain", "Adresse inconnue");
  });

  server.begin();
  Serial.println("AgriKin pret. Moteurs a l'arret, bras centre.");
}

// ---------------------------------------------------------------------------
// 9. BOUCLE PRINCIPALE
// ---------------------------------------------------------------------------
void loop() {
  server.handleClient();

  // Lecture periodique du capteur, sans bloquer durablement le serveur.
  if (millis() - derniereLectureCapteur >= INTERVALLE_CAPTEUR_MS) {
    derniereLectureCapteur = millis();
    lireHumiditeSol();

    Serial.print("Humidite du sol : ");
    Serial.print(humiditeSol);
    Serial.print("% | Valeur brute : ");
    Serial.println(valeurBrute);
  }

  // Affiche l'IP du WiFi maison une fois connecte (a saisir dans l'application).
  static bool ipAffichee = false;
  if (!ipAffichee && WiFi.status() == WL_CONNECTED) {
    ipAffichee = true;
    Serial.print("WiFi maison connecte. IP a saisir dans l'application : ");
    Serial.println(WiFi.localIP());
  }

  // Envoi demande depuis le bouton de la page (robot a l'arret uniquement).
  if (envoiDemande && mouvement == "stop") {
    envoiDemande = false;
    envoyerMesureBackend();
  }

  // Fin de l'elan moteur.
  if (elanEnCours && millis() - debutElan >= DUREE_ELAN_MS) {
    elanEnCours = false;
    appliquerMouvement();
  }

  // Arret de securite si aucun ordre n'arrive.
  if (mouvement != "stop" &&
      millis() - dernierOrdre > DELAI_SECURITE_MS) {
    Serial.println("Plus d'ordre recu : arret de securite");
    mouvement = "stop";
    elanEnCours = false;
    arreter();
  }

  // Mouvement progressif du bras tant qu'un bouton est maintenu.
  majBras();

  // Securite bras : si le telephone ne repond plus, les servos s'immobilisent
  // (ils gardent leur position).
  bool brasEnMouvement = dirServo[0] != 0 || dirServo[1] != 0 || dirServo[2] != 0;
  if (brasEnMouvement && millis() - dernierOrdreBras > DELAI_SECURITE_MS) {
    Serial.println("Plus d'ordre bras : arret du bras");
    arreterBras();
  }
}
