# Cartographie du frontend — session 4 (découpage en modules)

Ancien frontend : `index.html` (240 lignes), `script.js` (1 980 lignes), `style.css` (548 lignes), `agri-kin.jpeg`.
Nouveau frontend : `index.html`, 13 pages dans `pages/`, 12 feuilles dans `css/`, 28 modules dans `js/`, `assets/`.
Aucune fonctionnalité ajoutée ou retirée, aucun appel API nouveau, aucun texte d'interface modifié
(seuls les liens de navigation et les `<title>` changent). Tout élément ancien a une destination ci-dessous.

## 1. Sections HTML

| Ancien emplacement (`index.html`) | Nouveau fichier |
|---|---|
| `<head>` : `style.css?v=20261112-2`, `script.js?v=20261112-2` | chaque page : `css/base.css`, `css/mise-en-page.css`, `css/composants.css` (+ `css/accueil.css` ou `css/pages/<page>.css`), un `<script type="module">` ; version commune `?v=20261112-3` |
| `div#accueil.landing` (présentation, `#loginForm`, `#accountRequestForm`, pied) | `index.html` (inchangé ; image : `assets/agri-kin.jpeg`) |
| `div#appShell` > `aside#sidebar` (marque, menu `button.nav-link[data-page]`, pastille `#requestBadge`, pied UCC) | `js/noyau/gabarit.js` (`barreLaterale`, liste `PAGES`) : liens `a.nav-link` vers `pages/*.html` |
| `header.topbar` (menu mobile, fil d'Ariane, utilisateur, rôle, Déconnexion, avatar) | `js/noyau/gabarit.js` (`barreHaute`) |
| `footer.main-footer` | `js/noyau/gabarit.js` (`construireGabarit`) |
| `section#page-dashboard` (bouton `data-go="robot"`) | `pages/tableau-de-bord.html` (lien `a.text-button` vers `robots.html`) |
| `section#page-parcels` | `pages/parcelles.html` |
| `section#page-zones` | `pages/zones.html` |
| `section#page-missions` | `pages/missions.html` |
| `section#page-sensors` | `pages/capteurs.html` |
| `section#page-measurements` | `pages/mesures.html` |
| `section#page-interventions` | `pages/interventions.html` |
| `section#page-incidents` | `pages/incidents.html` |
| `section#page-reports` | `pages/rapports.html` |
| `section#page-calibration` | `pages/etalonnage.html` |
| `section#page-robot` | `pages/robots.html` |
| `section#page-users` | `pages/utilisateurs.html` |
| `section#page-settings` | `pages/parametres.html` |
| Attributs `data-roles` des `<section>` | remplacés par `exigerSession({ roles })` de chaque script de page ; `data-roles` conservé sur `#addInterventionBtn` (traité par le gabarit) |
| `#toast` | `index.html` ; pages internes : créé à la demande par `notify` (`js/noyau/dom.js`) |
| `dialog#parcelModal` | `pages/parcelles.html` |
| `dialog#zoneModal` | `pages/zones.html` |
| `dialog#missionModal` | `pages/missions.html` |
| `dialog#sensorModal` | `pages/capteurs.html` |
| `dialog#interventionModal` | `pages/interventions.html` |
| `dialog#userModal` | `pages/utilisateurs.html` |
| `dialog#textPromptModal`, `dialog#genericModal` (génériques) | créés par `js/noyau/dialogues.js` (même structure, mêmes classes et identifiants) |
| `agri-kin.jpeg` | `assets/agri-kin.jpeg` |

Le contenu de chaque `<section>` et de chaque modale est recopié à l'identique (extraction automatique). Seuls
changements : `class="page active"` sur la section de la page, retrait de `data-roles` sur la section, bouton
« Voir la fiche → » devenu un lien.

## 2. JavaScript : fonctions et constantes

| Ancien (`script.js`) | Nouveau fichier |
|---|---|
| `DATA_CONFIG` | `js/noyau/config.js` (+ `apiBase`) |
| `TOKEN_KEY`, `USER_KEY`, `getAuthToken`, `setAuthSession`, `clearAuthSession`, `currentUserIdFromToken` | `js/noyau/session.js` |
| `STORAGE_KEY`, `loadActivePage`, `persistState`, `state.activePage` | **supprimés** : la page active n'est plus mémorisée (§4.1 du prompt) |
| `apiRequest` | `js/noyau/api.js` (+ `safe`, ancien `safe` local de `loadApiData`) |
| `parseServerDate`, `formatDateTime`, `formatDate` | `js/noyau/dates.js` |
| `formatIndex` | `js/noyau/dom.js` (formatage d'affichage) |
| `$`, `$$`, `notify`/`toastTimer`, `cell`, `STATUS_TONES`, `statusBadge`, `actionButton`, `emptyRow` | `js/noyau/dom.js` |
| `applySearch` | `js/noyau/dom.js` (`activerRecherche`) |
| `exportTable` | `js/noyau/dom.js` (`exportTable` + `telecharger`) |
| `askText`, `openInformation` | `js/noyau/dialogues.js` |
| `window.confirm(...)` (confirmations) | `js/noyau/dialogues.js` (`confirmer`, même boîte du navigateur) |
| boucle « Annulation sécurisée des boîtes de dialogue » (`_captureOpeningValues`) | `js/noyau/dialogues.js` (`annulationSecurisee`, appelée par chaque page pour sa modale) |
| `titles`, `permissions` | `js/noyau/gabarit.js` (`PAGES` : titre et rôles) ; rôles des pages dans `exigerSession` |
| `canAccess`, `showPage`, `refreshRoleAccess` | **remplacés** par les liens `<a href>`, le filtrage du menu (`gabarit.js`) et `exigerSession` (`session.js`) |
| `renderCurrentUser` | `js/noyau/gabarit.js` (`barreHaute`) |
| `applyBranding`, `settingsKey`, partie « tableaux compacts » de `loadPreferences` | `js/noyau/gabarit.js` (`appliquerPreferences`, `lirePreferences`, `enregistrerPreferences`) |
| `loadPreferences` (champs du formulaire), écouteur `#saveSettingsBtn` | `js/pages/parametres.js` |
| `state`, `emptyCollections` | **supprimés** : chaque script de page a son propre `state` limité à ce qu'il affiche |
| `loadApiData` (chargement global à la connexion) | **supprimé** : fonction `charger()` de chaque page (§4.6) ; message « Données synchronisées avec le serveur Axum. » conservé (`terminerChargement`, `gabarit.js`) |
| `clearSessionState` | **supprimé** : la déconnexion change de page, l'état disparaît avec elle |
| `sessionExpiredHandled`, `handleSessionExpired` | `js/noyau/session.js` (purge puis `index.html` ; message par `sessionStorage`) |
| `dataGateway.login`, `requestAccount`, `listAccountRequests`, `decideAccountRequest`, `listUsers`, `setUserStatus`, `createUser` | `js/services/authentification.js` |
| `dataGateway.listParcels`, `listCultures`, `resolveCulture`, `createParcel`, `deleteParcel`, `listZones`, `createZone`; `zoneLabel`, `zonesOfParcel` | `js/services/agriculture.js` (`createZone` reçoit la liste des zones au lieu de lire `state`) |
| `dataGateway.listMissions`, `createMission`, `getMissionDetail`, `resolveIncident`, `listRobots`, `listSensors`, `createSensor`; `robotName`; libellé des options de `fillRobotSelect` | `js/services/missions.js` (`robotName(robots, id)`, `libelleRobot`) |
| `dataGateway.listMeasurements` | `js/services/mesures.js` |
| `dataGateway.getSeuil`, `setSeuil`, `getSeuilHistory`, `listRecommendations`, `decideRecommendation`, `listInterventions`, `createIntervention`, `cancelIntervention`; `loadSeuils` | `js/services/irrigation.js` (`loadSeuils(zones)` retourne les seuils) |
| `dataGateway.getDashboard`, `getMonthlyMissions`, `getRecentActivities`, `getHumidityHistory`, `listIncidents`; `incidentTypeLabel`; `fetch …/rapports/export`; `fetch …/health` | `js/services/supervision.js` (`exportRapportCsv`, `etatService`) |
| `decisionFor`, `measurementDecisionText`, `DECISION_LABELS`; construction des lignes de mission, d'intervention, d'incident et de mesure | `js/pages/tableaux-communs.js` (`ligneMission`, `ligneIntervention`, `ligneIncident`, `ligneMesure`, `tableauDetache`) |
| `renderRobotStrip`, `SVG_NS`, `svgEl`, `renderHumidityChart`, `renderActivityFeed`; partie indicateurs de `updateDashboard` et de la synthèse | `js/pages/tableau-de-bord.js` |
| `renderParcels`, `refreshCultureOptions` (liste `#cultureOptions`), `refreshReferentials`/`reloadReferentials` | `js/pages/parcelles.js` |
| `renderZones`, `refreshZoneParcelOptions`, `refreshCultureOptions` (`#zoneCultureSelect`), `refreshReferentials`/`reloadReferentials` | `js/pages/zones.js` |
| `ETAPE_STATUT_LABELS`, `showMissionDetail`, `renderMissions`, `reloadMissions`, `refreshMissionParcelOptions`, `refreshMissionZones`, `refreshMissionRobots`/`fillRobotSelect` (`#missionRobot`) | `js/pages/missions.js` |
| `renderSensors`, `reloadSensors`, `fillRobotSelect` (`#sensorRobot`) | `js/pages/capteurs.js` |
| `renderMeasurements` (tableau, jauge), `renderRecommendations`, `reloadRecommendations`, `refreshGaugeZones`, `renderGauge` | `js/pages/mesures.js` |
| `renderInterventions`, `reloadInterventions`, `refreshInterventionZones` | `js/pages/interventions.js` |
| `renderIncidents`, `reloadIncidents` | `js/pages/incidents.js` |
| `renderMonthlyChart`; partie donut de `renderMeasurements`; `#interventionTotal`, `#reportRobotCount` de `updateDashboard` et de la synthèse | `js/pages/rapports.js` (`renderDecisionDonut`) |
| `renderSeuilsTable`, `renderSeuilsHistory` | `js/pages/etalonnage.js` |
| `renderRobotsPage` | `js/pages/robots.js` ; sa ligne `#settingsRobotsStatus` → `js/pages/parametres.js` (`renderRobotsStatus`) |
| `renderUsers`, `reloadUsers`, `renderAccountRequests`, `reloadAccountRequests` | `js/pages/utilisateurs.js` ; mise à jour de la pastille → `majPastille` (`gabarit.js`) |
| `setLoginMessage`, `setRequestFeedback`, `showLanding`, `checkServiceHealth` | `js/pages/accueil.js` |
| `showApp` | **supprimé** : la connexion ouvre `pages/tableau-de-bord.html` |
| `findZoneById` | local aux pages qui l'utilisent (`missions.js`, `mesures.js`, `interventions.js`, `etalonnage.js`) |
| Démarrage (fin de `script.js`) | `js/pages/accueil.js` (redirection si session valide) et en-tête/fin de chaque script de page |

## 3. JavaScript : écouteurs

| Ancien écouteur | Nouveau fichier |
|---|---|
| `#navigation` click (`[data-page]`) | supprimé : liens `<a href>` (`gabarit.js`) |
| `[data-go]` click | supprimé : lien `a.text-button` dans `pages/tableau-de-bord.html` |
| `[data-search]` input | `dom.js` `activerRecherche`, appelé par parcelles, zones, missions, capteurs, mesures, interventions, incidents |
| `#menuToggle` click | `gabarit.js` |
| dialogues : click, `cancel`, `close` (annulation sécurisée) | `dialogues.js` `annulationSecurisee` |
| `#addParcelBtn`, `#parcelForm` submit | `pages/parcelles.js` |
| `#missionParcel` change, `#planMissionBtn`, `#missionForm` submit | `pages/missions.js` |
| `#gaugeZone` change | `pages/mesures.js` |
| `#addInterventionBtn`, `#interventionForm` submit | `pages/interventions.js` |
| `#addZoneBtn`, `#zoneForm` submit | `pages/zones.js` |
| `#addSensorBtn`, `#sensorForm` submit | `pages/capteurs.js` |
| `#addUserBtn`, `#userForm` submit | `pages/utilisateurs.js` |
| `[data-message]` click | supprimé : aucun élément `data-message` n'existait dans le HTML (code mort) |
| `#printBtn`, `#exportBtn`, `#exportServerBtn` | `pages/rapports.js` |
| `#showLoginBtn`, `#showRequestBtn`, `[data-landing]`, `#loginForm` submit, `#accountRequestForm` submit | `pages/accueil.js` |
| `#logoutBtn` click | `gabarit.js` → `session.js` `deconnexion` |
| `.brand` click | `gabarit.js` : `href` = `tableau-de-bord.html` avec jeton, `../index.html` sinon |
| `#saveSettingsBtn` click | `pages/parametres.js` |

## 4. Choix de rattachement et décisions justifiés

- **`GET /api/rapports/incidents` → `supervision.js`** : déclaré dans le module 6 (`rapports.rs`), même si la
  résolution d'incident (`PATCH /api/incidents/{id}/resolution`, module 3) est dans `missions.js`.
- **`/api/robots`, `/api/capteurs` → `missions.js`** : déclarés dans le bloc « Module 3 » de `src/routes/mod.rs`.
- **`GET /api/health` → `supervision.js`** : route publique hors des 6 modules ; c'est un état de service, au plus
  près de la supervision.
- **`js/pages/tableaux-communs.js` (fichier ajouté)** : l'ancien bouton « Exporter le tableau (CSV) » exportait les
  tableaux Missions, Interventions, Mesures, Incidents affichés dans le même document. Avec une page par
  fonctionnalité, ces tableaux ne sont plus présents sur la page Rapports. Pour garder un export identique, Rapports
  reconstruit le tableau hors page avec les mêmes fonctions de ligne que la page concernée. Ce module ne fait aucun
  rendu à son chargement, donc il n'a pas de garde. Résultat vérifié : les 4 CSV sont identiques octet pour octet.
- **`formatIndex` → `dom.js`** : formatage d'un nombre pour l'affichage ; `dates.js` reste limité aux dates.
- **Préférences → `gabarit.js`** : elles s'appliquent au gabarit sur toutes les pages (nom, établissement,
  tableaux compacts) ; `accueil.js` les applique aussi au bloc de marque public.
- **Règles CSS supprimées (4)** : `.activity-panel{background:…}`,
  `.report-summary{border-top:3px solid var(--water-blue)}`, `.report-summary{border-top:3px solid #3287b5}`,
  `.robot-profile,.users-panel{border-radius:6px}`. Dans l'ancien `style.css`, elles étaient toujours surchargées
  par une règle commune plus loin dans le fichier. Rangées dans une feuille de page chargée après les feuilles
  communes, elles seraient devenues actives et auraient changé le rendu. Elles n'avaient aucun effet : supprimées.
- **Sélecteurs hérités sans élément correspondant** (`.card`, `.btn*`, `.assistant-*`, `.zone-tile`, `.login-dialog`…) :
  conservés tels quels dans la feuille correspondant à leur rôle. Leur retrait n'est pas une refonte de structure,
  et les sélecteurs génériques `[class*="card"]` et `[class*="panel"]` qui les accompagnent touchent des éléments réels.
- **`field-label`, `demo-label`, `text-button` → `pages/tableau-de-bord.css`** : utilisés uniquement dans le bandeau
  robot et l'en-tête du tableau de bord.
- **Règles CSS ajoutées (structure multi-pages uniquement)** : `body[data-garde]{visibility:hidden}` (garde sans
  affichage furtif) ; `a.nav-link{text-decoration:none;letter-spacing:normal}` et
  `a.text-button{text-decoration:none;letter-spacing:normal;padding:1px 6px;text-align:center}`. Ces dernières
  redonnent aux liens les valeurs par défaut des anciens `<button>` (écart mesuré sur les styles calculés, puis
  rendu identique au pixel près).
- **Version de cache sur les `import`** : `?v=20261112-3` figure aussi dans chaque `import` relatif. Sinon un
  navigateur pourrait garder un module périmé. La valeur doit être la même partout : un module importé sous
  deux URL différentes serait chargé deux fois.
- **Garde** : `exigerSession` est appelé en tête de chaque script de page ; le rendu démarre en fin de module.
  Une session valide exige un jeton et un rôle, lu dans le jeton (`role`) sinon dans l'utilisateur mémorisé
  au login. L'accueil n'y redirige que dans ce cas, ce qui évite toute boucle de redirection.
- **Messages transmis** (`sessionStorage`, clé `roboagri_kin_message`) : « Bienvenue… » s'affiche à l'arrivée sur
  le tableau de bord puis est remplacé par « Données synchronisées… », comme avant. « Accès refusé… » s'affiche
  après le chargement, pour rester visible.

## 5. Blocs CSS (ancien `style.css` → nouvelles feuilles)

Découpage par script (listes de sélecteurs séparées par rôle, ordre d'origine conservé dans chaque feuille).
Contrôle : styles calculés de chaque élément (avec `::before`, `::after`, `::placeholder`), ancien CSS contre
nouvelles feuilles, sur chacune des 14 vues rendues avec leurs données. Mesures à 1280, 1000, 700 et 400 px et en
impression : **0 écart**.

744 règles de premier niveau après séparation des listes de sélecteurs :

| Fichier cible | Règles | Sélecteurs repris de l’ancien `style.css` (ordre d’origine ; ×N = nombre de règles, @… = dans un @media) |
|---|---|---|
| `css/base.css` | 38 | `:root` ×7, `*`, `html` ×2, `body` ×7, `button,input,select`, `button` ×2, `input:focus` ×3, `select,input,textarea`, `h1,h2,h3,h4,h5` ×2, `p,small`, `button:focus-visible,a:focus-visible,input:focus-visible,select:focus-visible,textarea:focus-visible`, `input,select,textarea` ×2, `textarea::placeholder`, `input:focus,select:focus,textarea:focus`, `hr`, `a`, `a:hover`, `canvas,svg`, `*,*::before,*::after @(prefers-reduced-motion:reduce)`, `input::placeholder,textarea::placeholder` |
| `css/mise-en-page.css` | 153 | `.app-shell`, `.sidebar` ×6, `.brand` ×3, `.brand-symbol`, `.brand-copy`, `.brand-copy strong` ×2, `.brand-copy small` ×3, `.nav-caption` ×3, `.navigation` ×2, `.nav-link` ×6, `.nav-link:hover` ×3, `.nav-link.active` ×6, `.nav-mark` ×2, `.nav-link.active .nav-mark` ×2, `.nav-separator`, `.sidebar-footer` ×3, `.footer-line` ×3, `.sidebar-footer strong`, `.sidebar-footer small` ×2, `.main-area` ×3, `.topbar` ×5, `.topbar-left,.topbar-right`, `.eyebrow` ×4, `.breadcrumb` ×2, `.topbar-right`, `.role-label` ×2, `.user-avatar` ×3, `.menu-toggle` ×3, `.page-container` ×2, `.page`, `.page.active`, `@keyframes appear`, `.page-heading` ×2, `.page-heading h1` ×4, `.page-description` ×2, `.content-grid`, `.main-footer` ×4, `.sidebar @(max-width:1100px)`, `.main-area @(max-width:1100px)`, `.page-container @(max-width:1100px)`, `.topbar @(max-width:1100px)`, `.sidebar @(max-width:760px)`, `.sidebar.open @(max-width:760px)`, `.main-area @(max-width:760px)`, `.topbar @(max-width:760px)`, `.menu-toggle @(max-width:760px)`, `.eyebrow @(max-width:760px)`, `.topbar-right @(max-width:760px)`, `.role-label @(max-width:760px)`, `.user-avatar @(max-width:760px)`, `.page-container @(max-width:760px)` ×2, `.page-heading @(max-width:760px)`, `.page-heading h1 @(max-width:760px)` ×3, `.main-footer @(max-width:760px)`, `.sidebar,.topbar,.main-footer @print`, `.main-area @print`, `.page-container @print`, `.page @print`, `.page.active @print`, `.page-heading @print`, `.brand-logo` ×3, `.brand-logo @(max-width:760px)`, `.logout-button` ×2, `.logout-button:hover`, `.logout-button @(max-width:760px)`, `.logout-button @print`, `.topbar,.main-footer`, `.nav-link::before`, `.nav-link.active::before`, `.page-description @(max-width:760px)`, `.nav-link @(max-width:760px)`, `.brand-copy small,.sidebar-footer small`, `.nav-caption,.eyebrow`, `.nav-separator,.sidebar-footer`, `.topbar select`, `.content,.page-content`, `.content-card`, `.topbar @(max-width:930px)`, `.topbar @(max-width:600px)`, `.topbar-right @(max-width:600px)`, `.role-label @(max-width:600px)`, `.main-area,.page-container,.page`, `.topbar,.menu-toggle,.user-avatar`, `.page-heading h1,.breadcrumb`, `.eyebrow,.page-description,.role-label`, `.current-user`, `.current-user strong`, `.current-user small`, `.current-user @(max-width:600px)`, `.app-shell[hidden],.nav-badge[hidden]`, `.nav-badge` |
| `css/composants.css` | 193 | `.section-kicker` ×5, `.role-select` ×2, `.panel-description` ×2, `.plain-tag,.status`, `.panel` ×6, `.panel-heading`, `.panel h2` ×5, `.panel-heading .section-kicker` ×2, `.chart-legend` ×4, `.chart-legend span`, `.legend-dot` ×4, `.legend-line` ×4, `.legend-line.upper` ×4, `.chart-footnote` ×4, `.button` ×2, `.button-primary` ×6, `.button-primary:hover` ×5, `.button-secondary:hover,.table-action:hover`, `.button-group`, `.table-toolbar` ×2, `.search-input`, `.search-input:focus` ×3, `.table-scroll`, `table`, `th` ×7, `td` ×6, `tbody tr:last-child td`, `tbody tr:hover` ×5, `.status` ×3, `.status-neutral`, `.table-action`, `.danger-text`, `.information-note` ×3, `.summary-rule`, `.assistant-panel`, `.assistant-heading`, `.assistant-mark` ×5, `.assistant-heading h2`, `.assistant-capabilities`, `.assistant-capabilities div`, `.assistant-capabilities strong`, `.assistant-capabilities p`, `.assistant-notice` ×2, `.toast` ×4, `.modal` ×3, `.modal::backdrop` ×3, `.modal form`, `.modal-heading`, `.modal-heading h2`, `.modal-close` ×2, `.modal label` ×2, `.modal input`, `.modal-actions`, `.modal-message` ×3, `.empty-row`, `.role-select @(max-width:760px)`, `.panel @(max-width:760px)`, `.table-toolbar @(max-width:760px)`, `.search-input @(max-width:760px)`, `.assistant-capabilities @(max-width:760px)`, `.button-group @(max-width:760px)`, `.button,.table-toolbar @print`, `.panel @print`, `.status,.plain-tag` ×3, `.summary-stat-row` ×2, `.summary-stat-row strong` ×3, `.search-input,.role-select,.modal input` ×2, `.button-secondary,.button,.table-action`, `.button,.table-action`, `.information-note,.assistant-notice` ×2, `.marker-two`, `.marker-three`, `.panel-description @(max-width:760px)`, `.compact-tables td`, `.card,.panel,.stat-card,.chart-card,.table-card,.section-card,.widget,.recommendation-card,.robot-card,.data-card,.form-card,.assistant-card`, `[class*="card"],[class*="panel"],[class*="widget"]`, `.card h1,.card h2,.card h3,.panel h1,.panel h2,.panel h3`, `.muted,.text-muted,.helper-text`, `.btn`, `.btn-primary,.primary-btn,.action-primary`, `.btn-primary:hover,.primary-btn:hover,.action-primary:hover`, `.btn-outline-primary,.btn-outline-success`, `.btn-outline-primary:hover,.btn-outline-success:hover`, `.form-control,.form-select`, `.form-control::placeholder`, `.form-control:focus,.form-select:focus`, `table,.table`, `.badge,.status-badge`, `.divider`, `.progress`, `.progress-bar`, `.alert`, `.chart-container`, `.plot,.field-scene,.farm-scene,.robot-scene,.chart-wrap`, `.panel,.button,.search-input,.table-action,.plain-tag,.status,.role-select`, `.panel h2,.panel h3,.zone-row-title,.zone-tile h3,.zone-tile strong,.detail-box b,.step b,.log-entry b`, `.section-kicker,.panel-description,.chart-legend,.chart-footnote,.robot-status,.progress-header,.zone-row-sub,.zone-tile small,.detail-box small,.step small,.log-entry p,.log-entry time,.chart-label`, `.search-input,.role-select`, `.search-input::placeholder`, `.button-secondary,.table-action`, `.modal h2,.modal-heading h2`, `.modal label,.modal .panel-description,.modal-message`, `.status.status-ok`, `.status.status-warn`, `.status.status-bad`, `.summary-stat-row span`, `.modal textarea` |
| `css/accueil.css` | 65 | `.login-dialog` ×4, `.login-dialog::backdrop` ×3, `.login-card`, `.login-brand`, `.login-brand img`, `.login-brand div`, `.login-brand strong`, `.login-brand small`, `.login-card h1`, `.login-intro`, `.login-card label` ×4, `.login-card input,.login-card select` ×3, `.login-card input:focus,.login-card select:focus` ×2, `.login-submit`, `.login-disclaimer` ×4, `.login-card @(max-width:760px)`, `.login-dialog @print`, `.login-brand strong,.login-card h1` ×2, `.login-card h1,.login-brand strong`, `.login-brand small,.login-intro,.login-card label`, `.login-message`, `.login-message[hidden]`, `.landing[hidden],.landing-card[hidden],.request-success[hidden]`, `.landing`, `.landing-header`, `.landing-brand`, `.landing-brand strong`, `.landing-brand small`, `.landing-health`, `.landing-health.is-ok`, `.landing-health.is-down`, `.landing-main`, `.landing-intro h1`, `.landing-lead`, `.landing-features`, `.landing-features li`, `.landing-features strong`, `.landing-features span`, `.landing-actions`, `.landing-actions .button`, `.landing-card`, `.landing-card h2`, `.landing-card textarea`, `.link-button`, `.request-success`, `.landing-footer`, `.landing-main @(max-width:900px)`, `.landing-header,.landing-footer @(max-width:900px)`, `.landing-features @(max-width:600px)`, `.landing-intro h1 @(max-width:600px)` |
| `css/pages/etalonnage.css` | 11 | `.calibration-grid`, `.formula-panel` ×2, `.formula` ×2, `.formula>span` ×2, `.calibration-grid @(max-width:1100px)`, `.formula,.formula>span`, `.seuil-input`, `.seuil-input:disabled` |
| `css/pages/mesures.css` | 34 | `.measurement-chart-panel`, `.measurement-chart-layout`, `.measurement-chart`, `.measurement-scale`, `.measurement-track` ×2, `.measurement-band`, `.band-high` ×2, `.band-middle` ×2, `.band-low` ×2, `.measurement-marker`, `.marker-one`, `.measurement-legend`, `.measurement-legend>div`, `.legend-swatch`, `.swatch-low`, `.swatch-mid`, `.swatch-high`, `.measurement-legend span`, `.measurement-legend strong` ×2, `.measurement-legend small`, `.measurement-chart-layout @(max-width:760px)`, `.measurement-chart @(max-width:760px)`, `.measurement-track @(max-width:760px)`, `.measurement-scale span`, `.measurement-legend small,.measurement-legend span small`, `.measurement-scale.dynamic-scale`, `.measurement-scale.dynamic-scale span`, `.measurement-band[hidden]`, `.gauge-zone-picker` |
| `css/pages/missions.css` | 10 | `.robot-note` ×5, `.zone-picker`, `.zone-picker legend`, `.checkbox-grid`, `.check-chip`, `.check-chip input` |
| `css/pages/parametres.css` | 4 | `.settings-field`, `.settings-field input`, `.settings-check`, `.settings-check input` |
| `css/pages/parcelles.css` | 2 | `#parcelTable`, `#parcelTable td:last-child` |
| `css/pages/rapports.css` | 64 | `.reports-grid`, `.bar-chart` ×3, `.bar-axis` ×3, `.bar-chart-area` ×2, `.bar-grid` ×2, `.bar-grid i` ×3, `.bar-column` ×3, `.bar-column b` ×4, `.report-number` ×4, `.report-caption` ×3, `.reports-grid @(max-width:1100px)`, `.bar-column b @(max-width:420px)`, `.bar-column strong` ×3, `.bar-column span` ×2, `.report-chart-panel`, `.report-summary-note`, `.bar-chart @(max-width:760px)`, `.bar-axis @(max-width:760px)`, `.bar-chart-area @(max-width:760px)`, `.decision-chart-layout`, `.decision-donut`, `.decision-donut:before` ×2, `.decision-donut>div`, `.decision-donut strong` ×2, `.decision-donut span` ×2, `.decision-legend`, `.decision-legend>div`, `.decision-legend strong`, `.decision-dot`, `.decision-low`, `.decision-mid`, `.decision-high`, `.decision-chart-layout @(max-width:760px)`, `.decision-donut @(max-width:760px)`, `.report-card`, `.report-panel`, `.report-number,.bar-column`, `.bar-column strong,.bar-column span,.bar-axis span`, `.decision-legend strong,.decision-legend span`, `.bar-column small` |
| `css/pages/robots.css` | 14 | `.robot-profile`, `.robot-profile-head`, `.robot-emblem` ×5, `.robot-profile-head .status`, `.robot-specs`, `.robot-specs div`, `.robot-specs small` ×2, `.robot-specs strong`, `.robot-specs @(max-width:760px)` |
| `css/pages/tableau-de-bord.css` | 152 | `.demo-label` ×4, `.metric-grid`, `.metric` ×5, `.metric-name` ×2, `.metric strong` ×4, `.metric small`, `.robot-strip` ×5, `.robot-ident`, `.robot-indicator` ×4, `.robot-ident div,.robot-detail`, `.robot-ident small,.field-label`, `.robot-ident strong,.robot-detail strong`, `.robot-detail`, `.text-button` ×4, `.dashboard-grid`, `.line-chart-wrap` ×3, `.line-chart` ×3, `.axis`, `.grid-lines line` ×4, `.chart-y-labels text,.chart-x-labels text` ×3, `.chart-x-labels text` ×2, `.threshold-low` ×5, `.threshold-high` ×5, `.chart-area-line` ×5, `.chart-points circle` ×5, `.activity-list`, `.activity-list li` ×4, `.activity-list li:last-child`, `.activity-time` ×4, `.activity-list strong` ×2, `.activity-list small` ×2, `.dashboard-grid @(max-width:1100px)`, `.metric-grid @(max-width:1100px)`, `.metric-grid @(max-width:760px)`, `.metric @(max-width:760px)`, `.metric strong @(max-width:760px)`, `.robot-strip @(max-width:760px)`, `.robot-detail @(max-width:760px)`, `.text-button @(max-width:760px)`, `.line-chart @(max-width:760px)` ×2, `.line-chart-wrap @(max-width:760px)`, `.metric-grid @(max-width:420px)`, `.metric-name @(max-width:420px)`, `.robot-detail @(max-width:420px)`, `.robot-ident @(max-width:420px)`, `.robot-strip @(max-width:420px)`, `.demo-label @(max-width:420px)`, `.text-button @print`, `.metric @print`, `.metric:nth-child(2)`, `.metric:nth-child(3)`, `.metric:nth-child(4)`, `.chart-panel` ×2, `.chart-area-fill` ×3, `.chart-zone-high` ×4, `.chart-zone-mid` ×4, `.chart-zone-low` ×4, `.threshold-label` ×3, `.chart-panel @(max-width:760px)` ×2, `.metric:after`, `.metric:nth-child(2):after` ×2, `.metric:nth-child(3):after` ×2, `.metric:nth-child(4):after`, `.chart-value-labels text` ×4, `.activity-list li:before`, `.metric,.robot-strip`, `.metric:after,.metric:nth-child(4):after`, `.metric:nth-child(2),.metric:nth-child(3),.metric:nth-child(4)`, `.metric small,.robot-ident small,.field-label`, `.robot-detail strong,.robot-ident strong`, `.metric-card`, `.metric,.robot-strip,.demo-label,.chart-panel`, `.robot-ident strong,.robot-detail strong,.metric strong,.activity-list strong`, `.metric-name,.metric small,.robot-ident small,.field-label,.activity-time,.activity-list small`, `.chart-x-labels text,.chart-y-labels text,.threshold-label`, `.robot-indicator.indicator-off` |
| **supprimée** (sans effet, voir §4) | 4 | `.report-summary` ×2, `.activity-panel`, `.robot-profile,.users-panel` |

## 6. Captures avant/après

Captures pleine page de l'ancien et du nouveau frontend (Chrome headless, mêmes données) :
`/private/tmp/claude-501/-Users-pacifiquewangi-kin-agri-tech/57cf793c-de9a-41e3-8a41-58ae35215ba8/scratchpad/captures/`
(`avant/`, `apres/` à 1280 px ; `avant-400/`, `apres-400/` à 400 px). Comparaison pixel par pixel : les 16 vues
(accueil, accueil avec connexion, accueil avec demande, 13 pages) sont **identiques** aux deux largeurs.
