# Rapport d'Audit : Interface Frontend RoboAgri-Kin — Éléments Factices, Manquants et Impacts Backend

**Projet** : RoboAgri-Kin (`frontend`)
**Date** : 12 Novembre 2026
**Auteur** : Ingénieur Full-Stack & Backend Rust
**Déclencheur** : retour utilisateur après démo — « pas de bouton de déconnexion », « les utilisateurs peuvent changer de casquette alors que non »

---

## 1. Corrections appliquées immédiatement dans cette session

### 1.1. Sélecteur de rôle libre retiré (faille d'honnêteté de l'interface)
**Avant** : un menu « Profil de démonstration » dans la barre supérieure permettait à **n'importe quel utilisateur connecté** de se faire passer pour Administrateur, Agronome ou Opérateur, en changeant librement `state.role` côté client. Le formulaire de connexion demandait même un « Profil demandé » distinct des identifiants réels.
**Problème** : le backend ne connaît que **2 rôles réels** (`administrateur`, `gestionnaire`) — « Agronome » et « Opérateur » n'ont jamais existé côté serveur, c'était une distinction purement visuelle inventée par le frontend, non vérifiée nulle part. Un compte `gestionnaire` pouvait ainsi s'afficher des pages et boutons réservés à un rôle plus privilégié, en pur mensonge d'interface (sans compromettre la sécurité réelle, le backend aurait de toute façon refusé les actions non autorisées, mais l'interface affichait des capacités fictives).
**Correction** :
- Suppression du sélecteur de rôle dans la barre supérieure et dans le formulaire de connexion.
- Le rôle affiché (`Administrateur` ou `Gestionnaire`) provient désormais **exclusivement** de la réponse de `POST /api/auth/login`, non modifiable ensuite.
- Fusion des permissions `Agronome`/`Opérateur` en un seul rôle `Gestionnaire` dans la table `permissions` et tous les attributs `data-roles` du HTML.
- Affichage à la place : le nom réel et le rôle réel de l'utilisateur connecté (`#currentUserLabel`).

### 1.2. Bouton de déconnexion rendu visible
Un bouton de déconnexion existait déjà (`#logoutBtn`, libellé « Quitter »), fonctionnel mais peu visible/explicite — d'où le retour « il n'y en a pas ». Renommé « ⏻ Déconnexion », mis en avant dans la barre supérieure. Il vide maintenant aussi l'état en mémoire (`clearSessionState()`) pour qu'aucune donnée de la session précédente ne reste affichée un instant avant la réouverture de la modale de connexion — utile sur un poste partagé.

### 1.3. Bouton « Annuler » d'intervention retiré (fonctionnalité fictive)
Le tableau des interventions d'irrigation affichait un bouton « Annuler » réservé au rôle « Opérateur », qui changeait le statut en mémoire et dans `localStorage` **uniquement** — **le backend n'a aucun endpoint de modification ou de suppression pour `/api/arrosages-manuels`** (`GET`/`POST` seulement). Au rechargement ou à la prochaine synchronisation API, l'« annulation » disparaissait silencieusement. Ce bouton trompeur a été retiré ; la note explicative de la page a été corrigée en conséquence.

Ces 3 corrections sont purement frontend, vérifiées dans le navigateur (cycle connexion/déconnexion/reconnexion), aucun impact backend, aucune régression sur les 29 tests du backend (non touché).

---

## 2. Analyse complète — ce qui n'a pas besoin d'être affiché (éléments factices, trompeurs ou obsolètes)

| # | Élément | Page | Problème | Recommandation |
| :-: | :--- | :--- | :--- | :--- |
| 1 | Graphique SVG hebdomadaire d'humidité | Tableau de bord | Entièrement statique (« Valeurs illustratives »), jamais connecté bien que `GET /api/rapports/historique-mesures` existe et soit déjà utilisé ailleurs | Le connecter réellement (comme le graphique mensuel des missions) ou le retirer pour une démo |
| 2 | Légende « Mesures reçues · Exemple de données » | Tableau de bord | Le compteur affiche la vraie valeur, mais la légende sous le chiffre ment encore | Corriger le texte en « Donnée en temps réel » |
| 3 | Jauge d'étalonnage « illustrative » | Mesures et recommandations | Bandes de couleur statiques, non connectées aux vrais seuils de la zone sélectionnée | Soit la rendre dynamique par zone, soit retirer la mention « illustratif » une fois les vrais seuils branchés |
| 4 | Mention « (données de démonstration) » sous le donut de décisions | Rapports | Le donut calcule déjà les vraies données (`renderMeasurements`) — le texte résiduel est faux | Retirer la mention |
| 5 | Formulaire de capteur : « L'enregistrement est local en démonstration » | Capteurs | Le formulaire appelle déjà `POST /api/capteurs` réellement | Corriger le texte |
| 6 | Panneau « État de communication » : « Transmission : Non connectée » | Capteurs | En contradiction directe avec le tableau juste au-dessus qui affiche les vrais capteurs « Connecté » | Rendre dynamique ou retirer |
| 7 | Page « Paramètres » : « Base de données : En attente de l'API », « Robot : non connecté », « Mode des données : Démo locale » | Paramètres | Trois affirmations fausses, codées en dur, jamais mises à jour alors que l'app est connectée en mode API depuis la précédente conciliation | Rendre ces lignes dynamiques (lire l'état réel) ou les retirer |
| 8 | Identifiants admin pré-remplis en clair dans le formulaire de connexion (`value="admin"` / `value="AdminPassword123!"`) | Connexion | Pratique en démo, mais ne doit jamais partir ainsi en production — n'importe qui ouvrant la page voit le mot de passe admin | Retirer les valeurs pré-remplies avant toute mise en ligne hors démo interne |
| 9 | Page « Assistant intelligent » | Menu principal | Maquette 100 % déclarative, aucune fonctionnalité réelle, aucune route backend prévue au cahier des charges connu | À retirer du menu principal tant qu'aucun développement n'est prévu, ou déplacer en « bientôt disponible » clairement marqué hors navigation principale |
| 10 | Page « Robot ROBO-01 » figée sur un seul robot | Robot | Le backend gère réellement 2 robots (`RoboAgri-01`, `RoboAgri-02`), l'UI n'en affiche qu'un, nom en dur partout (nav, titres) | Généraliser à la liste réelle des robots (le branchement API existe déjà pour un robot, il suffit d'itérer) |
| 11 | Formule d'étalonnage affichée sans donnée réelle (`r_sec`, `r_humide`) | Étalonnage | Formule correcte mais aucune valeur réelle affichée, aucune entité `ETALONNAGE` côté backend pour l'alimenter | Voir section 4 (impact backend) |
| 12 | Bouton « Imprimer » (Rapports) | Rapports | Fonction `window.print()` basique du tableau DOM visible, pas une vraie mise en page imprimable | Mineur — à confirmer si un vrai rapport imprimable est attendu |
| 13 | Export CSV « fait maison » (scraping DOM) | Rapports | Un export serveur plus complet existe déjà (`GET /api/rapports/export?format=csv`), non utilisé | Basculer dessus pour un export fiable et complet (voir section 4) |

---

## 3. Analyse complète — ce qui manque dans le frontend

| # | Manque | Impact | Donnée déjà disponible côté backend ? |
| :-: | :--- | :--- | :-: |
| 1 | Déconnexion réelle visible et explicite | Corrigé dans cette session (§1.2) | — |
| 2 | Identité/rôle réel affiché au lieu d'un sélecteur libre | Corrigé dans cette session (§1.1) | — |
| 3 | Changement de son propre mot de passe | Un utilisateur ne peut jamais changer son mot de passe depuis l'UI | **Non pour un Gestionnaire** — `PUT /api/utilisateurs/:id` accepte bien un nouveau mot de passe, mais l'endpoint est réservé `AdminUser` : un Gestionnaire ne peut appeler cette route ni pour lui-même ni pour personne d'autre. Seul un Administrateur peut aujourd'hui réinitialiser un mot de passe |
| 4 | Désactivation/suppression d'un compte utilisateur | La page Utilisateurs ne permet que la création | **Non** — aucune colonne `actif` sur `utilisateurs`, voir §4 |
| 5 | Détail des étapes de mission en direct (zone par zone) | L'UI n'affiche que le statut global de la mission | **Oui** — `GET /api/missions/:id` renvoie déjà `etapes` avec statut par étape |
| 6 | Historique des modifications de seuils visible | Aucun écran n'affiche l'audit des seuils | **Oui** — `GET /api/journal/seuils` existe, jamais consommé |
| 7 | Message explicite de session expirée | À l'expiration du jeton JWT (401), l'utilisateur voit juste un message d'erreur générique d'un appel qui a échoué, pas « Session expirée, reconnectez-vous » | — frontend uniquement |
| 8 | Indicateur de robot multiple (sélecteur) | Un seul robot visible malgré 2 enregistrés | **Oui** — voir item 10 du tableau précédent |

---

## 4. Conséquences côté backend

| Changement souhaité | Backend à modifier ? | Détail |
| :--- | :-: | :--- |
| Supprimer le faux sélecteur de rôle | **Non** | Déjà fait, purement frontend — le backend faisait déjà autorité |
| Distinguer réellement Agronome/Opérateur si cette distinction doit redevenir réelle | **Oui** | Ajouter un vrai rôle en base (`CHECK` sur `utilisateurs.role`) + RBAC Rust dédié ; sinon la laisser disparue comme fait dans cette session (recommandé, car hors cahier des charges connu à 2 rôles) |
| Afficher le nom/rôle réel de l'utilisateur connecté | **Non** | Déjà renvoyé par `POST /api/auth/login` |
| Annulation réelle d'une intervention manuelle | **Oui** | Ajouter une colonne `statut` sur `arrosages_manuels` + un endpoint `PUT`/`PATCH /api/arrosages-manuels/:id` |
| Désactivation d'un compte utilisateur | **Oui** | Ajouter une colonne `actif` sur `utilisateurs` + endpoint de bascule |
| Changement de mot de passe personnel (par un Gestionnaire, pour lui-même) | **Oui** | `PUT /api/utilisateurs/:id` accepte déjà un nouveau mot de passe mais est réservé `AdminUser` ; il faut soit assouplir la règle pour permettre à un utilisateur de modifier son propre compte, soit ajouter un endpoint dédié `PUT /api/utilisateurs/moi` |
| Graphique hebdomadaire réel | **Non** | `GET /api/rapports/historique-mesures` déjà disponible, filtrage par date à ajouter côté frontend uniquement |
| Export CSV via le serveur plutôt que le DOM | **Non** | `GET /api/rapports/export?format=csv` déjà disponible |
| Historique des seuils visible | **Non** | `GET /api/journal/seuils` déjà disponible |
| Étapes de mission détaillées | **Non** | Déjà renvoyées par `GET /api/missions/:id` |
| Multi-robot sur la page Robot | **Non** | Le backend gère déjà 2 robots (`GET /api/robot/status?robot_id=`) |
| Entité Étalonnage réelle (formule r_sec/r_humide) | **Oui** | Aucune table backend pour cela — chantier à part entière (déjà noté dans `rapport-conciliation-db-backend.md`, correspond à la table `ETALONNAGE` de `robo.db`, jamais portée côté backend) |

---

## 5. Priorisation suggérée pour la suite

1. **Fait** (session précédente) : honnêteté de l'interface (rôle réel, déconnexion, suppression du faux bouton Annuler d'intervention).
2. **Fait** (cette session) : branchement des 5 endpoints déjà prêts côté backend — voir section 6.
3. **Fait** (cette session) : corrections de texte rapides — voir section 7.
4. **Reste à faire, sans backend** : jauge d'étalonnage de la page Mesures (toujours illustrative, nécessite un vrai branchement par zone), retrait ou mise à l'écart de la page Assistant, retrait des identifiants admin pré-remplis avant toute diffusion externe du frontend.
5. **Nécessite du backend** : désactivation de compte, annulation réelle d'intervention/mission, entité Étalonnage.

