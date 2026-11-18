# Étude de faisabilité AgriKin — version adaptée au plan de l'orchestrateur

Source : *Étude de faisabilité pour les étudiants de l'UCC — Projet AgriKin* (6 pages, PDF).
Date de l'adaptation : 2026-11-17.

Ce document reprend l'étude, la confronte à ce qui est déjà réalisé (application web, phases 1 à 5) et aux
règles du projet, puis découpe le reste du travail (le robot) en sessions pilotées par l'orchestrateur.
Il ne remplace pas l'étude : il dit comment l'exécuter.

---

## 1. Rappel de l'orientation retenue par l'étude

- **Version 1** : robot agricole mobile **télécommandé** par un opérateur (manette PS2).
- Un **bras robotisé** positionne un **capteur capacitif d'humidité** dans le sol à différents endroits du terrain.
- Les mesures sont **transmises à distance** vers une interface de surveillance, où l'opérateur voit
  l'état d'humidité et les zones qui demandent un arrosage.
- L'**intelligence artificielle** est reportée à une phase ultérieure : analyse de l'historique,
  prédiction de l'évolution de l'humidité, optimisation de l'irrigation.

Cette orientation est compatible avec les invariants de l'application : pas d'arrosage automatique,
recommandations validées ou rejetées par un gestionnaire, mesure invalide = incident seulement.

---

## 2. Écarts entre l'étude et le projet réalisé

**Décision du 2026-11-18 :** la base de données reste **SQLite** et le serveur reste en **Rust** (Axum). Ces deux
écarts avec l'étude sont définitifs : il n'y aura pas de migration vers MySQL ou PostgreSQL, ni de PHP.

| Sujet | Étude | Projet réel (fait foi) | Conséquence |
| :-- | :-- | :-- | :-- |
| Base de données | MySQL ou PostgreSQL | **SQLite** via SQLx (`kin_agri_tech.db`) | Aucune migration vers MySQL/PostgreSQL. Tâches 16–17 terminées. |
| Langages serveur | Python, Rust, PHP | **Rust + Axum** (6 modules) ; Python seulement pour des scripts de migration | Tâche 15 terminée. Pas de PHP. |
| Interface | HTML, CSS, JavaScript | HTML/CSS/JS natifs, une page par fonctionnalité, servis par Axum | Tâches 12–13 terminées. |
| Logiciel embarqué | Arduino IDE, C/C++ | Contrat API robot déjà défini et testé (voir §6) | Langage du firmware à confirmer (§8, décision 1). |
| Tâche 14 « Intégration des commandes du robot » | Non détaillée | L'application **planifie** les missions ; le robot est **piloté à la manette** | Pas de pilotage du robot depuis le web en V1 (§8, décision 3). |
| Interrupteur électrique | Quantité 13 | 1 interrupteur général suffit | Quantité à corriger (probable faute de frappe). |
| Calendrier | Tâches 7 à 10 datées du 01-11 au 04-11-2026 | Elles suivent la tâche 6 (30-11) | Lire **01-12 au 04-12-2026** (voir §7). |

---

## 3. Inventaire du matériel : acheté ou simulé

Matériel confirmé par les photos fournies le 2026-11-17.

### 3.1 Déjà acheté

| N° étude | Composant | Qté | Prix unitaire connu | Usage |
| :-- | :-- | :-- | :-- | :-- |
| 1 | Carte ESP32 DevKit (connecteur USB-C) | 1 | — | Cerveau du robot, Wi-Fi vers l'API |
| 2 | Capteur capacitif d'humidité du sol v1.2 (3,3–5,5 V, PH2.0) | 1 | 4,20 USD (Tekneo, réf. CAP018) | Mesure en bout de bras |
| 10 | Fils de connexion (jumpers) | 1 nappe de 40 | — | Câblage |
| 11 | Plaque d'essai 400 points | 1 | 4,00 USD (Tekneo, réf. PES-400) | Montage de l'électronique |
| — | LEDs vertes | ≈ 10 | — | Témoins d'état |
| — | Boutons-poussoirs | ≈ 6 | — | Commandes de test |
| — | Câble USB-C | 1 | — | Programmation et alimentation sur banc |

### 3.2 À acheter, donc simulé en attendant

