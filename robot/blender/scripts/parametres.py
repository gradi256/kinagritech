"""Cotes et hypothèses du robot AgriKin : seule source de vérité.

Toutes les cotes sont saisies en MILLIMÈTRES ; la scène Blender est en mètres (fonction ``mm``).

Chaque cote passe par ``cote(nom, valeur, source, note)`` qui l'enregistre dans ``REGISTRE``.
Le README et le rapport de contrôle lisent ce registre ; il n'y a donc qu'un seul endroit à corriger.

Sources possibles :
  FABRICANT   cote annoncée par le vendeur ou la fiche technique, jugée fiable ;
  A_MESURER   pièce achetée dont la cote est incertaine : à vérifier à la règle sur le vrai matériel ;
  HYPOTHESE   pièce encore à acheter (simulée) : cote usuelle du commerce, à confirmer à l'achat ;
  CONCEPTION  choix de conception de l'équipe (pièces imprimées, implantation).

Repère du robot : X vers l'avant, Y vers la gauche, Z vers le haut. Origine au sol, au centre du châssis.
"""

REGISTRE = []


def cote(nom, valeur, source, note=""):
    """Enregistre une cote et la renvoie (mm, degrés, grammes ou sans unité selon le nom)."""
    assert source in ("FABRICANT", "A_MESURER", "HYPOTHESE", "CONCEPTION"), source
    REGISTRE.append({"nom": nom, "valeur": valeur, "source": source, "note": note})
    return valeur


def mm(v):
    """Millimètres -> mètres (unité de la scène)."""
    return v / 1000.0


GRAINE = 20261117  # graine aléatoire fixée : la scène est reproductible à l'identique

# ---------------------------------------------------------------------------------------------
# Fabrication additive (pièces imprimées)
# ---------------------------------------------------------------------------------------------
JEU = cote("Jeu autour des servos et des cartes", 0.3, "CONCEPTION", "par côté")
PAROI_MIN = cote("Épaisseur de paroi minimale", 2.0, "CONCEPTION", "exigence §4.6")
TROU_M3 = cote("Trou de passage vis M3", 3.4, "CONCEPTION", "vis M3 + écrou")
TROU_M3_TARAUDE = cote("Avant-trou M3 dans le PLA (vis autotaraudeuse)", 2.6, "CONCEPTION")
TROU_M2 = cote("Trou de passage vis M2 (palonniers)", 2.2, "CONCEPTION")
TROU_M2_TARAUDE = cote("Avant-trou M2 dans le PLA (vis des pattes SG90 et des palonniers SG90)", 1.8, "CONCEPTION")
PLATEAU_IMPRIMANTE = cote("Plateau d'impression (carré)", 220.0, "CONCEPTION", "220 × 220 mm")
PLA_DENSITE = cote("Masse volumique du PLA (g/cm³)", 1.24, "FABRICANT")
REMPLISSAGE = cote("Taux de remplissage retenu", 0.30, "CONCEPTION", "30 % gyroïde")
COQUE = cote("Épaisseur de coque (périmètres + couches pleines)", 1.2, "CONCEPTION", "3 × 0,4 mm")

# ---------------------------------------------------------------------------------------------
# Pièces ACHETÉES (cotes réelles ; incertitudes marquées A_MESURER)
# ---------------------------------------------------------------------------------------------
ESP32 = {
    "L": cote("ESP32 DevKit : longueur carte", 55.0, "A_MESURER", "« environ 55 mm »"),
    "l": cote("ESP32 DevKit : largeur carte", 28.0, "A_MESURER", "« environ 28 mm »"),
    "ep": cote("ESP32 DevKit : épaisseur circuit imprimé", 1.6, "FABRICANT"),
    "broches": cote("ESP32 DevKit : broches par rangée", 15, "A_MESURER", "modèle 30 broches supposé"),
    "pas": cote("ESP32 DevKit : pas des broches", 2.54, "FABRICANT"),
    "entraxe": cote("ESP32 DevKit : entraxe des deux rangées", 22.86, "A_MESURER", "0,9 po. (25,4 sur les 38 broches)"),
    "entretoise": cote("ESP32 DevKit : hauteur du support plastique des broches", 2.5, "FABRICANT"),
    "module_L": cote("Module ESP32-WROOM-32 : longueur (avec antenne)", 25.5, "FABRICANT"),
    "module_l": cote("Module ESP32-WROOM-32 : largeur", 18.0, "FABRICANT"),
    "blindage_L": cote("Module ESP32-WROOM-32 : longueur du blindage", 17.6, "FABRICANT"),
    "blindage_h": cote("Module ESP32-WROOM-32 : hauteur du blindage", 2.4, "FABRICANT"),
    "usbc_l": cote("Embase USB-C : largeur", 8.9, "FABRICANT"),
    "usbc_h": cote("Embase USB-C : hauteur", 3.2, "FABRICANT"),
    "usbc_p": cote("Embase USB-C : profondeur", 7.3, "FABRICANT"),
    "usbc_debord": cote("Embase USB-C : débord hors de la carte", 1.0, "A_MESURER"),
}

