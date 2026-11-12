# Session 4 — Découpage du frontend en modules (une page par fonctionnalité)

Tu es une session d'exécution pilotée par un orchestrateur. Tu travailles **uniquement** dans
`/Users/pacifiquewangi/kin_agri_tech/frontend/`. L'orchestrateur relira ton diff : chaque changement doit
correspondre à ce prompt.

## 0. Situation de départ (préparée par l'orchestrateur)
- Le frontend a été déplacé dans `kin_agri_tech/frontend/` avec son historique Git (commit de déplacement séparé).
  L'ancien dossier `/Users/pacifiquewangi/frontend/` est conservé à titre d'archive : **n'y touche pas**.
- Le backend Axum sert le frontend : `cargo run` puis `http://127.0.0.1:8080/` ouvre `frontend/index.html`, les
  fichiers sont servis tels quels depuis `frontend/`, et l'API est sur la **même origine** (`/api`).
  `DATA_CONFIG.API_BASE_URL` vaut déjà `"/api"`.
  Commits de référence : `d143265` (import du frontend par `git subtree`), `bca73a4` (service par Axum :
  `ServeDir` en fallback, variable `FRONTEND_DIR`, défaut `frontend`). Lance le serveur depuis la racine
  `kin_agri_tech/` pour que ce chemin relatif soit résolu ; un port libre peut être choisi via `PORT`.
- Aujourd'hui : un seul `index.html` (vue publique `#accueil` avec présentation, connexion et demande de compte ;
  coquille `#appShell` masquée sans session contenant 13 pages internes en `<section>` affichées/masquées par
  `showPage`), un seul `script.js` (~2 000 lignes : `showLanding`, `showApp`, `showPage`, chargement global des
  données à la connexion, pastille des demandes de compte en attente) et un seul `style.css`.
  Les liens actuels utilisent des paramètres de cache (`?v=20261112-2`) : conserve ce principe avec une nouvelle
  valeur commune à tous les fichiers.
- À lire avant d'écrire : `frontend/index.html`, `frontend/script.js`, `frontend/style.css`,
  `orchestration/contrats-api-phase2.md` (sections Phase 2 et Phase 3), `src/routes/mod.rs` (liste des routes).

## 1. Objectif
Restructurer le frontend **par module fonctionnel**, sans framework ni outil de build : une page HTML par
fonctionnalité, des feuilles de style séparées, des modules JavaScript natifs (`<script type="module">`).
**Aucun changement de comportement ni d'apparence** : c'est une refonte de structure. Toute fonctionnalité qui
marche aujourd'hui doit marcher à l'identique après.

## 2. Interdits absolus
- Aucun framework, aucune bibliothèque, aucun bundler, aucun `npm`. ES modules natifs uniquement.
- Ne modifie rien hors de `kin_agri_tech/frontend/` : ni `src/`, ni `tests/`, ni la base, ni `Rapport/`, ni
  `backups/`, ni `orchestration/` (sauf le fichier de cartographie demandé en section 7). Si un changement backend
  semble nécessaire, **arrête-toi et signale-le**.
- Aucun `git commit`, `checkout`, `restore`, `mv` Git de dossiers hors `frontend/`.
- Aucun ajout de fonctionnalité, aucun appel API nouveau, aucun texte d'interface modifié (sauf ce qu'impose la
  navigation multi-pages : liens, titres de document `<title>`).
