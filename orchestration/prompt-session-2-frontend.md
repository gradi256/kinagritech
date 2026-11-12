# Session 2 — Alignement Frontend (RoboAgri-Kin, Phase 2)

Tu es une session d'exécution pilotée par un orchestrateur. Tu travailles **uniquement** dans
`/Users/pacifiquewangi/frontend/` (`index.html`, `script.js`, `style.css`). Cette session ne démarre
qu'**après** la session backend : ses contrats font foi.

## 0. Contexte à lire avant d'écrire du code
- `/Users/pacifiquewangi/kin_agri_tech/orchestration/contrats-api-phase2.md` — **source de vérité** des
  nouveaux contrats. N'utilise aucun champ qui n'y figure pas ou que tu n'as pas vu dans une vraie réponse.
- `/Users/pacifiquewangi/kin_agri_tech/rapport-audit-frontend-ui.md`.
- Base Git du frontend : commit `8262709` (dépôt `/Users/pacifiquewangi/frontend`).

## 1. Interdits absolus
- HTML/CSS/JavaScript natif uniquement : aucun framework, aucune bibliothèque, aucun outil de build.
- Ne touche pas à `/Users/pacifiquewangi/kin_agri_tech/` (ni code Rust, ni base, ni manifeste, ni rapports).
  Si un contrat manque ou est faux, **arrête-toi et signale-le** au lieu de le contourner côté client.