CAPTEUR = {
    "L": cote("Capteur capacitif v1.2 : longueur", 98.0, "FABRICANT"),
    "l": cote("Capteur capacitif v1.2 : largeur", 23.0, "FABRICANT"),
    "ep": cote("Capteur capacitif v1.2 : épaisseur", 1.6, "FABRICANT"),
    "biseau": cote("Capteur capacitif v1.2 : longueur du biseau de pointe", 11.5, "A_MESURER"),
    "zone_composants": cote("Capteur capacitif v1.2 : hauteur de la zone composants", 24.0, "A_MESURER", "depuis le bord haut"),
    "ligne_max": cote("Capteur capacitif v1.2 : trait d'enfoncement maximal depuis la pointe", 66.0, "A_MESURER"),
    "ph_l": cote("Connecteur PH2.0 3 broches : largeur", 8.0, "FABRICANT", "3 × 2,0 + 2"),
    "ph_p": cote("Connecteur PH2.0 3 broches : profondeur", 4.5, "FABRICANT"),
    "ph_h": cote("Connecteur PH2.0 3 broches : hauteur", 6.0, "FABRICANT"),
    "masse": cote("Capteur capacitif v1.2 + câble : masse (g)", 6.0, "A_MESURER", "à peser"),
}

PLAQUE = {
    "L": cote("Plaque d'essai 400 points : longueur", 82.0, "FABRICANT"),
    "l": cote("Plaque d'essai 400 points : largeur", 55.0, "FABRICANT"),
    "h": cote("Plaque d'essai 400 points : hauteur", 8.5, "FABRICANT"),
    "colonnes": cote("Plaque d'essai : colonnes de la zone centrale", 30, "FABRICANT"),
    "pas": cote("Plaque d'essai : pas", 2.54, "FABRICANT"),
    "rail_trous": cote("Plaque d'essai : trous par rail d'alimentation", 25, "FABRICANT"),
}

LED = {
    "d": cote("LED verte : diamètre", 5.0, "FABRICANT"),
    "h": cote("LED verte : hauteur du corps", 8.6, "FABRICANT"),
    "collerette": cote("LED verte : diamètre de la collerette", 5.8, "FABRICANT"),
    "pattes": cote("LED verte : longueur des pattes", 25.0, "A_MESURER", "pattes inégales en réalité"),
}

BOUTON = {
    "c": cote("Bouton-poussoir : côté du corps", 6.0, "FABRICANT"),
    "h": cote("Bouton-poussoir : hauteur du corps", 3.5, "A_MESURER"),
    "cap_d": cote("Bouton-poussoir : diamètre du capuchon rouge", 5.0, "A_MESURER"),
    "cap_h": cote("Bouton-poussoir : hauteur du capuchon rouge", 2.5, "A_MESURER"),
}

FIL = {
    "d": cote("Fil de connexion Dupont : diamètre", 1.4, "FABRICANT"),
    "boitier": cote("Fil de connexion Dupont : longueur du boîtier", 14.0, "FABRICANT"),
    "boitier_c": cote("Fil de connexion Dupont : section du boîtier", 2.5, "FABRICANT"),
}

USBC_CABLE = {
    "longueur": cote("Câble USB-C : longueur", 1000.0, "A_MESURER"),
    "d": cote("Câble USB-C : diamètre", 3.5, "A_MESURER"),
}

