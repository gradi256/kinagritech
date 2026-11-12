# Rapport d'Audit Approfondi : Données Codées en Dur, Analyse Bidirectionnelle des Écarts Frontend / Backend et Clarification sur la Base de Données

**Projet** : ROBOAGRI-KIN — Plateforme de Gestion Agricole & Robotique (UCC)  
**Auteur** : Ingénieur Système Full-Stack & Backend Rust  
**Date d'émission** : 09 Novembre 2026  
**Document** : `rapport-analyse-ecarts-donnees-frontend-backend.md`  
**Statut** : Version Finale Consolidée  

---

## 1. Contexte et Clarification Préliminaire

### 1.1. Objectif du Présent Rapport
Ce document a pour vocation d'analyser en profondeur l'état des données du frontend (`RoboAgri-KIN`), d'identifier l'ensemble des valeurs et graphiques statiques codés en dur (*hardcoded*), de dresser une matrice bidirectionnelle des écarts fonctionnels (ce que possède le frontend sans correspondance backend, et inversement), et d'apporter une clarification essentielle sur l'utilisation actuelle de SQLx par rapport à la base de données finale du projet.

> [!IMPORTANT]
> **Pas de retour en arrière** : Conformément aux directives, la conciliation déjà établie en Mode API (`DATA_MODE = "api"`) est strictement conservée. Aucune régression n'a été introduite.

### 1.2. Clarification Essentielle : SQLx et la Base de Données
Une précision technique fondamentale doit être apportée concernant la mention récurrente de **SQLx** et de **SQLite** dans les modules backend précédents :
1. **Ce qui a été fait** : Le backend Rust (`kin_agri_tech`) a utilisé le pilote SQLx avec un moteur SQLite local et en mémoire (`sqlite::memory:`) comme **harnais d'intégration, de test et de validation logique**. Ce dispositif autonome a permis de vérifier avec une rigueur absolue les 28 tests d'intégration, les contrats d'API, le hachage Argon2id, les tokens JWT et les contraintes relationnelles ACID sans dépendre d'un serveur externe.
2. **Ce qui n'est pas de notre ressort** : **La base de données de production définitive n'est pas encore reliée**. Son infrastructure matérielle, son hébergement serveur et son déploiement ne relèvent pas de notre équipe de développement, mais de l'équipe d'infrastructure réseau/base de données dédiée.
3. **Conséquence** : Lors de la bascule en mode API connectée, le backend s'exécute sur une base vierge fraîchement initialisée (contenant uniquement le compte administrateur d'amorçage et les 2 fiches robots). C'est la raison pour laquelle les tableaux dynamiques affichent désormais légitimement **0 enregistrement**, les données simulées du navigateur ayant laissé la place aux données réelles du serveur.

---

## 2. Inventaire Exhaustif des Données Codées en Dur (*Hardcoded*) dans le Frontend

