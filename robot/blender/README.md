# Modèle Blender du robot AgriKin

Modèle 3D procédural du robot de mesure d'humidité du sol AgriKin : le châssis, le bras à 5 articulations, la sonde capacitive, le boîtier électronique et la parcelle de démonstration.
Tout est reconstruit de zéro par des scripts Python pour Blender. Il n'y a ni texture, ni modèle, ni HDRI, ni module complémentaire.
Le hasard (plantes, cailloux) est tiré avec une graine fixe (`GRAINE = 20261117`), donc deux exécutions donnent la même scène.

Version de Blender utilisée : 5.3.0 (macOS, GPU Metal Apple M2).

## Régénérer

Depuis la racine du dépôt :

```bash
/Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup --python robot/blender/scripts/construire.py -- --rendus tous
```

Options après `--` :

| Option | Effet |
|---|---|
| `--rendus aucun` | (défaut) construit la scène, exporte les STL, fait les contrôles et enregistre le `.blend` sans rien rendre (6 à 20 s selon la charge de la machine) |
| `--rendus tous` | ajoute les 5 rendus PNG 1920 × 1080 |
| `--rendus 2,4` | rend seulement les vues indiquées |
| `--echantillons N` | échantillons Cycles par pixel (défaut 128 ; les rendus livrés : 96 ; débruitage OIDN) |
| `--pourcent P` | résolution en % de 1920 × 1080, pour les essais rapides |
| `--sans-stl` | n'écrit pas les STL |
| `--suffixe _essai` | suffixe ajouté aux noms des PNG ; `controles.json` n'est alors pas réécrit |

Produits :
- `agrikin_robot.blend` : la scène complète, avec l'animation 0–120 ;
- `stl/*.stl` : STL binaires en millimètres, déjà dans leur orientation d'impression ;
- `rendus/*.png` : les 5 rendus ;
- `controles.json` : tous les résultats des contrôles, avec le détail des calculs.

## Manipuler le robot dans Blender

Le fichier s'ouvre déjà en couleurs (mode « Aperçu des matériaux »), avec la vue cadrée sur le robot, le
panneau latéral ouvert et l'objet **Pupitre_Bras** sélectionné.