# ---------------------------------------------------------------------------------------------
# Pièces SIMULÉES (cotes usuelles du commerce = hypothèses)
# ---------------------------------------------------------------------------------------------
CHASSIS = {
    "inf_L": cote("Plateau inférieur : longueur", 260.0, "HYPOTHESE", "maquette web 26 cm"),
    "inf_l": cote("Plateau inférieur : largeur", 160.0, "HYPOTHESE"),
    "sup_L": cote("Plateau supérieur : longueur", 220.0, "HYPOTHESE"),
    "sup_l": cote("Plateau supérieur : largeur", 160.0, "HYPOTHESE"),
    "ep": cote("Plateaux acrylique : épaisseur", 3.0, "HYPOTHESE"),
    "z_inf": cote("Dessous du plateau inférieur au-dessus du sol", 52.0, "CONCEPTION"),
    "entretoise": cote("Entretoises laiton M3 entre plateaux", 40.0, "HYPOTHESE"),
    "entretoise_x": cote("Entretoises : demi-entraxe X", 100.0, "CONCEPTION"),
    "entretoise_y": cote("Entretoises : demi-entraxe Y", 70.0, "CONCEPTION"),
}

ROUE = {
    "d": cote("Roue : diamètre", 66.0, "HYPOTHESE", "65–66 mm du commerce"),
    "l": cote("Roue : largeur du pneu", 26.0, "HYPOTHESE"),
    "empattement": cote("Roues : demi-empattement (X)", 85.0, "CONCEPTION"),
    "voie": cote("Roues : demi-voie (Y, axe du pneu)", 96.0, "CONCEPTION"),
}

MOTEUR_TT = {
    "L": cote("Moteur TT à réducteur : longueur", 70.0, "HYPOTHESE"),
    "l": cote("Moteur TT à réducteur : largeur", 22.5, "HYPOTHESE"),
    "h": cote("Moteur TT à réducteur : hauteur", 37.0, "HYPOTHESE"),
    "axe_bord": cote("Moteur TT : axe de sortie depuis le bout du réducteur", 11.0, "HYPOTHESE"),
    "moteur_d": cote("Moteur TT : diamètre du moteur 130", 20.0, "HYPOTHESE"),
}

L298N = {
    "c": cote("L298N : côté du circuit", 43.0, "HYPOTHESE"),
    "dissip_l": cote("L298N : dissipateur largeur", 23.0, "HYPOTHESE"),
    "dissip_p": cote("L298N : dissipateur profondeur", 16.0, "HYPOTHESE"),
    "dissip_h": cote("L298N : dissipateur hauteur", 25.0, "HYPOTHESE"),
}

BATTERIE = {
    "L": cote("Support 2 × 18650 : longueur", 77.0, "HYPOTHESE"),
    "l": cote("Support 2 × 18650 : largeur", 41.0, "HYPOTHESE"),
    "h": cote("Support 2 × 18650 : hauteur", 21.0, "HYPOTHESE"),
    "cellule_d": cote("Cellule 18650 : diamètre", 18.4, "FABRICANT"),
    "cellule_L": cote("Cellule 18650 : longueur", 65.0, "FABRICANT"),
}

DCDC = {
    "servo_L": cote("DC-DC XL4015 5 A (rail servos) : longueur", 54.0, "HYPOTHESE"),
    "servo_l": cote("DC-DC XL4015 5 A : largeur", 23.0, "HYPOTHESE"),
    "logique_L": cote("DC-DC LM2596 (rail ESP32) : longueur", 43.0, "HYPOTHESE"),
    "logique_l": cote("DC-DC LM2596 : largeur", 21.0, "HYPOTHESE"),
}

INTER = {
    "L": cote("Interrupteur à bascule KCD1 : longueur", 21.0, "HYPOTHESE"),
    "l": cote("Interrupteur à bascule KCD1 : largeur", 15.0, "HYPOTHESE"),
}

RECEPTEUR_PS2 = {
    "L": cote("Récepteur manette PS2 : longueur", 46.0, "HYPOTHESE"),
    "l": cote("Récepteur manette PS2 : largeur", 25.0, "HYPOTHESE"),
    "h": cote("Récepteur manette PS2 : hauteur", 11.0, "HYPOTHESE"),
}