- Aucun `git commit`. Ne modifie pas la copie `~/Downloads/RoboAgri-KIN`.
- Rôles : seulement `Administrateur` et `Gestionnaire`, toujours issus de la réponse de login.
- Aucune action d'interface sans effet serveur réel : si un bouton ne persiste rien côté API, il disparaît.
- Insertion DOM : continuer à utiliser `textContent` / `createElement` (pas d'`innerHTML` avec des données serveur).

## 2. Corrections bloquantes
1. **Plus aucun identifiant de repli.** Supprime les replis `zoneId: index + 1` (`createMission`) et
   `targetZoneId = 1` (`createIntervention`). Les `<option>`/cases à cocher portent l'`id` numérique réel de
   la zone en `value` ; si une zone n'est pas résolue, l'action est refusée avec un message clair.
2. **Décisions d'irrigation issues du serveur.** Charger `GET /api/recommandations` et afficher l'état
   réel. Le tableau Mesures, le donut de décisions et la jauge utilisent les **seuils réels de la zone**
   (`GET /api/seuils/{zoneId}`, repli 30/70 seulement si la zone n'a pas de seuil) — supprimer `decisionOf`
   à seuils fixes. Une mesure invalide affiche « Mesure invalide — aucune recommandation » et n'est jamais
   comptée dans le donut.
3. **Validation / rejet des recommandations** : sur la page Mesures et recommandations, une liste des
   recommandations `en_attente` avec boutons « Valider » et « Rejeter » (commentaire optionnel, confirmation),
   appelant `PATCH /api/recommandations/{id}`. Texte explicite : « Valider ne déclenche aucun arrosage ;
   l'intervention réelle s'enregistre dans Irrigation et interventions. » Afficher l'auteur et la date des
   décisions passées.

## 3. Corrections de contrat et d'actions
4. **Données affichées réelles** : noms de zone et de parcelle réels pour les mesures (`zoneNom`,
   `parcelleNom`), les interventions (`zoneNom`, `parcelleNom`, `utilisateurNom`, `statut`) et les missions
   (`parcelleNom`, `zones[]`). Plus de « Zone 01 » fabriqué, ni « Mission #1 », ni « Opérateur ».
5. **Actions fictives** :
   - Retirer « Désactiver / Réactiver » des parcelles et des zones (pas d'endpoint) et le champ local `status`.
   - « Marquer résolu » d'un incident : disponible pour les deux rôles si `statut = ouvert`, saisie d'un texte
     de résolution, appel `PATCH /api/incidents/{id}/resolution`, affichage du statut réel.
   - Annulation d'intervention : bouton « Annuler » (motif obligatoire) visible pour l'auteur ou un
     administrateur, appel `PATCH /api/arrosages-manuels/{id}/annulation` ; statut « Annulée » affiché.
   - Suppression de parcelle : supprimer le blocage client « possède des zones » (le serveur supprime en
     cascade) mais garder la confirmation et indiquer que les zones rattachées seront supprimées ; si le
     serveur refuse (missions liées), afficher son message.
6. **Utilisateurs (admin)** : colonne Statut réelle (`actif`), bouton « Désactiver / Réactiver » via
   `PATCH /api/utilisateurs/{id}/statut`, en respectant les messages 409 du serveur. Corriger l'ajout en liste
   après création (`res.utilisateur`).
7. **Capteurs** : envoyer `robotId` (choix du robot dans le formulaire, liste issue de `GET /api/robots`) et
   afficher le nom réel du robot, pas `ROBO-01`.
8. **Robots** : utiliser `connecte` et `statutConnexion` du serveur (bandeau du tableau de bord, page Robots,
   Paramètres). Le bandeau du tableau de bord affiche le robot réel (pas « ROBO-01 » en dur). Planification
   de mission : sélection du robot (liste réelle) au lieu de `robotId: 1`.
9. **Création de parcelle / zone** : saisie de la localisation (plus de « Kinshasa Sud » en dur) et choix
   explicite de la culture pour une nouvelle zone (plus de « première culture » arbitraire).
10. **Aucune donnée de démonstration** : `initialState` vide (plus de `PAR-001`, `MIS-024`, etc.). Les données
    serveur ne sont plus recopiées dans `localStorage` (n'y garder que jeton, utilisateur, préférences, page
    active). États vides honnêtes avant chargement.
11. **Session expirée** : sur 401 d'un utilisateur connecté, purger l'état (`clearSessionState`), afficher
    « Session expirée, veuillez vous reconnecter » et rouvrir la fenêtre de connexion. Sur 401 du login
    lui-même, garder le message d'identifiants incorrects.
12. **Connexion** : retirer `value="admin"` / `value="AdminPassword123!"` et la ligne affichant les
    identifiants par défaut.

## 4. Points de la passation
13. **Jauge d'étalonnage** (page Mesures) : bandes et graduations calculées à partir des seuils de la zone
    choisie (sélecteur de zone), marqueurs = dernières mesures valides de cette zone ; retirer « illustratif ».
14. **Page Assistant** : retirer du menu et du HTML (aucune fonctionnalité réelle).

## 5. Cosmétique
15. Retirer les mentions résiduelles : « ROBO-01 » en dur (missions, incidents, capteurs, rapports),
    « Derniers événements de démonstration », « Total de l'historique local », « Les repères sont
    illustratifs », méta-description « de démonstration ». Mettre à jour le cache-busting `?v=` de
    `script.js` et `style.css`.

## 6. Validation obligatoire avant de rendre la main
- `node --check script.js`.
- Démarrer le backend (`cd /Users/pacifiquewangi/kin_agri_tech && cargo run`) et servir le frontend
  (`python3 -m http.server 8787` dans `/Users/pacifiquewangi/frontend`), puis dans le navigateur intégré :
  connexion admin, parcours de chaque page, console sans erreur ni avertissement. Scénarios à dérouler :
  valider une recommandation, résoudre un incident, enregistrer puis annuler une intervention, créer un
  gestionnaire puis le désactiver et vérifier qu'il ne peut plus se connecter, créer une mission en
  choisissant le robot, modifier un seuil puis vérifier que la jauge et les décisions changent, déconnexion.
- Les données créées pendant ces scénarios restent dans `kin_agri_tech.db` : note précisément ce que tu as
  créé (identifiants) pour que l'orchestrateur puisse décider de les conserver ou de restaurer la sauvegarde.
- **Arrête les deux serveurs** à la fin.

## 7. Livrable
Dernier message : fichiers modifiés, point par point (1 à 15) ce qui est fait ou non et pourquoi, liste des
appels API désormais utilisés par le frontend, résultats des scénarios, données de test créées, captures
pertinentes si utiles, toute incohérence de contrat rencontrée. Si une consigne est impossible ou
contradictoire, arrête-toi sur ce point et dis-le au lieu d'improviser.