### Commander le bras avec le pupitre
1. Dans le panneau latéral à droite de la vue 3D (touche **N** pour l'afficher ou le masquer), ouvrez l'onglet
   **Item**, puis la section **Properties**.
2. Cochez **Utiliser_les_curseurs**.
3. Faites glisser les curseurs **Base**, **Epaule**, **Coude**, **Poignet** et **Sonde**, ou cliquez sur un nombre et
   tapez un angle en degrés. Les limites sont celles des servos.
4. Décochez la case pour revenir à l'animation de la prise de mesure.

Si le panneau ne montre pas les curseurs, cliquez sur **Pupitre_Bras** dans la liste en haut à droite
(l'« Outliner ») : les curseurs appartiennent à cet objet. Les champs `anim_base`, `anim_epaule`… contiennent
l'animation ; ne les modifiez pas.

Les curseurs fonctionnent sans autoriser les scripts : ce sont des pilotes à expression simple, que Blender
évalue lui-même.

### Conduire le robot au clavier
Comme dans la maquette web, le robot se conduit avec les flèches.
1. À l'ouverture, Blender demande l'autorisation d'exécuter le texte `agrikin_conduite.py` : cliquez
   **Autoriser l'exécution** (sinon **Fichier → Recharger → Revenir**, et la question revient).
2. Panneau latéral (touche **N**) → onglet **AgriKin** → bouton **Conduire au clavier**.
3. Touches :

   | Touche | Effet |
   | :-- | :-- |
   | ↑ / ↓ (ou Z / S) | avancer / reculer à 25 cm/s |
   | ← / → (ou Q / D) | tourner sur place à 75°/s |
   | M | prise de mesure : rejoue l'animation 0–120 du bras, le robot ne roule pas pendant la mesure |
   | F | la vue suit le robot |
   | V | vue derrière le robot (vue de conduite) |
   | Échap | arrêter la conduite |

4. Le bouton **Remettre le robot au départ** replace le robot en (0, 0), cap 0, roues et terre remuée à zéro.

Le robot suit le relief du sable et des planches (hauteur et inclinaison calculées sous les 4 roues), les roues
tournent avec le différentiel des virages, et la terre remuée par la sonde suit le robot. Les obstacles sont des
disques calculés à l'ouverture sur la partie basse (≤ 35 cm) des rochers, de l'arbre, de la citerne, de la
souche et des panneaux, plus le rectangle de la clôture ; le robot (disque de 16 cm) glisse le long d'un obstacle
et le message « Obstacle ! » s'affiche dans l'en-tête de la vue. Les plantes ne bloquent pas. Testé dans Blender
5.3 : arrêt à x = 1,225 m devant le rocher de l'allée, blocage par un rocher en conduisant au clavier, montée sur une
planche, mesure complète (le blocage par la clôture n'a pas été essayé en conduisant).
Limites : la caméra « vue derrière » peut traverser la citerne ou la clôture ; la position du robot fait partie
du fichier si vous l'enregistrez.

Code : `scripts/conduite_blender.py` (opérateur modal, panneau, calcul d'un pas testable sans interface),
installé dans le `.blend` par `scripts/conduite.py`. Guides : `guide/guide-conduire-le-robot.pdf` et la partie 2
du tutoriel vidéo `guide/video-tutoriel.html`.

### Repères utiles
| Action | Geste ou touche (trackpad de Mac) |
| :-- | :-- |
| Tourner autour de la scène | glisser à deux doigts |
| Déplacer la vue | Maj + glisser à deux doigts |
| Zoomer | pincer, ou Ctrl + glisser à deux doigts |
| Choisir l'affichage (gris, couleurs, réaliste) | touche **Z**, ou les 4 sphères en haut à droite de la vue 3D |
| Jouer l'animation (case décochée) | barre d'espace, souris sur la vue 3D |
| Masquer le terrain ou le matériel simulé | œil de la collection `Terrain` ou `Simule` dans l'Outliner |
| Déplacer le robot | sélectionner `Robot`, puis **G** (déplacer) ou **R Z** (tourner) ; Échap annule |
| Rendu réaliste depuis la caméra active (trois quarts) | **fn + F12** (quelques minutes) |
| Annuler | Cmd + Z ; **Fichier → Recharger** recharge le fichier enregistré |

Le fichier est régénéré à chaque exécution du script : toute modification faite à la main dans Blender est
perdue à la régénération suivante, sauf si vous l'enregistrez sous un autre nom.

## Organisation

```
scripts/
  parametres.py       toutes les cotes (mm), chacune enregistrée avec sa source : FABRICANT, A_MESURER, HYPOTHESE, CONCEPTION
  outils.py           primitives bmesh, booléens MANIFOLD, propriétés statut/piece (module ajouté, voir « Écarts »)
  materiaux.py        matériaux procéduraux (PLA avec stries de couche, circuits, métaux, caoutchouc, sols, feuilles…)
  pieces_achetees.py  ESP32, capteur capacitif v1.2, plaque d'essai 400 points, LEDs, boutons, fils Dupont, câble USB-C
  pieces_simulees.py  châssis 2 étages, moteurs TT, roues, L298N, support 2×18650, convertisseurs, servos, manette PS2
  bras.py             bras imprimé à 5 articulations (objets vides Servo_1_Base … Servo_5_Sonde)
  boitier.py          boîtier électronique imprimé, couvercle à vis, poussoirs de boutons
  terrain.py          parcelle : sable, planches A/B/C, plantes, arbre, citerne, souche, rochers, clôture, panneaux
  poses.py            poses transport/approche/mesure, cinématique inverse, animation, mesures, couples
  exports.py          export STL et contrôles (manifold, volume, dimensions, parois, surplombs, masse)
  rendu.py            réglages Cycles, ciel, soleil, caméras, mode fantôme, scène de la vue éclatée
  pupitre.py          pupitre de commande : 5 curseurs, animation recopiée, pilotes des servos, vue d'ouverture
  conduite_blender.py conduite au clavier (flèches, obstacles, relief, mesure), texte enregistré dans le .blend
  conduite.py         installe conduite_blender.py dans le .blend (texte agrikin_conduite.py, « Enregistrer » coché)
  construire.py       point d'entrée : construit, exporte, contrôle, anime, enregistre, rend
```

### Collections et propriétés

- Collections : `Robot` (sous-collections `Achete` et `Simule`), `Bras`, `Boitier`, `Terrain`.
- Chaque objet porte deux propriétés personnalisées :
  - `statut` : `achete` ou `simule` ;
  - `piece` : le nom de l'inventaire.

  Le dernier contrôle compte 684 objets : 60 `achete`, 624 `simule`, et aucun objet sans statut.
- Les pièces imprimées portent aussi `impression=True`, `stl`, `quantite` et `masse_g`.
- Les autres pièces portées par le bras ont une propriété `masse_g`, utilisée pour le calcul des couples.

### Articulations

La hiérarchie est la suivante : `Robot_Racine` → `Servo_1_Base` → `Servo_2_Epaule` → `Servo_3_Coude` → `Servo_4_Poignet` → `Servo_5_Sonde` → `Pointe_Sonde`.
Chaque objet vide est placé sur l'axe réel du servo : centre de la cannelure, au sommet de l'arbre.
Chaque servo tourne autour d'un seul axe de `rotation_euler` :
- Z pour la base et la sonde ;
- Y pour l'épaule, le coude et le poignet.

Dans le fichier enregistré, cet axe est commandé par un pilote relié à `Pupitre_Bras` : l'animation 0–120 est
stockée dans les propriétés `anim_*` du pupitre, et la case `Utiliser_les_curseurs` choisit entre l'animation et
les curseurs. Pour poser le bras par script, modifiez les propriétés du pupitre, pas le vide directement.

Convention des angles : en pose zéro, les segments sont verticaux. La consigne envoyée au servo vaut 90° + l'angle, sauf pour le coude, dont la consigne vaut l'angle lui-même (voir `PLAGES` dans `parametres.py`).

## Liste des pièces

### Matériel acheté (`statut = achete`)

| Pièce | Cotes retenues |
|---|---|
| ESP32 DevKit (2 × 15 broches, module WROOM blindé, USB-C) | 55 × 28 mm, rangées à 22,86 mm |
| Capteur capacitif d'humidité v1.2, connecteur PH2.0 3 broches et câble | 98 × 23 × 1,6 mm, pointe en biseau |
| Plaque d'essai 400 points avec rails rouges et bleus | 82 × 55 × 8,5 mm |
| LEDs vertes 5 mm (×4, une allumée) | Ø5, pattes de 25 mm |
| Boutons-poussoirs 6 × 6 mm à capuchon rouge (×3) | corps de 3,5 mm de haut |
| Fils Dupont et câble USB-C | — |

### Matériel simulé (`statut = simule`, cotes usuelles du commerce)

Ce sont des hypothèses, toutes notées `HYPOTHESE` dans `parametres.py` :
- châssis acrylique noir à 2 étages : plaque basse 260 × 160 × 3, plaque haute 220 × 160 × 3, entretoises M3 de 40 mm ;
- 4 moteurs TT jaunes et 4 roues de 66 mm (pneus à crampons) ;
- driver L298N 43 × 43 mm avec dissipateur ;
- support de 2 cellules 18650 ;
- 2 convertisseurs DC-DC : XL4015 pour les servos, LM2596 pour la logique ;
- fusible, interrupteur, récepteur PS2 et manette ;
- 3 servos MG996R (40,7 × 19,7 × 42,9 mm, pour la base, l'épaule et le coude) et 2 servos SG90 (22,2 × 11,8 × 31 mm, pour le poignet et la sonde), avec leurs palonniers ;
- les pièces imprimées décrites ci-dessous (9 fichiers STL, 11 pièces) ;
- la visserie M2 et M3.

Les objets du décor (sable, plantes, arbre, citerne…) sont aussi marqués `statut = simule`, avec `piece = "Terrain (décor)"`. La consigne ne demande que les valeurs `achete` et `simule`.

### Pièces imprimables (`stl/`)

| Fichier | Qté | Rôle |
|---|---|---|
| `bras_00_support_servo_base.stl` | 1 | berceau du servo de base, vissé sous la plaque haute |
| `bras_01_plateau_tournant.stl` | 1 | plateau sur le palonnier de base, porte le MG996R d'épaule |
| `bras_02_segment_epaule.stl` | 1 | segment de 100 mm entre axes, épaule → coude |
| `bras_03_segment_coude.stl` | 1 | segment de 90 mm entre axes, coude → poignet |
| `bras_04_poignet.stl` | 1 | équerre du poignet, porte le SG90 de rotation de la sonde |
| `bras_05_support_sonde.stl` | 1 | pince du capteur : fente pour le circuit, vis M3 de serrage, fenêtre pour le câble |
| `boitier_01_fond.stl` | 1 | fond du boîtier : plaque d'essai et ESP32 |
| `boitier_02_couvercle.stl` | 1 | couvercle fixé par 4 vis M3, trous pour les LEDs et les boutons, aération |
| `boitier_03_poussoir.stl` | **3** | poussoirs des boutons, guidés par le couvercle |

Règles de conception :
- jeu de 0,3 mm autour des servos et des cartes ;
- trous M3 de passage Ø3,4 et M3 à tarauder Ø2,6 ;
- trous M2 de passage Ø2,2 et M2 à tarauder Ø1,8 ;
- logements de palonnier creusés en négatif dans la pièce ;
- chanfreins à 45° à la place des surplombs.

## Hypothèses

- **PLA** : densité 1,24 g/cm³. Pour la masse, on compte une coque pleine de 1,2 mm (surface × 1,2 mm) plus un remplissage de 30 % du volume restant.
- **Servos** :
  - masses de 55 g (MG996R) et 9 g (SG90) ;
  - couples de blocage de 9,4 kg·cm à 4,8 V et 11 kg·cm à 6 V (MG996R), 1,8 kg·cm (SG90) ;
  - ce sont les valeurs des fiches usuelles, qui varient selon les clones.
- **Châssis et motorisation** : cotes du kit 4 roues courant (voir ci-dessus), toutes simulées.
- **Bras** :
  - longueurs entre axes : 100 mm (épaule → coude) et 90 mm (coude → poignet) ;
  - base à 60 mm en avant du centre du robot, sur la plaque haute.
- **Pose « mesure »** : cible à 175 mm devant le centre du robot, sur l'axe ; enfoncement de 40 mm ; approche à 35 mm au-dessus du sol.
- **Terrain** : surface d'environ 6 × 4 m. La planche B (maïs) se trouve sous le robot.

Le registre complet compte 157 cotes : 32 FABRICANT, 15 A_MESURER, 63 HYPOTHESE et 47 CONCEPTION. On l'obtient avec :

```bash
cd robot/blender/scripts && python3 -c "import parametres as P; [print(r) for r in P.REGISTRE]"
```

## Cotes « À MESURER »

À vérifier avec une règle ou un pied à coulisse sur le vrai matériel, puis à corriger dans `parametres.py` et à régénérer.

| Cote | Valeur retenue | Remarque |
|---|---|---|
| ESP32 DevKit : longueur de la carte | 55 mm | « environ 55 mm » |
| ESP32 DevKit : largeur de la carte | 28 mm | « environ 28 mm » |
| ESP32 DevKit : broches par rangée | 15 | modèle à 30 broches supposé |
| ESP32 DevKit : entraxe des deux rangées | 22,86 mm | 0,9 po. ; le boîtier en dépend |
| Embase USB-C : débord hors de la carte | 1 mm | règle la position de l'ouverture USB-C |
| Capteur v1.2 : longueur du biseau de la pointe | 11,5 mm | |
| Capteur v1.2 : hauteur de la zone composants | 24 mm | depuis le bord haut ; règle la pince |
| Capteur v1.2 : trait d'enfoncement maximal depuis la pointe | 66 mm | limite la profondeur de mesure |
| Capteur v1.2 et câble : masse | 6 g | à peser |
| LED verte : longueur des pattes | 25 mm | pattes inégales en réalité |
| Bouton-poussoir : hauteur du corps | 3,5 mm | règle la longueur des poussoirs |
| Bouton-poussoir : diamètre du capuchon rouge | 5 mm | |
| Bouton-poussoir : hauteur du capuchon rouge | 2,5 mm | règle la longueur des poussoirs |
| Câble USB-C : longueur | 1000 mm | |
| Câble USB-C : diamètre | 3,5 mm | |

## Résultats des contrôles

Ces valeurs viennent de la dernière exécution et sont reprises de `controles.json`.

### Exécution

- Le script tourne de zéro sans erreur avec `--factory-startup`.
- Construction, export des STL, contrôles, animation et enregistrement : **5,8 s**. Les rendus ne sont pas compris.
- Rendus à 96 échantillons, 1920 × 1080, sur le GPU Metal d'un Apple M2 : voir la section « Rendus ».

### STL (maillage relu avec `bmesh`, puis STL relu après écriture)

| STL | Qté | Arêtes non manifold | Volume (cm³) | Hors tout X × Y × Z (mm) | Plateau 220 | Paroi min. (mm) | Surplombs > 45° (mm²) | Ponts (mm²) | Masse (g) |
|---|---|---|---|---|---|---|---|---|---|
| `bras_00_support_servo_base.stl` | 1 | 0 | 14,5 | 57,1 × 45,1 × 26,1 | oui | 2,4 | 0 | 24 | 16,2 |
| `bras_01_plateau_tournant.stl` | 1 | 0 | 27,54 | 76,0 × 64,0 × 32,7 | oui | 2,89 | 32 | 614 | 24,7 |
| `bras_02_segment_epaule.stl` | 1 | 0 | 16,37 | 34,0 × 137,0 × 6,0 | oui | 2,89 | 0 | 0 | 16,1 |
| `bras_03_segment_coude.stl` | 1 | 0 | 14,26 | 32,0 × 121,0 × 6,0 | oui | 1,65 | 0 | 0 | 13,9 |
| `bras_04_poignet.stl` | 1 | 0 | 6,28 | 35,5 × 49,5 × 19,9 | oui | 1,65 | 14 | 114 | 6,8 |
| `bras_05_support_sonde.stl` | 1 | 0 | 12,52 | 30,0 × 37,0 × 25,0 | oui | 2,1 | 8 | 265 | 11,1 |
| `boitier_01_fond.stl` | 1 | 0 | 44,63 | 104,8 × 76,8 × 28,4 | oui | 2,0 | 15 | 166 | 55,3 |
| `boitier_02_couvercle.stl` | 1 | 0 | 19,59 | 104,8 × 76,8 × 5,4 | oui | 2,0 | 0 | 0 | 24,3 |
| `boitier_03_poussoir.stl` | 3 | 0 | 0,5 | 9,0 × 9,0 × 14,3 | oui | 2,57 | 0 | 0 | 0,6 |

Masse totale de PLA, avec les 3 poussoirs : **170,2 g**.

Ce que mesurent les colonnes :
- **Paroi min.** : épaisseur locale minimale, mesurée par un rayon lancé de chaque face vers l'intérieur de la matière.
- **Surplombs** : faces orientées vers le bas à plus de 45° de la verticale.
- **Ponts** : plafonds horizontaux tendus entre deux appuis.

Remarques :
- **1,65 mm** sur le segment de coude et le poignet : c'est la cloison entre le logement du SG90 et le trou de sa patte de fixation. L'entraxe des pattes du SG90 impose cette valeur. C'est la seule exception à la règle des 2 mm, et elle ne porte pas d'effort.
- Les ponts de 614 mm² sur le plateau tournant viennent du logement Ø25 du palonnier et de la fenêtre de 41 mm. Ce sont des ponts courts, imprimables sans support. Les autres valeurs viennent du haut des trous horizontaux.
- Les petits surplombs restants (8 à 32 mm²) sont des arrondis de trous horizontaux.
- Orientation d'impression : chaque STL est exporté déjà posé sur le plateau.
  - Segments : à plat.
  - Plateau tournant : logement du palonnier vers le bas.
  - Fond du boîtier : à l'endroit.
  - Couvercle : à l'envers, la face supérieure sur le plateau.
  - Poussoirs : collerette en bas.
  - Support de sonde : fente du capteur verticale.

### Poses

| Contrôle | Résultat |
|---|---|
| Pose « mesure » : profondeur de la pointe sous le sol (rayon vertical) | **40,0 mm** (≥ 30 mm demandés) |
| Pose « mesure » : écart de la sonde à la verticale | 0,0° |
| Pose « mesure » : position de la pointe | x = 175 mm devant le centre du robot, zone B |
| Pose « mesure » : distance sonde – châssis | 35,1 mm |
| Pose « transport » : distance minimale sonde – châssis | **188,7 mm** |
| Pose « transport » : distance minimale sonde – reste du robot | 174,1 mm |
| Pose « transport » : hauteur de la pointe au-dessus du sol | 387,8 mm |
| Animation 0–120 : distance minimale sonde – châssis, contrôlée toutes les 4 images | 35,0 mm (image 52) |

Angles et consignes des servos (toutes dans leur plage) :

| Pose | Base | Épaule | Coude | Poignet | Sonde |
|---|---|---|---|---|---|
| transport | 0,0° (consigne 90,0°) | -40,0° (consigne 50,0°) | 130,0° (consigne 130,0°) | -90,0° (consigne 0,0°) | 0,0° (consigne 90,0°) |
| approche | -33,5° (consigne 56,5°) | 18,6° (consigne 108,6°) | 116,0° (consigne 116,0°) | 45,4° (consigne 135,4°) | 0,0° (consigne 90,0°) |
| mesure | -33,5° (consigne 56,5°) | 62,4° (consigne 152,4°) | 112,9° (consigne 112,9°) | 4,7° (consigne 94,7°) | 0,0° (consigne 90,0°) |

Déroulé de l'animation, à 24 images/s :

| Images | Phase |
|---|---|
| 0–10 | transport |
| 10–40 | vers l'approche |
| 40–58 | descente verticale, en cinématique inverse à chaque image |
| 58–72 | mesure ; la terre remuée apparaît à l'image 50 |
| 72–88 | remontée verticale |
| 88–112 | retour en transport |
| 112–120 | transport |

La base tourne de −33,5° pendant la mesure. La pince tient la sonde 63,4 mm à côté de l'axe du bras, et la base compense ce décalage pour que la pointe tombe exactement dans l'axe du robot.

### Couples et décision 4

Le cas demandé : bras tendu à l'horizontale vers l'avant, avec la sonde. Le couple de pesanteur est calculé autour de l'axe de chaque articulation, comme Σ masse × bras de levier. Chaque pièce imprimée compte à son centre de volume ; chaque autre pièce, au centre de sa boîte englobante.

| Articulation | Servo | Masse portée (g) | Couple demandé (kg·cm) | Couple du servo (kg·cm) | Marge |
|---|---|---|---|---|---|
| Épaule | MG996R | 143,9 | **1,88** | 9,4 (4,8 V) / 11 (6 V) | ×5,0 |
| Coude | MG996R | 66,8 | **0,66** | 9,4 (4,8 V) / 11 (6 V) | ×14,2 |
| Poignet | SG90 | 37,9 | 0,17 | 1,8 (4,8 V) | ×10,6 |

En pose « mesure », le poids ne demande que peu de couple. C'est l'effort d'enfoncement de la sonde qui charge les servos. Le tableau ci-dessous donne l'effort vertical maximal à la pointe. Le poids du bras, en avant de l'épaule, aide à enfoncer la sonde : il s'ajoute au couple du servo.

| Articulation | Couple de pesanteur en pose mesure (kg·cm) | Bras de levier de la pointe (cm) | Effort max. à la pointe, au blocage (N) | Effort max. à 50 % du couple de blocage (N) |
|---|---|---|---|---|
| Épaule (MG996R) | 1,14 | 9,59 | 10,8 | 6,0 |
| Coude (MG996R) | 0,05 | 0,73 | 127,0 | 63,8 |
| Poignet (SG90) | 0,01 | 0,0 | — (axe au-dessus de la pointe) | — |

**Réponse à la décision 4.**
- Un MG996R suffit largement à l'épaule et au coude pour porter le bras : il reste une marge d'environ ×5 à l'épaule à 4,8 V.
- La limite pratique est l'effort d'enfoncement, et c'est l'épaule qui le fixe : la pointe est à 9,6 cm en avant de son axe.
  - En gardant le servo à 50 % de son couple de blocage, le bras peut pousser environ 6 N (0,6 kgf) à la pointe.
  - Au blocage, il peut pousser 10,8 N.
  - Le coude n'est pas limitant : il supporte plus de 60 N.
- L'effort réel pour enfoncer le capteur de 40 mm n'est pas connu. Il est à mesurer sur la parcelle, par exemple en appuyant le capteur sur une balance de cuisine posée sur le sol. Si l'effort mesuré dépasse environ 6 N, il faut prévoir :
  - un avant-trou ;
  - une pointe plus fine ;
  - une descente en plusieurs petits coups ;
  - ou un MG996R à 6 V à l'épaule, voire un servo de 20 kg·cm.

  Le capteur v1.2 a une pointe plate et biseautée, et non une pointe acérée.
- Le SG90 du poignet n'est pas sollicité par l'enfoncement en pose « mesure », car son axe est presque à la verticale de la pointe. Il ne porte que le support de sonde (0,17 kg·cm sur 1,8 kg·cm).

Le détail, pièce par pièce, est dans `controles.json` → `mesures.couples` et `mesures.couples_pose_mesure`.

## Ordre de montage

1. Visser le support du servo de base sur la plaque haute (4 vis M3) et y fixer le MG996R de base par ses pattes.
2. Plateau tournant :
   - Poser le palonnier en croix du servo de base dans son logement, sous le plateau.
   - Le visser par-dessous avant de monter le servo d'épaule (les vis ne sont plus accessibles ensuite).
   - Engager le plateau sur la cannelure et poser la vis centrale par le trou Ø8.
   - Glisser le MG996R d'épaule dans son logement et le fixer par ses pattes (vis M3).
3. Fixer le segment d'épaule sur le palonnier rond du MG996R d'épaule (vis M3 et vis centrale). Fixer ensuite le MG996R du coude dans la fenêtre du segment.
4. Fixer de la même façon le segment de coude, puis le SG90 du poignet.
5. Fixer l'équerre du poignet sur le palonnier du poignet, puis le SG90 de la sonde sur la tablette de l'équerre (vis M2 taraudées).
6. Support de sonde :
   - Orienter son palonnier selon la longueur de la pince.
   - Le visser par-dessous avec 2 vis M2, à travers les branches du palonnier.
   - Engager le capteur dans la fente jusqu'à la butée de la zone composants.
   - Serrer la vis M3 de pincement et passer le câble par la fenêtre.
7. Boîtier :
   - Fond : plaque d'essai adhésive entre les guides, ESP32 à cheval sur la plaque, port USB-C face à l'ouverture.
   - Fils vers le driver et vers le bras : par la fente avant et la fente du fond.
   - Couvercle : poser les 3 poussoirs dans leurs guides, LEDs dans leurs trous, puis 4 vis M3 dans les bossages.
   - Fixer le boîtier sur la plaque haute par ses 4 pattes de fixation.

## Rendus

| Fichier | Contenu | Image de l'animation | Durée |
|---|---|---|---|
| `rendus/1_vue_ensemble_parcelle.png` | Vue d'ensemble de la parcelle | 65 | 305 s |
| `rendus/2_robot_trois_quarts_avant.png` | Robot de trois quarts avant, bras en approche | 40 | 231 s |
| `rendus/3_gros_plan_sonde_plantee.png` | Gros plan sur la sonde plantée dans la zone B | 65 | 289 s |
| `rendus/4_vue_eclatee_pieces_imprimables.png` | Vue éclatée des pièces imprimables, servos en fantôme | — (scène studio) | 179 s |
| `rendus/5_achete_opaque_simule_transparent.png` | Matériel acheté opaque, matériel simulé semi-transparent | 65 | 528 s |

- Rendu 5 : le matériel simulé est en bleu translucide (opacité 0,16) et le matériel acheté reste opaque, comme le mode de la maquette web.
- Rendus 2, 3 et 5 : les plantes du premier plan qui masqueraient le robot sont rendues invisibles à la caméra seulement. Elles restent dans la scène et projettent toujours leur ombre.

## Écarts par rapport à la consigne

- **Module supplémentaire `outils.py`** : il regroupe les primitives communes à tous les modules. Sans lui, ce code serait copié dans chacun d'eux.
- **Objets du décor** : marqués `statut = simule`, car la consigne n'autorise que `achete` ou `simule`.
- **Parois de 1,65 mm** : imposées par l'entraxe des pattes du SG90 (voir « STL »).
- **Durée des rendus** : 179 à 528 s par image en pleine définition à 96 échantillons. Les rendus 1, 3 et 5 dépassent les 4 minutes visées :
  - le rendu 1 inclut la compilation des noyaux Metal ;
  - le rendu 5 est plus long à cause des nombreuses surfaces transparentes superposées.

  Pour aller plus vite, on peut réduire les échantillons, par exemple `--echantillons 48` ; le bruit sera un peu plus visible dans les ombres.

## Écarts par rapport à la maquette web, et pourquoi

| Élément | Maquette web | Modèle Blender | Pourquoi |
|---|---|---|---|
| Échelle de l'arbre et de la citerne | réduits : tronc de 42 cm et citerne Ø24 × 26 cm (à l'échelle de la maquette, 1 unité = 1 cm) | à l'échelle réelle : manguier d'environ 2,5 m, citerne Ø0,7 × 1,15 m (environ 400 L) | crédibilité du rendu, à côté d'un robot de 30 cm |
| Clôture | poteaux de 16 cm, lisses à 5 et 12 cm | poteaux de 0,70 à 0,76 m, lisses à 0,25 et 0,56 m, même tracé (4,1 × 2,56 m) | une clôture de 16 cm n'arrête rien ; hauteur courante d'une clôture de parcelle |
| Noms des zones | étiquettes flottantes | panneaux en bois plantés (« Zone A/B/C ») | objets réels et crédibles en rendu |
| Pose « transport » | angles (0, −20, 140, 20, 0) | angles (0, −40, 130, −90, 0) : bras replié vers l'arrière, sonde pointe en haut | les angles dépendent de la géométrie réelle des pièces et de la convention de zéro ; pose choisie pour garder la sonde à 188 mm du châssis et 39 cm au-dessus du sol (plantes, chocs) |
| Pose « mesure » | angles (0, 70, 80, 30, 0) | angles (−33,5 ; 62,4 ; 112,9 ; 4,7 ; 0) calculés par cinématique inverse | sonde exactement verticale, enfoncée de 40 mm ; la base compense le décalage latéral de 63,4 mm de la pince |
| Alimentation | un seul « convertisseur DC-DC + protections » | 2 convertisseurs DC-DC : servos (XL4015, 5 A) et logique (LM2596), plus fusible | 3 MG996R peuvent appeler plusieurs ampères ; un convertisseur séparé évite que leurs pics fassent redémarrer l'ESP32 |
| Plantes | formes simples | maïs, plantes desséchées (zone A) et légumes feuillus générés, translucidité des feuilles | crédibilité des gros plans demandée par la consigne |
| Sol | aplats de couleur | sable et terre labourée en relief procédural, terre remuée autour de la sonde | gros plan sur la sonde plantée |

Le plan général reste celui de la maquette :
- sable autour de la parcelle ;
- 3 planches de A à C, de plus en plus sombres ;
- allée centrale ;
- rochers, arbre, citerne, souche, clôture ;
- le robot dans la zone B.

## Limites du réalisme

- **Matériel simulé** : aux cotes usuelles du commerce, sans les détails propres à chaque fabricant (marquages, composants des cartes L298N et DC-DC simplifiés).
- **Fils** :
  - les fils Dupont et les câbles de puissance suivent des courbes posées à la main, sans simulation physique ;
  - certains traversent légèrement des pièces dans les poses animées ;
  - le câble du capteur ne suit pas le mouvement du bras.
- **Terrain** :
  - le sol est un relief procédural, non déformé par la sonde ;
  - la terre remuée est un petit groupe de mottes qui apparaît à l'image 50 ;
  - les roues ne laissent pas de traces.
- **Plantes** : générées par des rubans et des courbes, sans tiges secondaires ni racines. L'arbre utilise des feuilles instanciées par particules ; de près, il paraît simplifié.
- **Masses et couples** :
  - les masses des servos sont celles des fiches techniques ;
  - les couples sont statiques, sans accélération ni frottement ;
  - l'effort d'enfoncement réel dépend du sol et reste à mesurer.
- **Vue éclatée** : les étiquettes sont fixes. Certaines chevauchent légèrement leur pièce (« couvercle », « boîtier », « 05 support sonde »).
- **Rendu** : éclairage par un ciel procédural et un soleil, sans HDRI. Les matériaux n'utilisent aucune texture photographique.