- Sécurité inchangée : `textContent`/`createElement` (pas d'`innerHTML` avec des données serveur), dates via
  `parseServerDate`, `localStorage` limité au jeton, à l'utilisateur et aux préférences.

## 3. Structure cible
```
frontend/
  index.html                         accueil public : présentation, connexion, demande de compte
  pages/
    tableau-de-bord.html  parcelles.html  zones.html  missions.html  capteurs.html
    mesures.html  interventions.html  incidents.html  rapports.html  etalonnage.html
    robots.html  utilisateurs.html  parametres.html
  css/
    base.css            variables (couleurs, typographie), reset, éléments de base
    mise-en-page.css    barre latérale, barre haute, grilles, en-têtes de page
    composants.css      boutons, panneaux, tableaux, statuts, formulaires, modales, notifications, graphiques communs
    accueil.css         styles propres à l'accueil et aux formulaires publics
    pages/<page>.css    uniquement les règles propres à une page (ne pas créer de fichier vide)
  js/
    noyau/
      config.js         DATA_CONFIG
      api.js            apiRequest (en-tête Bearer, délai, gestion du 401)
      session.js        jeton, utilisateur, rôle lu depuis le jeton/la réponse de login, déconnexion,
                        garde d'accès exigerSession({ roles })
      dates.js          parseServerDate, formatDate, formatDateTime
      dom.js            $, $$, cell, statusBadge, actionButton, notify, états vides
      dialogues.js      modales génériques (information, saisie de texte, confirmation)
      gabarit.js        construit la barre latérale et la barre haute communes
    services/           un fichier par module du backend (même découpage que src/routes)
      authentification.js   login, demandes de compte, utilisateurs
      agriculture.js        parcelles, zones, cultures
      missions.js           missions, robots, capteurs, résolution d'incident
      mesures.js            mesures
      irrigation.js         seuils, journal des seuils, recommandations, arrosages manuels
      supervision.js        synthèse, historiques, missions mensuelles, activités, incidents, export
    pages/
      accueil.js  tableau-de-bord.js  parcelles.js  …  (un script par page HTML)
  assets/
    agri-kin.jpeg
  README.md             structure, règles d'ajout d'une page, lancement (`cargo run`, http://127.0.0.1:8080/)
```
Le rattachement d'un endpoint à un service suit le module du backend qui le déclare dans `src/routes/mod.rs`.
Si un cas est ambigu, choisis et justifie-le dans la cartographie (section 7).

## 4. Règles de liaison entre pages
1. **Navigation** : de vrais liens `<a href>` relatifs entre fichiers HTML. Plus de `data-page`, `data-go`,
   `showPage`, ni de page active mémorisée dans `localStorage`. Le lien actif du menu est déterminé par
   `document.body.dataset.page`.
2. **Gabarit commun** : chaque page interne contient seulement `<div id="gabarit"></div>` et son `<main>` ;
   `gabarit.js` injecte la barre latérale (entrées filtrées selon le rôle, pastille des demandes de compte pour
   l'administrateur), la barre haute (utilisateur, rôle, bouton Déconnexion) et le fil d'Ariane. Le menu n'est écrit
   qu'une fois.
3. **Garde d'accès** : chaque script de page commence par `exigerSession({ roles })` **avant tout rendu**.
   Sans session → redirection vers `../index.html`. Rôle insuffisant (Utilisateurs, Paramètres : administrateur)
   → redirection vers le tableau de bord avec message. Pour éviter l'affichage furtif, le contenu protégé reste
   masqué (classe ou attribut sur `<body>`) jusqu'à la fin de la garde.
4. **Connexion** : succès → `pages/tableau-de-bord.html`. Page d'accueil ouverte avec une session valide →
   redirection vers le tableau de bord.
5. **Déconnexion / 401** : purge de la session puis redirection vers `index.html` ; le message (« Vous avez été
   déconnecté. », « Session expirée, veuillez vous reconnecter ») passe par `sessionStorage` et s'affiche à
   l'arrivée, formulaire de connexion ouvert dans le cas de la session expirée.
6. **Chargement des données** : chaque page ne charge que ce qu'elle affiche (fin du chargement global de
   toutes les données à la connexion). Une page qui a besoin de listes de référence (zones, robots, cultures)
   les demande via les services.
7. **Modales** : les modales propres à une page sont dans le HTML de cette page ; les modales génériques sont
   créées par `dialogues.js`.
8. **Chemins** : tous relatifs (`../css/…`, `../js/…`, `../assets/…` depuis `pages/`). Aucun chemin absolu de
   disque, aucune adresse `http://` codée en dur.
9. Le lien de la marque mène au tableau de bord pour un utilisateur connecté, à l'accueil sinon.

## 5. Méthode imposée
1. **Inventaire avant découpage** : liste toutes les fonctions, écouteurs et blocs HTML/CSS actuels et le fichier
   cible de chacun (fichier de cartographie, section 7). Rien ne doit rester sans destination.
2. **Captures de référence avant toute modification** : `cargo run` (sur une **copie** de `kin_agri_tech.db` via
   `DATABASE_URL`), connexion admin, capture de chaque page de l'ancien frontend dans le navigateur intégré, à la
   même taille de fenêtre.
3. Découpage : CSS, puis noyau JS, services, gabarit, puis pages une par une.
4. Supprime `script.js`, `style.css` et les sections internes de `index.html` seulement quand tout est migré.

## 6. Validation obligatoire avant de rendre la main
- `node --check` sur chaque fichier `.js` (ou `node --input-type=module --check` selon la version).
- `grep` : plus aucune occurrence de `showPage`, `data-page`, `data-go`, `innerHTML` avec données, `127.0.0.1`.
- Backend inchangé : `cargo test` toujours vert (aucun fichier Rust modifié, vérifie-le avec `git status`).
- Navigateur intégré, sur la copie de base :
  - chaque page : rendu identique aux captures de référence (comparaison visuelle page par page), console vide,
    aucun 404 dans les requêtes réseau ;
  - sans session : toute URL `pages/*.html` ouverte directement renvoie à l'accueil ;
  - gestionnaire : Utilisateurs et Paramètres absents du menu et refusés par URL directe ;
  - scénarios : demande de compte puis approbation admin, connexion du nouveau gestionnaire, mission planifiée,
    recommandation validée, incident résolu, intervention enregistrée puis annulée, seuil modifié (jauge mise à
    jour), export CSV serveur, déconnexion → accueil, jeton invalide → accueil avec message ;
  - liens : tous les liens du menu et les liens internes (« Voir la fiche → », etc.) ouvrent la bonne page.
- Arrête tous les serveurs à la fin.

## 7. Livrables
1. `orchestration/cartographie-frontend.md` : tableau ancien emplacement → nouveau fichier (fonctions, écouteurs,
   sections HTML, blocs CSS), choix de rattachement ambigus justifiés, captures avant/après si utiles.
2. `frontend/README.md`.
3. Dernier message : arborescence finale, fichiers créés/supprimés, résultats des validations point par point,
   écarts éventuels (visuels ou fonctionnels) et leur cause, emplacement de la copie de base utilisée.
   Si une consigne est impossible ou contradictoire, arrête-toi sur ce point et dis-le au lieu d'improviser.