Une inspection minutieuse ligne par ligne de [`index.html`](file:///Users/pacifiquewangi/kin_agri_tech/frontend/index.html) et de [`script.js`](file:///Users/pacifiquewangi/kin_agri_tech/frontend/script.js) révèle la présence de multiples îlots de données statiques intégrées directement dans le code source HTML/JS :

### 2.1. Onglet « Tableau de bord » (`page-dashboard`)
1. **Bandeau de synthèse Robot (`.robot-strip`)** :
   * **Identifiant robot** : `ROBO-01` codé en dur dans le HTML.
   * **État opérationnel** : `<strong class="status status-neutral">À vérifier</strong>` fixé en dur.
   * **Horodatage d'activité** : `03/11/2026 · 09:42` inscrit directement dans le DOM, ne s'actualisant pas avec les mesures réelles.
   * **Statut équipement** : `1 robot configuré` statique.
2. **Graphique SVG Hebdomadaire d'Humidité (`.line-chart-wrap svg`)** :
   * **Points de données graphiques** : 7 points SVG fixes (`circle cx="..." cy="..."`) représentant les valeurs `[35, 47, 38, 63, 55, 79, 69]` pour les jours `Lun. à Dim.`.
   * **Tracés SVG** : Le chemin de remplissage dégradé (`.chart-area-fill`) et la courbe (`.chart-area-line`) sont des chemins vectoriels cubiques prédéfinis (`path d="M92 180 C125 164..."`), totalement déconnectés des mesures réelles enregistrées en base.
   * **Lignes de seuils** : Deux droites statiques fixées arbitrairement à `y=109` (seuil 70) et `y=191` (seuil 30).
3. **Journal d'activité récente (`.activity-list`)** :
   * Liste HTML non dynamique comportant 4 entrées figées :
     * `09:42` — *Mesure reçue (Zone 02 · ROBO-01)*
     * `08:15` — *Mission terminée (Parcelle A · ROBO-01)*
     * `Hier` — *Incident signalé (Perte de connexion · ROBO-01)*
     * `Hier` — *Intervention enregistrée (Zone 01)*

### 2.2. Onglet « Mesures et recommandations » (`page-measurements`)
1. **Jauge d'étalonnage illustrative (`.measurement-chart`)** :
   * Les bandes colorées (`band-high`, `band-middle`, `band-low`) et les graduations `100, 70, 50, 30, 0` sont fixées dans le balisage HTML.
   * La légende mentionne explicitement : *« Les repères sont illustratifs. Les décisions réelles dépendront des mesures valides enregistrées et des seuils confirmés après étalonnage. »*

### 2.3. Onglet « Rapports et statistiques » (`page-reports`)
*(Zone spécifiquement soulignée par l'utilisateur)*
1. **Graphique en barres des missions réalisées (`.bar-chart`)** :
   * Les 6 colonnes mensuelles sont gravées en dur dans le balisage HTML :
     * **Juin** : 7 missions (hauteur CSS `35%`)
     * **Juillet** : 10 missions (hauteur CSS `52%`)
     * **Août** : 13 missions (hauteur CSS `67%`)
     * **Septembre** : 9 missions (hauteur CSS `48%`)
     * **Octobre** : 16 missions (hauteur CSS `80%`)
     * **Novembre** : 12 missions (hauteur CSS `61%`)
   * Note en bas de graphique : *« Données fictives de démonstration, à remplacer par les missions réellement enregistrées. »*
2. **Indicateur récapitulatif d'arrosage (`.report-summary`)** :
   * Valeur initiale statique : `18 interventions enregistrées`.
   * Labels fixes : `Robot concerné : ROBO-01` et `Suivi : Irrigation`.

### 2.4. Onglet « Étalonnage et seuils » (`page-calibration`)
1. **Tableau des seuils initiaux** :
   * 3 lignes figées en HTML :
     * *Inférieur à 30* $\rightarrow$ Humidité insuffisante $\rightarrow$ Recommandation enregistrée
     * *De 30 à 70* $\rightarrow$ Zone intermédiaire $\rightarrow$ Aucune action
     * *Supérieur à 70* $\rightarrow$ Humidité suffisante $\rightarrow$ Aucune action
2. **Formule mathématique affichée** :
   * Formule brute affichée sous forme textuelle : $I = 100 \times \frac{r - r_{sec}}{r_{humide} - r_{sec}}$. Aucun paramètre d'étalonnage dynamique n'est éditable ni relié au backend.

### 2.5. Onglet « Capteurs » (`page-sensors`)
1. **Tableau d'inventaire technique** :
   * Capteurs fictifs définis dans `initialState` : `CAP-001` (Humidité du sol) et `CAP-002` (Distance / obstacle).
   * Panneau de suivi technique statique : `Robot associé : ROBO-01`, `Transmission : Non connectée`, `Historique : À alimenter`.

### 2.6. Onglet « Robot ROBO-01 » (`page-robot`)
1. **Fiche technique et état opérationnel** :
   * `Contrôleur prévu : ESP32`, `Communication : HTTP / JSON (à valider)`, `Connexion : Non connectée`.
   * Valeurs simulées : `Batterie : Non renseignée`, `Position : Non renseignée`, `Dernier signal : Non disponible`.

### 2.7. Onglet « Assistant intelligent » (`page-assistant`)
* Écran entièrement déclaratif simulant les futures capacités d'une IA (Analyse des mesures, Repérage des anomalies, Explication des recommandations, Synthèse des rapports).
* Aucune liaison serveur ni modèle IA n'est connecté.

---

## 3. Analyse Bidirectionnelle des Écarts (Diff / Gap Analysis)

### 3.1. Ce que le Frontend possède que le Backend n'a pas

Le frontend RoboAgri-KIN a été conçu avec une vision orientée utilisateur et prospective. Il comporte plusieurs concepts et vues pour lesquels le backend ne fournit actuellement aucun point d'accès API :

| Composant / Donnée Frontend | Description dans l'Interface | Manque Côté Backend | Impact Technique |
| :--- | :--- | :--- | :--- |
| **Graphique Mensuel des Missions** | Histogramme montrant l'évolution sur 6 mois (Juin à Nov). | Aucun endpoint d'agrégation temporelle mensuelle (`/api/rapports/missions-mensuelles`). | Le backend stocke la date brute (`date_creation`), mais ne propose pas de requête SQL avec `GROUP BY strftime('%Y-%m', date_creation)`. |
| **Télémétrie en temps réel du Robot** | Affichage de la batterie, position géoréférencée, force du signal Wi-Fi. | La table `robots` ne stocke que `{id, nom, code_serie, actif}`. Aucun champ pour la batterie ni la position. | L'endpoint `/api/robot/heartbeat` ne persiste pas de coordonnées spatiales ni d'état de charge énergétique. |
| **Référentiel Matériel des Capteurs** | Page d'inventaire des sondes (`CAP-001`, type, état de connexion). | Aucune table `capteurs` en base. Le champ `capteur_id` dans la table `mesures` est un simple texte libre (`VARCHAR`). | Impossible d'enregistrer, de lister ou de décommissionner des capteurs physiquement distincts côté backend. |
| **Journal d'Activités Récentes Unifié** | Fil d'actualité chronologique unifié (mesures, missions, incidents, arrosages). | Le backend sépare strictement ses tables (`mesures`, `missions`, `incidents`, `arrosages_manuels`). | Pas d'endpoint unifié de type `/api/activites-recentes` réalisant l'union triée des 4 sources. |
| **Variables d'Étalonnage Physique** | Formule de normalisation avec résistances sèche ($r_{sec}$) et humide ($r_{humide}$). | Le backend stocke des seuils de décision (`valeur_basse`, `valeur_haute`), mais pas les constantes d'étalonnage brutes de la sonde. | Le calcul d'indice est actuellement fait soit côté robot ESP32, soit transmis déjà calculé. |
| **Module Assistant Intelligent** | Page d'assistance conversationnelle et de synthèse IA. | Aucun service ni route d'inférence LLM côté backend Axum. | Reste une maquette visuelle sans moteur décisionnel connecté. |
| **Préférences d'Application** | Configuration locale (`appName`, `institution`, mode compact). | Pas de table de configuration globale ou de préférences utilisateur en base. | Les données restent cantonnées au `localStorage` du navigateur. |

---

### 3.2. Ce que le Backend possède que le Frontend n'a pas (ou n'exploite pas)

Le backend Rust `kin_agri_tech` implémente des mécanismes avancés de sécurité, de traçabilité et de tolérance aux pannes qui ne sont pas visualisés par l'interface :

| Fonctionnalité Backend Axum | Règle Métier & Diagramme de Séquence | État d'Intégration Frontend | Valeur Ajoutée Inexploitée |
| :--- | :--- | :--- | :--- |
| **Contrat ESP32 & Anti-Doublons Idempotent** | Filtrage sur le triptyque `(robot_id, boot_id, numero_sequence)` (SQ12, SQ14, SQ16). | Totalement absent de l'UI frontend. | Le frontend ne permet pas de visualiser les acquittements réseau, les numéros de séquence ni les retransmissions Wi-Fi. |
| **Journal d'Audit des Seuils (Historique)** | Table `historique_seuils` et endpoint `GET /api/journal/seuils` (SQ09). | Non exploité par l'UI. | Le backend trace chaque modification de seuil (qui a modifié, quand, ancienne vs nouvelle valeur), mais l'UI n'a pas d'écran pour ce journal. |
| **Étalonnage Dynamique par Zone** | Endpoints `POST /api/seuils` et `PUT /api/seuils/:zone_id` (SQ03). | L'UI affiche une table statique 30/70. | Le backend sait appliquer des seuils personnalisés par zone/culture, mais l'UI ne propose aucun formulaire de réglage par zone. |
| **Export Consolidé Serveur CSV/JSON** | Endpoint `GET /api/rapports/export?format=csv` (SQ04). | L'UI exporte en CSV via scraping DOM JavaScript côté client. | Le serveur génère des exports officiels complets non tronqués par la pagination du navigateur. |
| **Gestion Fine des Étapes de Mission** | Table `etapes_missions` avec statut par étape (`en_attente`, `en_cours`, `validee`, `echouee`) (SQ07, SQ10). | L'UI affiche uniquement le statut global de la mission. | Le suivi en direct du robot zone par zone n'est pas visualisé dans l'interface. |
| **Moteur de Recommandations d'Irrigation** | Table `recommandations` et endpoint `GET /api/recommandations` (SQ02, SQ13). | L'UI calcule la décision à la volée en local (`decisionOf`). | Le frontend n'interroge pas la table officielle des recommandations stockées en base. |

---

## 4. Synthèse Comparative des Modèles de Données

```mermaid
classDiagram
    class Frontend_UI {
        +Parcelle: {code, name, crop, zones, status}
        +Mission: {reference, parcel, robot, zones[], date, status}
        +Intervention: {reference, zone, operator, duration, volume, status}
        +Graphique_Mensuel: [Juin:7, Juil:10, Aout:13, Sept:9, Oct:16, Nov:12]
        +Graphique_Humidite_7j: [35, 47, 38, 63, 55, 79, 69]
        +Capteur: {id, type, robot, status}
        +Robot_Fiche: {batterie, position, signal}
    }

    class Backend_Axum_SQLx {
        +parcelles: (id, nom, localisation)
        +cultures: (id, nom)
        +zones: (id, nom, ordre_parcours, parcelle_id, culture_id)
        +missions: (id, robot_id, utilisateur_id, etat, date_creation)
        +etapes_missions: (id, mission_id, zone_id, ordre, statut)
        +mesures: (id, robot_id, boot_id, numero_sequence, indice_relatif, statut)
        +incidents: (id, mission_id, type_incident, description, horodatage)
        +seuils: (id, zone_id, valeur_basse, valeur_haute)
        +historique_seuils: (id, zone_id, user_id, ancienne_val, nouvelle_val)
        +recommandations: (id, mesure_id, zone_id, statut_action)
        +arrosages_manuels: (id, zone_id, user_id, duree_minutes, date_heure)
        +utilisateurs: (id, nom, identifiant_connexion, role)
    }

    class Production_Database {
        <<Non reliée - À construire par l'équipe Infra>>
        +Schéma_Final_Cible
        +Hébergement_Serveur
        +Migrations_Définitives
    }

    Frontend_UI ..> Backend_Axum_SQLx : Raccordé via dataGateway (Mode API)
    Backend_Axum_SQLx ..> Production_Database : En attente du raccordement externe
```

---

## 5. Plan d'Action et Recommandations Techniques

Pour amener le système à une maturité complète sans dégrader l'existant :

### 5.1. Évolutions Recommandées Côté Backend (Prochaine Étape)
1. **Création d'un endpoint d'agrégation mensuelle** :
   * `GET /api/rapports/missions-mensuelles` : Effectuer un comptage SQL groupé par mois pour alimenter dynamiquement le graphique en barres de l'onglet Rapports.
2. **Ajout de la télémétrie robot dans la table `robots`** :
   * Ajouter les colonnes `niveau_batterie` (INTEGER), `derniere_position` (TEXT), `force_signal` (INTEGER) et `derniere_communication` (DATETIME).
   * Mettre à jour ces colonnes à chaque appel de `/api/robot/heartbeat` ou `/api/robot/events`.
3. **Création d'une table et d'un CRUD pour les Capteurs** :
   * Créer la table `capteurs (id, reference, type_capteur, robot_id, actif)` pour gérer l'inventaire matériel.
4. **Endpoint d'activités récentes unifiées** :
   * `GET /api/rapports/activites-recentes` : Retourner les 10 derniers événements consolidés (mesures, missions, alertes, arrosages) pour rendre le journal du tableau de bord entièrement dynamique.

### 5.2. Évolutions Recommandées Côté Frontend
1. **Remplacement des SVG statiques par des composants dynamiques** :
   * Remplacer les tracés polygonaux bruts dans le SVG par une génération dynamique basée sur `state.measurements` ou une bibliothèque légère de rendu (ex. Chart.js ou tracé SVG dynamique).
2. **Dynamisation du graphique en barres de l'onglet Rapports** :
   * Remplacer les styles CSS en dur (`style="height:35%"`) par le calcul réel du ratio par rapport aux missions enregistrées.
3. **Exploitation de la gestion des seuils par zone** :
   * Transformer la table de l'onglet *Étalonnage* en tableau interactif permettant à l'Agronome de modifier les seuils réels par zone via l'API `PUT /api/seuils/:zone_id`.

---

## 6. Conclusion
* Le passage en **Mode API** fonctionne de manière nominale et sécurisée via jetons JWT et Argon2id.
* La remise à zéro des tableaux opérationnels est la **conséquence normale et saine** de la déconnexion des mocks locaux au profit du backend réel.
* Les données statiques restantes (graphique mensuel de l'onglet Rapports, SVG hebdomadaire, bandeau robot) sont désormais clairement cartographiées.
* La distinction entre le harnais SQLite/SQLx de test et la base de données finale de production est formellement consignée : l'architecture Rust actuelle est prête à être connectée à la base définitive dès que celle-ci sera livrée par l'équipe d'infrastructure.
