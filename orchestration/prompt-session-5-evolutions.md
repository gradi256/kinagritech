# Session 5 — Évolutions demandées : référentiel, capteurs, prise de mesure et ergonomie

Tu es une session d'exécution pilotée par un orchestrateur, qui relira ton diff. Chaque changement doit
correspondre à ce prompt. Projet : `/Users/pacifiquewangi/kin_agri_tech` (backend Rust/Axum + SQLx SQLite,
frontend natif servi par Axum depuis `frontend/`).

## 0. À lire avant d'écrire
- `src/db.rs` (schéma, `migrate_schema`, vues de compatibilité), `src/routes/mod.rs`, `src/routes/{parcelles,zones,capteurs,mesures,robot}.rs`,
  `src/models/`, `src/error.rs`, `src/security/extractor.rs` (`AuthenticatedUser`, `AdminUser`).
- `orchestration/contrats-api-phase2.md` (contrats en vigueur, sections Phase 2 et Phase 3).
- `frontend/README.md`, `orchestration/cartographie-frontend.md`, puis les pages concernées
  (`pages/{parcelles,zones,capteurs,mesures,tableau-de-bord}.html` et leurs scripts, `js/noyau/{gabarit,dialogues,session}.js`,
  `index.html`, `js/pages/accueil.js`, `pages/utilisateurs.html`).

## 1. Invariants (non négociables)
- SQLite via SQLx uniquement ; migrations **idempotentes** dans `migrate_schema` (vérification `pragma_table_info` /
  `sqlite_master` avant tout `ALTER`/`CREATE`). Les vues de compatibilité `robo.db` restent valides.
- **Contrat ESP32 inchangé** : `POST /api/robot/events`, `/api/robot/mission`, `/api/robot/heartbeat` acceptent
  exactement les mêmes charges utiles qu'aujourd'hui (le champ `capteur_id` / `capteurId` texte reste accepté et
  stocké). Ne touche à aucun code ESP32/MicroPython.
- Moteur de recommandation inchangé : seuils <30 % / 30–70 % / >70 %, mesure invalide = incident seul, jamais
  d'arrosage automatique.
- Rôles : `administrateur` et `gestionnaire` uniquement. **Pas de séparation des interfaces par rôle** (point
  reporté par l'utilisateur) : garde le gabarit commun actuel.
- Frontend : pas de framework ni de bundler ; ES modules natifs ; `textContent`/`createElement` (aucun
  `innerHTML` avec des données serveur) ; dates via `parseServerDate` ; une page = un HTML + un script ;
  modales génériques dans `dialogues.js` ; nouveau paramètre de cache commun `?v=20261113-1` sur tous les liens et
  `import`.
- Erreurs : 400 corps invalide, 403 rôle insuffisant, 404 introuvable, 409 conflit — messages en français.
- Pas de `cargo fmt` global : formate seulement les fichiers que tu modifies (`rustfmt --edition 2024 <fichier>`).
- Aucun `git commit`. Aucune modification de `Rapport/`, `backups/`, de `kin_agri_tech.db` ni de
  `kin_agri_tech-tests.db` à la racine : travaille sur une **copie** dans ton scratchpad (`DATABASE_URL`),
  port libre ≠ 8080 (`PORT`).

## 2. Travaux

### A. Modifier une parcelle (administrateur)
`PUT /api/parcelles/{id}` existe déjà : vérifie son contrat. Ajoute dans `pages/parcelles.html` un bouton
« Modifier » par ligne et une modale pré-remplie (nom, localisation), **visible uniquement pour l'administrateur**.
Le serveur exige le rôle administrateur pour la modification (`AdminUser`) ; ajoute le test 403 gestionnaire.

### B. Modifier et supprimer une zone (administrateur)
- Modification : `PUT /api/zones/{id}` existe ; bouton « Modifier » + modale pré-remplie (nom, localisation,
  ordre de parcours, parcelle, culture). Conflit d'ordre (`UNIQUE(parcelle_id, ordre_parcours)`) → 409 lisible.
- Suppression : nouvelle route `DELETE /api/zones/{id}` (`AdminUser`).
  **Attention : plusieurs tables ont `ON DELETE CASCADE` sur `zone_id`** (seuils, historique, recommandations…).
  Une suppression ne doit **jamais** effacer d'historique : refuse en 409 avec un message explicite dès que la zone
  a des mesures, des étapes de mission, des recommandations, des incidents, des interventions/arrosages ou un
  journal de seuils ; ne supprime qu'une zone vierge (ses seuils par défaut éventuels peuvent partir avec elle).
  Inventorie toutes les tables qui référencent `zones` et liste-les dans ton rapport.
- Interface : bouton « Supprimer » (admin seulement) avec confirmation via `dialogues.js` ; message 409 affiché.
- Gestionnaire : boutons absents, et 403 côté serveur sur `PUT`/`DELETE` (tests).

### C. Capteurs détaillés (administrateur)
Aujourd'hui `capteurs` = code, type, robot, statut, dernier signal. Ajoute (migration idempotente, colonnes
nullables ou avec défaut) des informations détaillées pertinentes, par exemple : libellé/modèle, fabricant,
numéro de série, unité de mesure, plage de mesure min/max, précision, date d'installation, date du dernier
étalonnage, zone d'affectation optionnelle, remarques. Justifie la liste retenue dans le rapport.
- `POST /api/capteurs` réservé à l'administrateur, validation (code unique → 409, plage min < max, unité non vide…).
- Ajoute `GET /api/capteurs/{id}` et `PUT /api/capteurs/{id}` (admin) si nécessaires à l'interface.
- `pages/capteurs.html` : formulaire d'ajout complet (admin), fiche détaillée consultable par tous.