# Servomoteurs. Repère : origine au sommet de la cannelure, Z = sens de l'axe de sortie.
MG996R = {
    "L": cote("MG996R : longueur du corps", 40.7, "HYPOTHESE"),
    "l": cote("MG996R : largeur du corps", 19.7, "HYPOTHESE"),
    "H": cote("MG996R : hauteur hors tout (cannelure comprise)", 42.9, "HYPOTHESE"),
    "h_corps": cote("MG996R : hauteur du boîtier", 37.2, "HYPOTHESE"),
    "pattes_L": cote("MG996R : longueur hors pattes", 54.0, "HYPOTHESE"),
    "pattes_ep": cote("MG996R : épaisseur des pattes", 2.5, "HYPOTHESE"),
    "pattes_z": cote("MG996R : dessus des pattes depuis le fond", 28.6, "HYPOTHESE"),
    "trous_x": cote("MG996R : entraxe des trous de pattes (long)", 49.5, "HYPOTHESE"),
    "trous_y": cote("MG996R : entraxe des trous de pattes (large)", 10.0, "HYPOTHESE"),
    "axe_bord": cote("MG996R : axe de sortie depuis le bout du corps", 10.2, "HYPOTHESE"),
    "masse": cote("MG996R : masse (g)", 55.0, "HYPOTHESE"),
    "couple_48": cote("MG996R : couple de blocage à 4,8 V (kg·cm)", 9.4, "HYPOTHESE", "fiche usuelle"),
    "couple_6": cote("MG996R : couple de blocage à 6 V (kg·cm)", 11.0, "HYPOTHESE", "fiche usuelle"),
    "palonnier_d": cote("MG996R : palonnier rond diamètre", 25.0, "HYPOTHESE"),
    "palonnier_ep": cote("MG996R : palonnier rond épaisseur", 3.0, "HYPOTHESE"),
    "palonnier_r_trous": cote("MG996R : rayon des trous de fixation du palonnier", 8.5, "HYPOTHESE"),
}

SG90 = {
    "L": cote("SG90 : longueur du corps", 22.2, "HYPOTHESE"),
    "l": cote("SG90 : largeur du corps", 11.8, "HYPOTHESE"),
    "H": cote("SG90 : hauteur hors tout (cannelure comprise)", 31.0, "HYPOTHESE"),
    "h_corps": cote("SG90 : hauteur du boîtier", 22.7, "HYPOTHESE"),
    "pattes_L": cote("SG90 : longueur hors pattes", 32.2, "HYPOTHESE"),
    "pattes_ep": cote("SG90 : épaisseur des pattes", 2.5, "HYPOTHESE"),
    "pattes_z": cote("SG90 : dessus des pattes depuis le fond", 18.5, "HYPOTHESE"),
    "trous_x": cote("SG90 : entraxe des trous de pattes", 27.8, "HYPOTHESE"),
    "axe_bord": cote("SG90 : axe de sortie depuis le bout du corps", 5.9, "HYPOTHESE"),
    "masse": cote("SG90 : masse (g)", 9.0, "HYPOTHESE"),
    "couple_48": cote("SG90 : couple de blocage à 4,8 V (kg·cm)", 1.8, "HYPOTHESE"),
    "palonnier_L": cote("SG90 : palonnier double longueur", 32.0, "HYPOTHESE"),
    "palonnier_l": cote("SG90 : palonnier double largeur au moyeu", 7.0, "HYPOTHESE"),
    "palonnier_ep": cote("SG90 : palonnier épaisseur", 2.0, "HYPOTHESE"),
    "palonnier_trous": cote("SG90 : trous de fixation du palonnier depuis l'axe", 12.0, "HYPOTHESE"),
}

MASSES_DIVERSES = {
    "palonnier_mg": cote("Palonnier MG996R + vis (g)", 4.0, "HYPOTHESE"),
    "palonnier_sg": cote("Palonnier SG90 + vis (g)", 1.5, "HYPOTHESE"),
    "visserie_articulation": cote("Visserie par articulation (g)", 2.0, "HYPOTHESE", "4 vis + écrous M3"),
}

# ---------------------------------------------------------------------------------------------
# Bras (choix de conception)
# ---------------------------------------------------------------------------------------------
BRAS = {
    "x_base": cote("Bras : axe de la base (X sur le plateau supérieur)", 60.0, "CONCEPTION", "maquette 6 cm"),
    "L1": cote("Bras : épaule → coude (entraxe)", 100.0, "CONCEPTION", "maquette 10 cm"),
    "L2": cote("Bras : coude → poignet (entraxe)", 90.0, "CONCEPTION", "maquette 9 cm"),
    "ep_mg": cote("Bras : épaisseur des segments MG996R", 6.0, "CONCEPTION"),
    "ep_sg": cote("Bras : épaisseur des pièces SG90", 5.0, "CONCEPTION"),
    "largeur_seg1": cote("Bras : largeur du segment d'épaule", 32.0, "CONCEPTION"),
    "largeur_seg2": cote("Bras : largeur du segment de coude (côté poignet)", 26.0, "CONCEPTION"),
    "plateau_d": cote("Bras : diamètre du plateau tournant", 64.0, "CONCEPTION"),
    "plateau_ep": cote("Bras : épaisseur du plateau tournant", 6.0, "CONCEPTION"),
    "ecart_palonnier": cote("Bras : écart pièce / sommet de cannelure", 0.5, "CONCEPTION"),
    "poignet_tablette": cote("Bras : hauteur de la tablette du servo de sonde (depuis l'axe du poignet)", 25.0, "CONCEPTION"),
    "sonde_insertion": cote("Support de sonde : longueur de carte prise dans la pince", 15.0, "CONCEPTION"),
}

