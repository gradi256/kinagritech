# Rapport Technique : Conciliation Finale Frontend ↔ Backend et Réorganisation de l'Arborescence (RoboAgri-Kin)

**Projet** : RoboAgri-Kin (Backend Rust Axum/SQLx `kin_agri_tech` & Interface Web `frontend`)
**Date** : 12 Novembre 2026
**Auteur** : Ingénieur Full-Stack & Backend Rust (session de clôture, prise de relève Antigravity/Codex)
**Statut** : Validé — 29/29 tests d'intégration, 0 avertissement, conciliation bidirectionnelle complète

---

## 1. Contexte

Deux sessions précédentes (Antigravity, Codex) avaient déjà :
- Implémenté le backend complet (6 modules, 28 tests).
- Réalisé une première conciliation « Mode API » du frontend (`DATA_MODE = "api"`, JWT Bearer, `dataGateway`) — documentée dans [`rapport-conciliation-frontend-backend.md`](file:///Users/pacifiquewangi/kin_agri_tech/rapport-conciliation-frontend-backend.md).
- Rédigé un audit d'écarts exhaustif — [`rapport-analyse-ecarts-donnees-frontend-backend.md`](file:///Users/pacifiquewangi/kin_agri_tech/rapport-analyse-ecarts-donnees-frontend-backend.md) — identifiant les données encore codées en dur côté frontend et les endpoints encore manquants côté backend, avant d'atteindre leur limite de session.

Cette session a repris le travail exactement où il s'était arrêté, en suivant la méthode : inspecter l'existant avant d'agir, ne rien reconstruire qui fonctionne déjà, combler précisément ce qui manque.

---

## 2. Étape 1 — Arborescence du Frontend

### 2.1. Constat
Deux copies strictement identiques (vérifiées octet par octet avec `diff`/`cmp`) du frontend coexistaient :
- `/Users/pacifiquewangi/frontend/` (copie la plus récente, déjà au bon emplacement).
- `/Users/pacifiquewangi/kin_agri_tech/frontend/` (copie dupliquée à l'intérieur du dépôt backend).

### 2.2. Action
La copie dupliquée dans `kin_agri_tech/` a été supprimée. Le frontend ne possède désormais plus qu'un seul emplacement canonique :
```
/Users/pacifiquewangi/frontend/        (index.html, script.js, style.css, agri-kin.jpeg)
/Users/pacifiquewangi/kin_agri_tech/   (backend Rust Axum/SQLx)
```
Aucun chemin relatif ni référence `ServeDir` ne liait le backend à son ancien sous-dossier `frontend/` (vérifié par recherche exhaustive dans `src/`) : le déplacement est donc sans impact sur la compilation ou le routage. Le frontend communique exclusivement via une URL absolue (`http://127.0.0.1:8080/api`), indépendante de son propre emplacement sur le disque.

---

## 3. Étape 2 — Conciliation Bidirectionnelle

### 3.1. Audit de l'existant avant toute modification
Un examen du code a montré que la quasi-totalité des recommandations du rapport d'écarts (section 5.1, « Évolutions recommandées côté Backend ») avait déjà été implémentée par la session précédente :

| Recommandation du rapport d'écarts | État constaté |
| :--- | :--- |
| `GET /api/rapports/missions-mensuelles` | ✅ Déjà implémenté (`routes/rapports.rs`) |
| `GET /api/rapports/activites-recentes` | ✅ Déjà implémenté (`routes/rapports.rs`) |
| Table et CRUD `capteurs` | ✅ Déjà implémenté (`routes/capteurs.rs`, `models/capteur.rs`) |
| Colonnes de télémétrie robot (`niveau_batterie`, `derniere_position`, `force_signal`, `derniere_activite`) + `GET /api/robot/status` | ✅ Schéma et endpoint de lecture déjà en place |
| **Mise à jour de la télémétrie à chaque heartbeat** | ❌ **Manquant** — les colonnes existaient avec des valeurs par défaut figées, jamais réécrites |

### 3.2. Élément manquant comblé côté Backend
Le seul écart réel restant a été corrigé :
1. **[`src/models/mission.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/models/mission.rs)** : ajout de trois champs optionnels à `HeartbeatPayloadDto` — `niveauBatterie`, `dernierePosition`, `forceSignal`, transmissibles par le robot ESP32 à chaque heartbeat sans rendre le contrat existant obligatoire (rétrocompatible).
2. **[`src/routes/robot.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/routes/robot.rs)** : `robot_heartbeat_handler` exécute désormais une mise à jour `UPDATE robots ... COALESCE(?, colonne)` à chaque appel, qui n'écrase que les champs réellement transmis et actualise systématiquement `derniere_activite`. `GET /api/robot/status` reflète donc en temps réel la télémétrie reçue.
3. **Test dédié** ajouté dans [`tests/mission_tests.rs`](file:///Users/pacifiquewangi/kin_agri_tech/tests/mission_tests.rs) (`test_heartbeat_met_a_jour_la_telemetrie_du_robot`) : vérifie la mise à jour immédiate après un heartbeat avec télémétrie, et la conservation des dernières valeurs connues sur un heartbeat sans télémétrie.

### 3.3. Écart réel comblé côté Frontend
L'audit des écarts constatait que **le frontend n'exploitait aucun des endpoints déjà construits par le backend** (`/robot/status`, `/rapports/missions-mensuelles`, `/rapports/activites-recentes`, `/capteurs`). Le bandeau robot, le journal d'activité, le graphique mensuel et l'inventaire des capteurs restaient des données statiques codées en dur dans `index.html`/`script.js`. Ce raccordement a été réalisé :

| Zone de l'UI | Avant | Après |
| :--- | :--- | :--- |
| Bandeau robot (Tableau de bord) | `À vérifier`, horodatage figé au 03/11/2026 | Connecté à `GET /api/robot/status` : état réel, dernière activité réelle |
| Journal d'activité récente (Tableau de bord) | 4 lignes figées | Connecté à `GET /api/rapports/activites-recentes` |
| Graphique mensuel des missions (Rapports) | 6 barres figées (Juin–Nov, valeurs fictives) | Connecté à `GET /api/rapports/missions-mensuelles`, hauteurs et totaux calculés dynamiquement |
| Fiche Robot ROBO-01 | Batterie/Position/Signal « Non renseignée » | Connectée à `GET /api/robot/status` |
| Page Capteurs | Inventaire local `localStorage` (CAP-001/002 factices) | Connectée à `GET /api/capteurs` ; création via `POST /api/capteurs` |
| Étalonnage et seuils | Table d'interprétation statique uniquement | **Nouveau panneau** « Seuils réels par zone » : lecture via `GET /api/seuils/:zoneId`, modification via `PUT /api/seuils/:zoneId` (réservé Administrateur, conforme SQ09), chaque saisie est historisée côté serveur |

Détails d'implémentation côté [`frontend/script.js`](file:///Users/pacifiquewangi/frontend/script.js) :
- `dataGateway` enrichi de `getRobotStatus`, `getMonthlyMissions`, `getRecentActivities`, `listSensors`, `createSensor`, `getSeuil`, `setSeuil`.
- Nouvelles fonctions de rendu : `renderRobotStrip`, `renderRobotPage`, `renderActivityFeed`, `renderMonthlyChart`, `renderSeuilsTable`.
- `loadApiData()` (bootstrap post-authentification) orchestre désormais 11 appels API en parallèle (`Promise.all`) et répercute chaque résultat sur l'interface, avec dégradation silencieuse (`catch` journalisé en console) si un endpoint ponctuel échoue.
- Le formulaire d'ajout de capteur appelle `POST /api/capteurs` ; en cas d'échec réseau, le capteur est tout de même ajouté localement avec un message explicite (tolérance de panne, pas de perte de saisie utilisateur).
- Le tableau des seuils se reconstruit aussi au changement de profil (`#roleSelect`) pour activer/désactiver l'édition selon le rôle (Administrateur uniquement).

Côté [`frontend/index.html`](file:///Users/pacifiquewangi/frontend/index.html) : ajout des identifiants DOM nécessaires (`robotStripStatus`, `robotStripActivity`, `activityList`, `monthlyBarArea`, `monthlyBarAxis`, `seuilsRows`, `robotBatterie`, `robotPosition`, `robotDernierSignal`, etc.) sans toucher à la structure visuelle existante, et ajout du nouveau panneau « Seuils réels par zone » dans l'onglet Étalonnage. Quelques règles CSS minimales ont été ajoutées dans [`frontend/style.css`](file:///Users/pacifiquewangi/frontend/style.css) pour les nouveaux champs de saisie.

---

## 4. Étape 3 — Vérification Technique

Exécutée après l'ensemble des modifications ci-dessus :

```text
cargo check               → Finished, 0 erreur
cargo clippy --all-targets → Finished, 0 avertissement
cargo test                 → 29 passed; 0 failed; 0 ignored
  agriculture_tests.rs : 5 OK
  auth_tests.rs         : 7 OK
  irrigation_tests.rs   : 4 OK
  mesure_tests.rs       : 4 OK
  mission_tests.rs      : 6 OK (dont le nouveau test de télémétrie)
  rapport_tests.rs      : 3 OK
```

### Vérification fonctionnelle de bout en bout (navigateur + serveur réel)
Le backend a été démarré localement (`cargo run`) sur une base vierge, des données de test ont été injectées via l'API (parcelle, zones, mission, heartbeat avec télémétrie), puis le frontend a été ouvert dans un navigateur et authentifié :
- **Tableau de bord** : bandeau robot affichant « Connecté (Nominal) » et l'horodatage réel ; journal d'activité listant la mission réellement créée ; libellé « Connecté à l'API Axum ».
- **Rapports et statistiques** : histogramme mensuel reflétant exactement 1 mission en novembre et 0 sur les autres mois (donnée réelle, non fictive).
- **Robot ROBO-01** : batterie 78 %, position « Zone01 · Parcelle Test », signal -62 dBm — valeurs transmises par le heartbeat de test et lues en direct.
- **Capteurs** : CAP-001/CAP-002 affichés depuis `GET /api/capteurs` (capteurs d'amorçage du backend), état « Connecté ».
- **Étalonnage et seuils** : modification du seuil bas de Zone01 (30 → 25) via le nouveau panneau interactif, confirmée par `GET /api/seuils/1` et tracée dans `GET /api/journal/seuils` (utilisateur, ancienne/nouvelle valeur, horodatage).
- Aucune erreur dans la console du navigateur.

---

## 5. Étape 4 — Points restants (hors périmètre de cette conciliation)

Pour rester fidèle au principe « ne pas inventer de valeurs ni de fonctionnalités non demandées », les éléments suivants identifiés dans le rapport d'écarts restent volontairement **non traités** à ce stade, car ils dépassent la portée d'une conciliation de contrats de données :
- Graphique SVG hebdomadaire d'humidité (dashboard) : nécessiterait une agrégation temporelle glissante dédiée, non spécifiée dans les diagrammes de séquence fournis.
- Variables d'étalonnage brutes de sonde (r_sec, r_humide) : relèvent du firmware ESP32, hors périmètre backend/frontend web.
- Assistant intelligent : maquette explicitement non connectée, aucun service d'inférence demandé au cahier des charges actuel.

---

## 6. Conclusion

L'arborescence du projet est désormais conforme à la structure attendue (`frontend/` et `kin_agri_tech/` au même niveau, sans duplication). La conciliation bidirectionnelle est complète pour tous les contrats identifiés dans l'audit d'écarts : chaque endpoint backend précédemment construit mais inexploité est désormais consommé par l'interface, et le seul écart fonctionnel réel détecté (télémétrie non persistée au heartbeat) a été comblé et testé. Le backend reste validé à 100 % (29/29 tests, 0 avertissement) sans aucune régression.