| N° étude | Composant | Qté | Simulation retenue |
| :-- | :-- | :-- | :-- |
| 3 | Châssis 4 roues (découpe laser) | 1 | Modèle 3D (maquette web, puis Blender) |
| 4 | Moteurs DC à réducteur | 4 | Modèle 3D + **4 LEDs** sur le banc (une par sens et par côté) |
| 5 | Driver moteur L298N (ou IBT) | 1 | Modèle 3D ; ses entrées IN1–IN4 sont visualisées par les LEDs |
| 6–7 | Batterie Li-ion/LiPo + support | 1 | Modèle 3D ; banc alimenté par USB-C |
| 8, 12 | Convertisseur DC-DC, régulateur et protections | 1 + 1 lot | Modèle 3D ; dimensionnement au §5 |
| 9 | Interrupteur général | 1 | Modèle 3D |
| 13 | Visserie et supports | 1 lot | Modèle 3D |
| 14 | Boîtier électronique (impression 3D) | 1 | Modèle 3D, puis export STL pour impression |
| 15 | Bras imprimé en 3D | 1 | Modèle 3D, puis export STL pour impression |
| 16 | Servomoteurs | 5 | Modèle 3D animé ; consignes envoyées en série et affichées sur le banc |
| 17 | Manette PS2 + récepteur | 1 | **Boutons-poussoirs** du banc (avancer, reculer, gauche, droite, mesurer) |

**Principe** : tout ce qui est acheté est utilisé **réellement** ; tout ce qui manque est représenté
(1) en 3D pour la conception mécanique et (2) sur le banc par un équivalent visible (LED, bouton,
trace série). Le banc réalise dès maintenant une vraie mesure, envoyée à la vraie API.

---

## 4. Prototype de banc réalisable avec le matériel acheté

ESP32 + capteur capacitif + plaque d'essai + LEDs + boutons-poussoirs, alimentés par USB-C.

1. Un bouton « Mesurer » lit le capteur sur l'ADC, calcule l'indice
   `I = 100 × (r − r_sec) / (r_humide − r_sec)` et envoie l'événement à `POST /api/robot/events`.
2. Les boutons de direction jouent le rôle de la manette PS2 ; les LEDs montrent ce que recevrait le L298N.
3. Une LED indique le Wi-Fi, une autre la mesure en cours, une autre une erreur (mesure invalide).
4. L'application web affiche la mesure, la recommandation éventuelle ou l'incident, comme pour le vrai robot.

**Étalonnage** : mesurer `r_sec` (capteur à l'air libre, sol sec) et `r_humide` (capteur dans l'eau ou un sol
saturé) avec le capteur réel. Les valeurs 2800 et 1200 de la maquette ne sont que des exemples.

---

## 5. Points techniques à respecter (conception électronique)

- **ADC et Wi-Fi** : le capteur doit être branché sur une broche **ADC1** (GPIO 32 à 39), par exemple GPIO 34.
  Les broches ADC2 ne fonctionnent pas quand le Wi-Fi est actif.
- **Broches à éviter** pour les entrées et sorties critiques : 0, 2, 12 et 15 (configuration au démarrage),
  6 à 11 (mémoire flash interne).