### D. Schéma de la prise de mesure — modèle de données ET schéma visuel
1. **Modèle** : aujourd'hui `mesures.capteur_id` est un texte libre sans lien avec `capteurs`, et un capteur est
   rattaché à un robot seulement. Propose et applique une révision **compatible** : par exemple une colonne
   `capteur_ref INTEGER NULL REFERENCES capteurs(id)` résolue à l'insertion en faisant correspondre le texte reçu
   avec `capteurs.code` (mesure acceptée même si aucun capteur ne correspond, `capteur_ref` reste NULL), plus un
   rattrapage idempotent des mesures existantes. Les réponses `GET /api/mesures` exposent le capteur rattaché
   (code, libellé) sans retirer de champ existant. Écris d'abord ta proposition dans
   `orchestration/schema-prise-de-mesure.md` (avant/après, diagramme entité-relation en texte ou Mermaid,
   justification, impact sur les vues de compatibilité) puis implémente-la.
2. **Schéma visuel** : sur `pages/mesures.html`, un panneau « Comment une mesure est prise » montrant le parcours
   robot → étape de mission/zone → capteur → valeur brute → indice relatif → contrôle de validité → recommandation
   ou incident → décision humaine. SVG ou HTML/CSS natif, construit sans `innerHTML` de données, lisible en
   thème actuel et à 400 px de large. Textes en français, exacts par rapport au code (seuils, règles d'invalidité).

### E. Ergonomie
1. **Confirmation de déconnexion** pour les deux rôles : le bouton « Déconnexion » du gabarit ouvre une modale
   (`dialogues.js`) « Voulez-vous vraiment vous déconnecter ? » Annuler / Se déconnecter. La déconnexion forcée
   (401, session expirée) reste sans confirmation.
2. **Bouton d'affichage du mot de passe** (icône œil, `aria-label` « Afficher le mot de passe » / « Masquer le
   mot de passe », `aria-pressed`) sur **tous** les champs mot de passe : connexion, demande de compte (mot de passe
   et confirmation), création d'utilisateur. Composant commun réutilisable (dans `dom.js` ou un module du noyau),
   accessible au clavier, sans changer la taille des champs.
3. **Retirer le libellé « Connecté à l'API Axum »** du tableau de bord (élément et code associé dans
   `tableau-de-bord.js`). Ne touche pas au pied de page ni à la page Paramètres.
4. **Titre de bienvenue** : en tête du tableau de bord, « Bonjour, <nom de l'utilisateur connecté> » (nom issu
   de la session, `textContent`), pour l'administrateur comme pour le gestionnaire.

### F. Contrats et tests
- Complète `orchestration/contrats-api-phase2.md` par une section « Phase 5 » (nouvelles routes, champs ajoutés,
  codes d'erreur, droits).
- Tests d'intégration Rust pour chaque route nouvelle ou modifiée : succès admin, 403 gestionnaire, 400, 404, 409
  (zone avec historique, code capteur en double, ordre de parcours en conflit), mesure ESP32 avec code capteur
  connu (capteur_ref renseigné) et inconnu (acceptée, NULL), migration rejouée deux fois sans erreur.
  Les tests existants restent intacts et verts.

## 3. Validation obligatoire avant de rendre la main
- `cargo clippy --all-targets -- -D warnings` : 0 avertissement ; `cargo test` : tout vert (donne le total) ;
  `rustfmt --check --edition 2024` sur les fichiers Rust modifiés.
- Base copie : `PRAGMA integrity_check` ok, `PRAGMA foreign_key_check` vide, migration rejouée sur une seconde copie
  déjà migrée sans erreur, vues de compatibilité interrogeables (`SELECT COUNT(*)` sur chacune).
- `node --check` sur chaque `.js` ; `grep` : pas d'`innerHTML`, pas de `127.0.0.1`, cache `?v=20261113-1` partout ;
  vérification que tous les liens et `import` relatifs pointent vers un fichier existant.
- Navigateur intégré (copie de base, admin `admin` du seed de `src/db.rs`, puis un gestionnaire créé pour l'occasion) :
  modifier une parcelle ; modifier une zone ; supprimer une zone vierge ; refus 409 lisible sur une zone avec
  historique ; ajouter un capteur détaillé puis consulter sa fiche ; schéma de mesure lisible à 1280 et 400 px ;
  confirmation de déconnexion (Annuler reste connecté, Confirmer → accueil) ; œil sur chaque champ mot de passe ;
  libellé « Connecté à l'API Axum » absent ; « Bonjour, <nom> » affiché ; gestionnaire sans boutons d'administration
  et refusé côté serveur ; console vide et aucun 404 (hors `favicon.ico`). Pages non concernées : rendu inchangé.
- Arrête tous les serveurs à la fin.

## 4. Livrables
1. Code backend et frontend, `orchestration/schema-prise-de-mesure.md`, section « Phase 5 » des contrats,
   mise à jour de `frontend/README.md` et `orchestration/cartographie-frontend.md` si des fichiers sont ajoutés.
2. Dernier message : fichiers modifiés/créés, migrations (avant/après du schéma), nouvelles routes et droits,
   tables référençant `zones` et règle de suppression retenue, résultats des validations point par point,
   écarts et leur cause, emplacement de la copie de base. Si une consigne est impossible ou contradictoire,
   arrête-toi sur ce point et signale-le au lieu d'improviser.
