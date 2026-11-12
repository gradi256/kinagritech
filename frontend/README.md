# Frontend ROBOAGRI-KIN

Interface web native (HTML, CSS, JavaScript en modules ES), sans framework, sans bibliothèque et sans outil de
build. Le backend Axum sert ce dossier à la racine et expose l'API sur la même origine (`/api`).

## Lancement

Depuis la racine `kin_agri_tech/` (le dossier `frontend` est résolu relativement à elle) :

```bash
cargo run
```

Puis ouvrir http://127.0.0.1:8080/. Variables utiles : `PORT` (autre port), `DATABASE_URL` (autre base SQLite),
`FRONTEND_DIR` (autre dossier de frontend). Les modules ES exigent un service HTTP : ouvrir les fichiers en
`file://` ne fonctionne pas.

## Structure

```
index.html                 accueil public : présentation, connexion, demande de compte
pages/                     une page HTML par fonctionnalité (tableau-de-bord, parcelles, zones, missions,
                           capteurs, mesures, interventions, incidents, rapports, etalonnage, robots,
                           utilisateurs, parametres)
css/
  base.css                 variables, remise à zéro, éléments HTML de base
  mise-en-page.css         barre latérale, barre haute, conteneur, grilles, en-têtes de page
  composants.css           boutons, panneaux, tableaux, statuts, formulaires, modales, notifications, graphiques communs
  accueil.css              accueil et formulaires publics
  pages/<page>.css         règles propres à une page (fichier créé seulement s'il y en a)
js/
  noyau/                   config, api (requêtes, 401), session (jeton, rôle, garde d'accès), dates, dom,
                           dialogues (modales génériques), gabarit (menu, barre haute, pied de page)
  services/                un fichier par module du backend (même découpage que src/routes/mod.rs)
  pages/                   un script par page HTML, plus tableaux-communs.js (lignes de tableaux partagées
                           entre une page et l'export CSV de la page Rapports)
assets/                    images
```

L'ordre des règles de l'ancien `style.css` est conservé dans chaque feuille : plusieurs couches de surcharge
successives en dépendent. Une page charge toujours, dans cet ordre, `base.css`, `mise-en-page.css`,
`composants.css`, puis sa feuille propre éventuelle.

## Règles de fonctionnement

- Navigation par vrais liens `<a href>` relatifs. Le lien actif du menu vient de `document.body.dataset.page`.
- Chaque script de page appelle d'abord `exigerSession({ roles })` : sans session, retour à `../index.html` ;
  rôle insuffisant, retour au tableau de bord avec un message. Le `<body>` porte `data-garde` (contenu masqué)
  jusqu'à la construction du gabarit.
- Déconnexion et 401 : la session est purgée et l'accueil s'ouvre ; le message passe par `sessionStorage`.
- Chaque page ne charge que ce qu'elle affiche, via les services.
- Sécurité : données serveur insérées par `textContent` / `createElement` (jamais `innerHTML`), dates lues par
  `parseServerDate`, `localStorage` limité au jeton, à l'utilisateur et aux préférences.
- Cache : tous les liens CSS/JS et tous les `import` portent le même paramètre `?v=AAAAMMJJ-N`. À chaque
  livraison, changer cette valeur partout (même valeur dans tous les fichiers, sinon un module serait chargé deux fois).

## Ajouter une page

1. Créer `pages/ma-page.html` sur le modèle d'une page existante : `<body data-page="ma-page" data-garde="en-cours">`,
   puis `<div id="gabarit"></div>` et `<main class="main-area"><div class="page-container"><section class="page active">…`,
   les modales propres à la page après `</main>`.
2. Ajouter l'entrée (page, titre, rôles) dans `PAGES` de `js/noyau/gabarit.js` : le menu est écrit uniquement là.
3. Créer `js/pages/ma-page.js` : `const session = exigerSession({ roles })` en tête, puis en fin de module
   `if (session) { construireGabarit(session); …; charger(); }` et `terminerChargement()` à la fin du chargement.
4. Appels API uniquement via `js/services/<module>.js`, selon le module du backend qui déclare la route.
5. Feuille `css/pages/ma-page.css` seulement si la page a des règles propres.