- **Alimentation** : 5 servos peuvent appeler plusieurs ampères au démarrage. Prévoir un rail 5–6 V dédié
  aux servos (convertisseur d'au moins 5 A), séparé du 5 V de l'ESP32, avec une **masse commune**.
  L'étude ne prévoit qu'un seul convertisseur : en ajouter un second ou choisir un modèle à deux sorties.
- **Capteur** : l'alimenter en 3,3 V pour que sa sortie reste dans la plage de l'ADC de l'ESP32.
- Le brochage définitif est un livrable de la session « Câblage » (§7) ; aucune broche n'est figée ici.

---

## 6. Contrat avec l'application (ne pas modifier)

Le robot dialogue avec l'API existante, authentifié par l'en-tête `X-Robot-Key`.

| Route | Rôle |
| :-- | :-- |
| `GET /api/robot/mission` | Le robot récupère la mission planifiée et ses étapes (une étape = une zone) |
| `POST /api/robot/heartbeat` | Signal de vie ; alimente l'état « Connecté » ou « Hors ligne » dans l'application |
| `POST /api/robot/events` | Envoi d'une mesure d'humidité |

Contenu d'une mesure, tel que stocké :

- **Identification** : `version_schema`, `type_evenement` (`mesure_humidite`).
- **Déduplication** : `robot_id`, `boot_id` et `numero_sequence`. Ce triplet est unique, ce qui rend un renvoi sans effet.
- **Contexte** : `mission_id`, `etape_id`, `zone_id`, `capteur_id`.
  `capteur_id` est le code du capteur, par exemple `CP01`. Il est relié à la fiche capteur s'il est connu.
- **Valeurs** : `valeur_brute`, `indice_relatif`.

Une mesure hors domaine ou d'un capteur défaillant est enregistrée comme **invalide** et produit un incident,
sans recommandation.

---

## 7. Plan d'exécution par l'orchestrateur

État au 2026-11-17 :

- tâche 1 (analyse) faite ;
- tâches 12, 13, 15, 16 et 17 (web, API, base) **terminées** ;
- tâche 21 (affichage) prête côté application.

| Session | Tâches de l'étude | Contenu | Livrables | Période prévue |
| :-- | :-- | :-- | :-- | :-- |
| **6 — Modélisation 3D (Blender)** | 2, 3, 4, 14, 15 | Robot complet modélisé par scripts Python Blender, cotes réelles des pièces achetées, pièces imprimables séparées | `robot/blender/` : scripts, `.blend`, STL du bras et du boîtier, rendus | 17–20-11 |
| **7 — Câblage et schéma** | 5, 6 | Brochage ESP32, schéma électrique, bilan de puissance, liste d'achats chiffrée | `robot/electronique/` : schéma, tableau des broches, nomenclature | 21–23-11 |
| **8 — Firmware de banc** | 7, 8, 9, 10, 11 | Programme ESP32 sur le matériel acheté (§4), étalonnage du capteur | `robot/firmware/`, procédure d'étalonnage | 18–20-11, puis 24–27-11 |
| **9 — Simulateur du robot** | 18, 19 | Programme qui joue une mission complète sur l'API comme le ferait le robot (étapes, mesures, signal de vie, mesure invalide) | `robot/simulateur/`, scénarios rejouables | 30-11 |
| **10 — Intégration et essais** | 18, 19, 20, 21 | Banc réel, puis robot complet dès que le matériel est acheté ; précision du capteur ; affichage en temps réel | Rapport d'essais | 01–02-12 |
| **11 — Documentation et présentation** | 22, 23 | Rapport technique, démonstration | `Rapport/` | 03–04-12 |

Règles communes à toutes les sessions :

- aucun commit sans autorisation ;
- aucun changement du contrat API robot ;
- travail sur une copie de la base ;
- rapport final et validation de l'orchestrateur avant chaque commit.

---

## 8. Décisions à prendre par l'équipe

1. **Langage du firmware** : C/C++ avec l'Arduino IDE, comme le prévoit l'étude, ou MicroPython.
   La règle « ne pas toucher au code ESP32 » valait pour les phases web ; la session 8 en a besoin et doit
   être explicitement autorisée.
2. **Driver moteur** : L298N (simple, pertes de tension d'environ 2 V) ou IBT-2 (plus puissant, plus encombrant).
   Le choix fixe la batterie et le convertisseur.
3. **Commande depuis le web** (tâche 14) : en V1, l'application planifie les missions et le robot est
   piloté à la manette. Un pilotage depuis le navigateur serait une évolution à décider plus tard.
4. **Servos** : couple des trois servos du bras (base, épaule, coude) à confirmer après la modélisation 3D,
   qui donnera les longueurs et les masses.

---

## 9. Maquette 3D de référence

Maquette web manipulable : `robot/maquette-web/maquette-robot-agrikin.html`.

- **Robot** : châssis 26 × 16 cm à deux plateaux, roues de 66 mm.
- **Bras** : 5 servos, segments de 10, 9 et 3 cm ; capteur de 98 × 23 mm en bout de bras.
- **Boîtier** : boîtier électronique avec la plaque d'essai et l'ESP32.
- **Mode de vue** : la maquette peut faire ressortir le matériel acheté par rapport au matériel simulé.

Ces dimensions sont des **hypothèses de départ** : la session 6 les reprend et les corrige.