---

## 6. Branchements réalisés (endpoints déjà prêts côté backend)

| Fonctionnalité | Détail |
| :--- | :--- |
| Graphique hebdomadaire d'humidité (Tableau de bord) | Connecté à `GET /api/rapports/historique-mesures?limite=7` ; le tracé SVG (ligne, points, étiquettes) est désormais généré dynamiquement à partir des mesures réelles, avec un état vide honnête si aucune mesure n'existe |
| Historique des modifications de seuils | Nouveau panneau « Journal des modifications » (page Étalonnage) connecté à `GET /api/journal/seuils`, affichant zone, auteur, anciennes/nouvelles valeurs et date |
| Étapes de mission détaillées | Le bouton « Consulter » d'une mission appelle désormais `GET /api/missions/:id` et affiche le statut réel de chaque étape (zone, parcelle, culture, statut) ainsi que les incidents liés |
| Export CSV serveur | Nouveau bouton « Rapport consolidé (serveur) » appelant `GET /api/rapports/export?format=csv` (synthèse + mesures + incidents), en complément de l'export CSV par tableau déjà existant (conservé, car il couvre des jeux de données différents : missions, interventions) |
| Multi-robot (page Robots) | La page, auparavant figée sur un seul robot (« ROBO-01 »), liste désormais tous les robots réellement enregistrés. **Ajout backend minimal nécessaire** : le backend n'avait aucun endpoint de liste — `GET /api/robots` a été ajouté ([`src/routes/robot.rs`](file:///Users/pacifiquewangi/kin_agri_tech/src/routes/robot.rs)), testé (`test_liste_des_robots_disponibles` dans `tests/mission_tests.rs`), portant la suite à **30/30 tests** |