# ---------------------------------------------------------------------------------------------
# Boîtier (choix de conception)
# ---------------------------------------------------------------------------------------------
BOITIER = {
    "int_L": cote("Boîtier : longueur intérieure", 100.0, "CONCEPTION"),
    "int_l": cote("Boîtier : largeur intérieure", 72.0, "CONCEPTION"),
    "int_h": cote("Boîtier : hauteur intérieure (fond → dessous du couvercle)", 26.0, "CONCEPTION"),
    "paroi": cote("Boîtier : épaisseur des parois", 2.4, "CONCEPTION"),
    "fond": cote("Boîtier : épaisseur du fond", 2.4, "CONCEPTION"),
    "couvercle": cote("Boîtier : épaisseur du couvercle", 2.4, "CONCEPTION"),
    "levre": cote("Couvercle : hauteur de la lèvre de centrage", 3.0, "CONCEPTION"),
    "x_centre": cote("Boîtier : centre X sur le plateau supérieur", -40.0, "CONCEPTION"),
    "nb_leds": cote("Boîtier : LEDs d'état", 4, "CONCEPTION", "alimentation, Wi-Fi, mesure, erreur"),
    "nb_boutons": cote("Boîtier : boutons-poussoirs", 3, "CONCEPTION", "mesure, mission, réinitialisation"),
}

# ---------------------------------------------------------------------------------------------
# Terrain (repris de la maquette web, converti en mm)
# ---------------------------------------------------------------------------------------------
TERRAIN = {
    "L": cote("Terrain : longueur (X)", 4600.0, "CONCEPTION", "maquette 460 cm"),
    "l": cote("Terrain : largeur (Y)", 3000.0, "CONCEPTION", "maquette 300 cm"),
    "planche_l": cote("Planches : largeur (Y)", 1160.0, "CONCEPTION"),
    "planche_marge": cote("Planches : marge entre planches", 60.0, "CONCEPTION"),
    "rangs": (-440.0, -240.0, 240.0, 440.0),
    "pas_plantes": cote("Plantes : pas le long du rang", 140.0, "CONCEPTION"),
    "allee": cote("Allée centrale : demi-largeur aplanie", 180.0, "CONCEPTION"),
    "cloture_x": cote("Clôture : demi-longueur", 2050.0, "CONCEPTION"),
    "cloture_y": cote("Clôture : demi-largeur", 1280.0, "CONCEPTION"),
}
ZONES = [
    {"nom": "Zone A", "x0": -1500.0, "x1": -500.0, "plante": "seche"},
    {"nom": "Zone B", "x0": -500.0, "x1": 500.0, "plante": "mais"},
    {"nom": "Zone C", "x0": 500.0, "x1": 1500.0, "plante": "feuillus"},
]

# ---------------------------------------------------------------------------------------------
# Poses (angles en degrés, voir poses.py pour les conventions)
# ---------------------------------------------------------------------------------------------
POSES = {
    "transport": {"base": 0.0, "epaule": -40.0, "coude": 130.0, "poignet": -90.0, "sonde": 0.0},
    "cible_x": cote("Mesure : X de la pointe dans le sol (devant le robot)", 175.0, "CONCEPTION"),
    "profondeur": cote("Mesure : profondeur visée de la pointe", 40.0, "CONCEPTION", "exigence ≥ 30 mm"),
    "approche": cote("Mesure : hauteur de la pointe avant la descente verticale", 35.0, "CONCEPTION"),
}
# Plage de chaque servo (degrés d'articulation, convention de poses.py)
PLAGES = {
    "base": (-90.0, 90.0), "epaule": (-90.0, 90.0), "coude": (0.0, 180.0),
    "poignet": (-90.0, 90.0), "sonde": (-90.0, 90.0),
}
