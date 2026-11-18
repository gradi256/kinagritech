# Session 6 — Modélisation 3D du robot AgriKin dans Blender (version professionnelle)

Tu es une session d'exécution pilotée par un orchestrateur, qui relira ton travail. Projet :
`/Users/pacifiquewangi/kin_agri_tech`. Tu modélises le robot **par scripts Python exécutés par Blender en
arrière-plan** (option A validée par l'équipe) : aucun module complémentaire, aucun serveur MCP.

## 0. À lire avant d'écrire
- `orchestration/plan-robot-etude-faisabilite-adaptee.md` : inventaire acheté/simulé, contraintes électroniques,
  plan des sessions (tu réalises la session 6 : tâches 2, 3, 4, 14 et 15 de l'étude).
- `robot/maquette-web/maquette-robot-agrikin.html` : maquette web **validée par l'équipe**. Elle fixe
  l'architecture (châssis à deux plateaux, 4 roues, bras à 5 servos, boîtier sur le plateau supérieur, terrain
  sableux, zones A/B/C, plantes, obstacles). La version Blender en reprend l'organisation en version réaliste.

## 1. Outil
- Exécutable : `/Applications/Blender.app/Contents/MacOS/Blender` (version 5.3.0, vérifiée).
- Exécution type : `Blender --background --factory-startup --python robot/blender/scripts/construire.py -- <options>`.
- Les rendus longs se lancent en arrière-plan. Moteur Cycles avec le GPU Metal si disponible, débruitage activé ;
  vise moins de 4 minutes par image (réduis les échantillons plutôt que d'attendre).

## 2. Interdits
- Aucun `git commit`. Ne modifie rien hors de `robot/blender/` (lecture libre du reste).
- Ne touche ni à l'application (`src/`, `frontend/`, `tests/`), ni aux bases, ni à `Rapport/`.
- **Aucun téléchargement** (textures, modèles, HDRI, modules) : tout est procédural ou construit par script.
  Si un élément te semble impossible sans ressource externe, arrête-toi et signale-le.
- Ne modifie pas la maquette web.

## 3. Organisation attendue
```
robot/blender/
  scripts/
    parametres.py       toutes les cotes (mm) et hypothèses, commentées, une seule source de vérité
    materiaux.py        matériaux procéduraux (PLA, acrylique, PCB, métal, caoutchouc, sable, terre, feuillage)
    pieces_achetees.py  ESP32 DevKit USB-C, capteur capacitif v1.2, plaque d'essai 400 pts, LEDs, boutons, fils
    pieces_simulees.py  châssis, moteurs à réducteur, roues, L298N, batterie 2S + support, DC-DC, interrupteur,
                        servos (3 à fort couple, 2 micro), récepteur et manette PS2, visserie
    bras.py             bras imprimable : base tournante, épaule, coude, poignet, support de sonde
    boitier.py          boîtier électronique imprimable + couvercle
    terrain.py          parcelle sableuse, zones A/B/C, rangs de plantes, obstacles, clôture
    poses.py            poses « transport » et « mesure », animation de la prise de mesure
    rendu.py            caméras, éclairage, rendus
    exports.py          export STL des pièces imprimables + contrôles
    construire.py       point d'entrée : construit tout, enregistre le .blend, exporte, rend selon les options
  agrikin_robot.blend
  stl/                  pièces à imprimer (une pièce par fichier, orientée pour l'impression)
  rendus/               images PNG
  README.md             comment régénérer, options, liste des pièces, hypothèses, résultats des contrôles
```
Le script doit reconstruire **toute** la scène à partir de rien, de façon reproductible (graine aléatoire fixée).

## 4. Exigences de modélisation
1. **Unités** : scène en mètres, cotes saisies en millimètres dans `parametres.py`.
2. **Pièces achetées**, aux cotes réelles :
   - ESP32 DevKit environ 55 × 28 mm, avec module blindé, port USB-C et rangées de broches ;
   - capteur capacitif v1.2 : 98 × 23 × 1,6 mm, pointe en biseau, connecteur PH2.0 à 3 broches,
     marquage « Capacitive Soil Moisture Sensor v1.2 » ;
   - plaque d'essai 400 points : 82 × 55 × 8,5 mm, rails rouges et bleus ;
   - LEDs vertes 5 mm ; boutons-poussoirs 6 × 6 mm à capuchon rouge.

   Toute cote incertaine est marquée « À MESURER » dans `parametres.py` et listée dans le README.
3. **Pièces simulées** : cotes usuelles du commerce, chacune notée comme hypothèse :
   - moteurs TT ou moteurs à réducteur, roues de 65–66 mm ;
   - L298N 43 × 43 mm avec dissipateur ;
   - support de 2 cellules 18650 ;
   - servos MG996R (environ 40,7 × 19,7 × 42,9 mm) et SG90 (environ 22,2 × 11,8 × 31 mm).
4. **Statut** : chaque objet porte une propriété personnalisée `statut` = `achete` ou `simule` et une propriété
   `piece` (nom de l'inventaire). Collections : `Robot/Achete`, `Robot/Simule`, `Bras`, `Boitier`, `Terrain`.
5. **Bras articulé** : la hiérarchie place chaque pivot sur l'axe réel du servo, pour que les rotations soient
   justes. Les 5 articulations se pilotent par des objets vides nommés `Servo_1_Base` … `Servo_5_Sonde` ou par
   une armature.
6. **Pièces imprimables** (bras, support de sonde, boîtier, couvercle) :
   - parois d'au moins 2 mm ; jeu de 0,3 mm autour des servos et des cartes ;
   - logements aux dimensions des servos ; trous pour vis M3 et pour les palonniers ;
   - chaque pièce tient sur un plateau de 220 × 220 mm ;
   - orientation d'impression sans support autant que possible.
7. **Boîtier** :
   - il reçoit la plaque d'essai et l'ESP32 ;
   - ouvertures : accès USB-C, passage des fils vers le driver et le bras, trous pour LEDs et boutons, aération ;
   - couvercle amovible, fixé par vis ou clips.
8. **Terrain** :
   - même plan général que la maquette web : sable, trois planches labourées (terre plus sombre de A vers C),
     plantes différenciées par zone (A en manque d'eau, B maïs, C légumes feuillus), allée centrale où passe
     le robot, rochers, arbre, citerne, souche, clôture ;
   - plantes et sol entièrement procéduraux, crédibles en rendu.

## 5. Poses, animation et rendus
- **Pose « transport »** : la sonde est au-dessus du sol et ne touche pas le châssis.
- **Pose « mesure »** : la sonde est enfoncée verticalement d'au moins 3 cm dans le sol, devant le robot.
- **Animation** de 0 à 120 images : transport → mesure → transport.
- **Rendus PNG** en 1920 × 1080 :
  1. vue d'ensemble de la parcelle ;
  2. robot de trois quarts avant ;
  3. gros plan sur la sonde plantée dans le sol ;
  4. vue éclatée des pièces imprimables ;
  5. robot avec le matériel simulé semi-transparent et le matériel acheté opaque, comme le mode de la maquette web.

## 6. Contrôles obligatoires (résultats dans le README)
- Le script tourne de zéro sans erreur ; donne la durée d'exécution.
- Pour chaque STL :
  - maillage fermé (0 arête non-manifold), vérifié avec `bmesh` ;
  - dimensions hors tout et volume.
- Pose « mesure » : profondeur de la pointe sous le sol. Pose « transport » : distance minimale entre la sonde
  et le châssis.
- Estimations, hypothèses explicites :
  - masse des pièces imprimées (PLA 1,24 g/cm³, remplissage indiqué) ;
  - couple demandé au servo d'épaule et à celui du coude, bras tendu horizontalement avec la sonde, à comparer
    au couple d'un MG996R. Cette estimation répond à la décision 4 du plan.
- Liste des cotes « À MESURER » à vérifier avec une règle sur le vrai matériel.

## 7. Livrables et dernier message
- Contenu de `robot/blender/` décrit en section 3, et le README.
- Dernier message :
  - fichiers créés ;
  - commande de régénération ;
  - résultats des contrôles point par point ;
  - liste des rendus ;
  - hypothèses et cotes à mesurer ;
  - limites du réalisme obtenu ;
  - écarts par rapport à la maquette web, et pourquoi.

  Si une consigne est impossible ou contradictoire, arrête-toi et signale-le au lieu d'improviser.