Un défaut a été corrigé au passage : le lien « Voir la fiche → » du bandeau robot du tableau de bord pointait par erreur vers la page Utilisateurs (`data-go="users"`) au lieu de la page Robots.

---

## 7. Corrections de texte effectuées

| Emplacement | Avant | Après |
| :--- | :--- | :--- |
| Tableau de bord, métrique « Mesures reçues » | « Exemple de données » | « Donnée en temps réel » |
| Tableau de bord, bandeau de mode | « Données de démonstration » (texte figé un court instant avant chargement) | « Connexion en cours… » puis « Connecté à l'API Axum » |
| Rapports, donut de décisions | « Répartition illustrative », « Graphique illustratif », « (données de démonstration) » | Libellés reflétant des données réelles calculées côté serveur |
| Capteurs, formulaire d'ajout | « L'enregistrement est local en démonstration » | « Le capteur est enregistré dans l'inventaire du serveur » |
| Capteurs, panneau « Suivi technique » | « Transmission : Non connectée », « Historique : À alimenter » (en contradiction avec le tableau au-dessus) | Valeurs dynamiques (`#sensorsConnectedCount`, `#sensorsTransmission`, `#sensorsHistoryNote`) calculées depuis l'inventaire réel |
| Capteurs, note d'information | Mention d'états « de démonstration » | Mention des états réels du serveur |
| Paramètres | « Démo locale », « En attente de l'API », « ROBO-01 · non connecté » | « API connectée (Axum) », « SQLite, connectée », nombre réel de robots et de robots connectés (`#settingsRobotsStatus`) |
| Mesures, étiquette du tableau | « Données de démonstration » | « Mesures reçues du serveur » |
| Zones, étiquette du tableau | « Données locales de démonstration » | « Référentiel agricole » |

Toutes ces corrections ont été vérifiées en direct dans le navigateur après rechargement, console sans erreur.
