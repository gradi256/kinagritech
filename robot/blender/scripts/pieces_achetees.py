"""Pièces ACHETÉES, modélisées aux cotes réelles (parametres.py ; incertitudes marquées A_MESURER).

Chaque fonction reçoit une matrice de placement monde et renvoie l'objet (ou la liste d'objets) créé.
Repères locaux :
  ESP32       origine au centre de la face inférieure du circuit, X = longueur (USB-C vers -X), Z vers le haut ;
  capteur     origine au milieu du bord haut (côté connecteur), la carte s'étend vers +Z jusqu'à la pointe,
              largeur selon X, composants sur la face +Y ;
  plaque      origine au centre de la face inférieure, X = sens des 30 colonnes ;
  LED/bouton  origine sur la surface de la plaque d'essai, au point d'insertion.
"""
import math

from mathutils import Matrix, Vector

import materiaux as MAT
from outils import (M, boite, boite_z, cylindre, multi, prisme, sphere_uv, texte, tube, oblong, marquer)
from parametres import BOUTON, CAPTEUR, ESP32, FIL, LED, PLAQUE, USBC_CABLE, mm

ACHETE = "achete"


# ---------------------------------------------------------------------------------------------
# ESP32 DevKit (USB-C)
# ---------------------------------------------------------------------------------------------


def esp32(m, coll):
    L, l, ep = ESP32["L"], ESP32["l"], ESP32["ep"]
    n, pas, entraxe = ESP32["broches"], ESP32["pas"], ESP32["entraxe"]
    mx0 = L / 2 - ESP32["module_L"]  # module affleurant le bout opposé à l'USB
    xs = [(i - (n - 1) / 2) * pas for i in range(n)]

    def circuit(bm):
        boite(bm, L, l, ep, 0, 0, ep / 2)

    def pastilles(bm):
        for s in (-1, 1):
            for x in xs:
                cylindre(bm, 0.9, 0.08, x, s * entraxe / 2, ep + 0.04, seg=12)
        for sx in (-1, 1):
            for sy in (-1, 1):
                cylindre(bm, 1.6, 0.08, sx * (L / 2 - 2.2), sy * (l / 2 - 2.2), ep + 0.04, seg=16)

    def broches(bm):
        for s in (-1, 1):
            for x in xs:
                boite_z(bm, x - 0.32, x + 0.32, s * entraxe / 2 - 0.32, s * entraxe / 2 + 0.32, -8.5, ep + 1.2)
                cylindre(bm, 0.75, 0.6, x, s * entraxe / 2, ep + 0.3, seg=10, r2=0.35)  # soudure

    def plastiques(bm):
        h = ESP32["entretoise"]
        for s in (-1, 1):
            boite(bm, n * pas, pas, h, 0, s * entraxe / 2, -h / 2)
        # puces : convertisseur USB-série, régulateur, boutons EN/BOOT
        boite(bm, 6.0, 4.0, 1.4, -14.0, 3.5, ep + 0.7)
        boite(bm, 6.5, 3.5, 1.6, -18.0, -5.5, ep + 0.8)
        for s in (-1, 1):
            boite(bm, 3.5, 4.2, 1.2, -L / 2 + 7.5, s * 9.2, ep + 0.6)

    def metal(bm):
        # bouton EN/BOOT (dessus métallique), languette du régulateur, blindage du module
        for s in (-1, 1):
            boite(bm, 2.8, 3.4, 0.3, -L / 2 + 7.5, s * 9.2, ep + 1.35)
        boite(bm, 3.0, 3.5, 0.3, -18.0, -8.6, ep + 0.15)
        bl = ESP32["blindage_L"]
        boite(bm, bl, 16.0, ESP32["blindage_h"], mx0 + 0.8 + bl / 2, 0, ep + 0.8 + ESP32["blindage_h"] / 2)
        # embase USB-C (oblongue), débordant du bord -X
        lu, hu, pu = ESP32["usbc_l"], ESP32["usbc_h"], ESP32["usbc_p"]
        xu = -L / 2 - ESP32["usbc_debord"] + pu / 2
        prisme(bm, oblong(lu, hu), -pu / 2, pu / 2, M(xu, 0, ep + hu / 2, ry=90) @ Matrix.Rotation(math.pi / 2, 4, "Z"))

    def module(bm):
        boite(bm, ESP32["module_L"], ESP32["module_l"], 0.8, mx0 + ESP32["module_L"] / 2, 0, ep + 0.4)

    def antenne(bm):
        x0 = mx0 + ESP32["blindage_L"] + 1.6
        for k in range(6):
            boite(bm, 0.5, 13.0, 0.05, x0 + k * 1.1, 0, ep + 0.83)
        boite(bm, 0.5, 13.0, 0.05, x0 + 6 * 1.1, 0, ep + 0.83)

    def ouverture_usb(bm):
        xu = -L / 2 - ESP32["usbc_debord"] - 0.01
        boite(bm, 0.2, ESP32["usbc_l"] - 1.2, ESP32["usbc_h"] - 1.0, xu, 0, ep + ESP32["usbc_h"] / 2)

    def leds_cms(bm):
        boite(bm, 1.6, 0.8, 0.5, -8.0, -8.0, ep + 0.25)
        boite(bm, 1.6, 0.8, 0.5, -8.0, 8.0, ep + 0.25)

    def composants(bm):
        for i, (x, y) in enumerate([(-4, 5), (-2, 5), (0, -5), (2, -5), (-6, -2), (-10, -2), (-21, 3)]):
            boite(bm, 1.6, 0.8, 0.6, x, y, ep + 0.3)

    obj = multi("ESP32_DevKit_USBC", [
        (MAT.obtenir("pcb_noir"), circuit),
        (MAT.obtenir("etain"), pastilles),
        (MAT.obtenir("or"), broches),
        (MAT.obtenir("noir"), plastiques),
        (MAT.obtenir("blindage"), metal),
        (MAT.obtenir("pcb_bleu"), module),
        (MAT.obtenir("or"), antenne),
        (MAT.obtenir("noir_mat"), ouverture_usb),
        (MAT.obtenir("rouge"), leds_cms),
        (MAT.obtenir("condensateur"), composants),
    ], coll, ACHETE, "Carte ESP32 (DevKit USB-C)", m=m)
    tx = texte("ESP32_marquage", "ESP32-WROOM-32", 1.5,
               m @ M(mx0 + 0.8 + ESP32["blindage_L"] / 2, 0, ep + 0.8 + ESP32["blindage_h"] + 0.02, rz=90),
               coll, ACHETE, "Carte ESP32 (DevKit USB-C)", MAT.obtenir("gris"))
    return [obj, tx]


# ---------------------------------------------------------------------------------------------
# Capteur capacitif d'humidité v1.2
# ---------------------------------------------------------------------------------------------


def capteur(m, coll):
    L, l, ep, b = CAPTEUR["L"], CAPTEUR["l"], CAPTEUR["ep"], CAPTEUR["biseau"]
    contour = [(-l / 2, 0), (l / 2, 0), (l / 2, L - b), (1.2, L), (-1.2, L), (-l / 2, L - b)]
    rot = M(rx=90)  # polygone (x, z) extrudé selon Y

    def circuit(bm):
        prisme(bm, contour, -ep / 2, ep / 2, rot)

    def serigraphie(bm):
        z = L - CAPTEUR["ligne_max"]
        boite(bm, l - 1.0, 0.03, 0.6, 0, ep / 2 + 0.015, z)  # trait d'enfoncement maximal
        for s in (-1, 1):  # cadre de la zone composants
            boite(bm, 0.35, 0.03, CAPTEUR["zone_composants"] - 2, s * (l / 2 - 1.0), ep / 2 + 0.015, CAPTEUR["zone_composants"] / 2)
        boite(bm, l - 2.0, 0.03, 0.35, 0, ep / 2 + 0.015, CAPTEUR["zone_composants"])

    def puces(bm):
        boite(bm, 4.0, 1.5, 5.0, 1.5, ep / 2 + 0.75, 14.0)   # TLC555 (SOIC-8)
        boite(bm, 2.9, 1.1, 1.6, -6.5, ep / 2 + 0.55, 15.0)  # régulateur 662K (SOT-23)
        for z in (9.0, 11.5, 19.0):
            boite(bm, 1.25, 0.5, 2.0, -7.0, ep / 2 + 0.25, z)

    def broches_puces(bm):
        for k in range(4):
            for s in (-1, 1):
                boite(bm, 0.8, 0.3, 0.4, 1.5 + s * 2.4, ep / 2 + 0.15, 12.1 + k * 1.27)

    def passifs(bm):
        for (x, z) in ((7.0, 9.0), (7.0, 12.0), (7.0, 18.0), (-3.0, 20.5), (4.5, 20.5)):
            boite(bm, 1.25, 0.5, 2.0, x, ep / 2 + 0.25, z)

    def connecteur(bm):
        boite_z(bm, -CAPTEUR["ph_l"] / 2, CAPTEUR["ph_l"] / 2, ep / 2, ep / 2 + CAPTEUR["ph_p"], -0.8, CAPTEUR["ph_h"] - 0.8)

    def connecteur_creux(bm):
        boite_z(bm, -CAPTEUR["ph_l"] / 2 + 0.8, CAPTEUR["ph_l"] / 2 - 0.8, ep / 2 + 0.8,
                ep / 2 + CAPTEUR["ph_p"] - 0.8, -0.85, -0.6)

    obj = multi("Capteur_capacitif_v1.2", [
        (MAT.obtenir("pcb_capteur"), circuit),
        (MAT.obtenir("silk"), serigraphie),
        (MAT.obtenir("noir"), puces),
        (MAT.obtenir("etain"), broches_puces),
        (MAT.obtenir("condensateur"), passifs),
        (MAT.obtenir("creme"), connecteur),
        (MAT.obtenir("noir_mat"), connecteur_creux),
    ], coll, ACHETE, "Capteur capacitif d'humidité v1.2", m=m)
    # Marquage sérigraphié le long de la carte, face composants
    t1 = texte("Capteur_marquage", "Capacitive Soil\nMoisture Sensor v1.2", 2.6, m @ M(0, ep / 2 + 0.03, 44.0) @ M(rx=-90) @ M(rz=-90),
               coll, ACHETE, "Capteur capacitif d'humidité v1.2", MAT.obtenir("silk"))
    t2 = texte("Capteur_broches", "AOUT VCC GND", 1.3, m @ M(0, ep / 2 + 0.03, 7.6) @ M(rx=-90),
               coll, ACHETE, "Capteur capacitif d'humidité v1.2", MAT.obtenir("silk"))
    # Câble PH2.0 fourni avec le capteur (noir, rouge, jaune), qui remonte vers le support
    cables = []
    for i, c in enumerate(("noir", "rouge", "jaune")):
        x = (i - 1) * 2.0
        y0 = ep / 2 + CAPTEUR["ph_p"] / 2
        pts = [(x, y0, -0.8), (x, y0, -6), (x * 1.2, y0 + 1.5, -14), (x * 1.5, y0 + 6.5, -22)]
        pw = [tuple(m @ Vector([mm(c_) for c_ in p]) * 1000) for p in pts]
        cables.append(tube(f"Capteur_cable_{c}", pw, 0.55, coll, ACHETE,
                           "Capteur capacitif d'humidité v1.2", MAT.obtenir("fil_" + c)))
    return [obj, t1, t2] + cables


# ---------------------------------------------------------------------------------------------
# Plaque d'essai 400 points
# ---------------------------------------------------------------------------------------------


def trous_plaque():
    """Positions (x, y) des 400 trous, dans le repère de la plaque (mm)."""
    pas = PLAQUE["pas"]
    pts = []
    for i in range(PLAQUE["colonnes"]):
        x = (i - (PLAQUE["colonnes"] - 1) / 2) * pas
        for k in range(5):
            pts.append((x, 3.81 + k * pas))
            pts.append((x, -3.81 - k * pas))
    for g in range(5):
        for k in range(5):
            x = (g * 6 + k - 14) * pas
            for y in (20.32, 22.86, -20.32, -22.86):
                pts.append((x, y))
    return pts


def plaque_essai(m, coll):
    L, l, h = PLAQUE["L"], PLAQUE["l"], PLAQUE["h"]
    trous = trous_plaque()
    assert len(trous) == 400

    def corps(bm):
        boite(bm, L, l, h, 0, 0, h / 2)

    def creux(bm):
        for x, y in trous:
            boite(bm, 1.0, 1.0, 0.6, x, y, h - 0.29)
        boite(bm, L - 4, 2.2, 0.6, 0, 0, h - 0.29)  # canal central

    def rouge(bm):
        for s in (-1, 1):
            boite(bm, 74.0, 0.5, 0.05, 0, s * 25.0, h + 0.02)

    def bleu(bm):
        for s in (-1, 1):
            boite(bm, 74.0, 0.5, 0.05, 0, s * 18.2, h + 0.02)

    obj = multi("Plaque_essai_400", [
        (MAT.obtenir("blanc"), corps), (MAT.obtenir("trou"), creux),
        (MAT.obtenir("rail_rouge"), rouge), (MAT.obtenir("rail_bleu"), bleu),
    ], coll, ACHETE, "Plaque d'essai 400 points", m=m)
    objs = [obj]
    for i, lettre in enumerate("abcde"):
        objs.append(texte(f"Plaque_lettre_{lettre}", lettre, 1.6, m @ M(-L / 2 + 1.6, -3.81 - i * 2.54, h + 0.02),
                          coll, ACHETE, "Plaque d'essai 400 points", MAT.obtenir("gris")))
        objs.append(texte(f"Plaque_lettre_{'jihgf'[i]}", "jihgf"[i], 1.6, m @ M(-L / 2 + 1.6, 3.81 + (4 - i) * 2.54, h + 0.02),
                          coll, ACHETE, "Plaque d'essai 400 points", MAT.obtenir("gris")))
    for c in (1, 5, 10, 15, 20, 25, 30):
        x = (c - 1 - 14.5) * 2.54
        objs.append(texte(f"Plaque_num_{c}", str(c), 1.4, m @ M(x, 15.9, h + 0.02),
                          coll, ACHETE, "Plaque d'essai 400 points", MAT.obtenir("gris")))
    return objs


def trou(colonne, rangee):
    """Coordonnées (x, y) d'un trou de la zone centrale : colonne 1..30, rangée 'a'..'j'."""
    x = (colonne - 1 - 14.5) * PLAQUE["pas"]
    k = "abcdefghij".index(rangee)
    y = -3.81 - (4 - k) * 2.54 if k < 5 else 3.81 + (k - 5) * 2.54
    return x, y


# ---------------------------------------------------------------------------------------------
# LED verte 5 mm et bouton-poussoir 6 × 6 mm
# ---------------------------------------------------------------------------------------------


def led(nom, m, coll, hauteur_pattes, allumee=False):
    d, h = LED["d"], LED["h"]

    def pattes(bm):
        for s in (-1, 1):
            boite_z(bm, s * 1.27 - 0.25, s * 1.27 + 0.25, -0.25, 0.25, -6.0, hauteur_pattes + 0.5)

    def corps(bm):
        z0 = hauteur_pattes
        cylindre(bm, LED["collerette"] / 2, 1.0, 0, 0, z0 + 0.5, seg=24)
        cylindre(bm, d / 2, h - d / 2 - 1.0, 0, 0, z0 + 1.0 + (h - d / 2 - 1.0) / 2, seg=24)
        sphere_uv(bm, d / 2, 0, 0, z0 + h - d / 2, seg=24, anneaux=12)  # dôme (moitié basse cachée)

    obj = multi(nom, [(MAT.obtenir("acier"), pattes), (MAT.obtenir("led_on" if allumee else "led_off"), corps)],
                coll, ACHETE, "LED verte 5 mm", m=m, lisse=True, angle=40)
    return obj


def bouton(nom, m, coll):
    c, h = BOUTON["c"], BOUTON["h"]

    def pattes(bm):
        for sx in (-1, 1):
            for sy in (-1, 1):
                boite_z(bm, sx * 3.25 - 0.35, sx * 3.25 + 0.35, sy * 2.25 - 0.2, sy * 2.25 + 0.2, -5.0, 1.0)
        boite(bm, c, c, 0.3, 0, 0, h + 0.15)

    def corps(bm):
        boite(bm, c, c, h, 0, 0, h / 2)
        cylindre(bm, 1.75, 0.6, 0, 0, h + 0.6, seg=20)

    def capuchon(bm):
        cylindre(bm, BOUTON["cap_d"] / 2, BOUTON["cap_h"], 0, 0, h + 0.9 + BOUTON["cap_h"] / 2, seg=28)

    return multi(nom, [(MAT.obtenir("acier"), pattes), (MAT.obtenir("noir"), corps), (MAT.obtenir("rouge"), capuchon)],
                 coll, ACHETE, "Bouton-poussoir 6 × 6 mm", m=m, lisse=True, angle=40)


# ---------------------------------------------------------------------------------------------
# Fils de connexion (Dupont) et câble USB-C
# ---------------------------------------------------------------------------------------------


def fil_dupont(nom, pts, couleur, coll, bouts=(True, True)):
    """Fil Dupont passant par des points monde (mm), avec un boîtier noir à chaque bout."""
    objs = [tube(nom, pts, FIL["d"] / 2, coll, ACHETE, "Fils de connexion (jumpers)", MAT.obtenir("fil_" + couleur))]
    for k, (i, j) in enumerate(((0, 1), (-1, -2))):
        if not bouts[k]:
            continue
        a, b = Vector(pts[i]), Vector(pts[j])
        d = (b - a).normalized()
        centre = a + d * (FIL["boitier"] / 2)
        rot = d.to_track_quat("Z", "Y").to_matrix().to_4x4()
        mw = Matrix.Translation(centre / 1000.0) @ rot

        def bt(bm):
            boite(bm, FIL["boitier_c"], FIL["boitier_c"], FIL["boitier"])

        objs.append(multi(f"{nom}_bout{k}", [(MAT.obtenir("noir"), bt)], coll, ACHETE,
                          "Fils de connexion (jumpers)", m=mw))
    return objs


def cable_usbc(m, coll):
    """Câble USB-C acheté, posé au sol en boucle lâche (il ne fait pas partie du robot monté)."""
    pts = []
    for i in range(40):
        t = i / 39
        a = t * 2.6 * math.pi
        r = 70 + 25 * math.sin(3 * a)
        pts.append((r * math.cos(a) + 40 * t, r * math.sin(a), USBC_CABLE["d"] / 2 + 0.2 + 0.8 * math.sin(5 * a) ** 2))
    pw = [tuple(m @ Vector([mm(c) for c in p]) * 1000) for p in pts]
    objs = [tube("Cable_USBC", pw, USBC_CABLE["d"] / 2, coll, ACHETE, "Câble USB-C", MAT.obtenir("noir"), resolution=6)]

    def fiche(bm):
        boite(bm, 20.0, 12.0, 6.5)

    def metal_c(bm):
        prisme(bm, oblong(8.3, 2.5), 0, 6.5, M(-10.0, 0, 0, ry=-90) @ Matrix.Rotation(math.pi / 2, 4, "Z"))

    def metal_a(bm):
        boite(bm, 12.0, 12.0, 4.5, 15.5, 0, 0)

    for k, (i, j, metal) in enumerate(((0, 1, metal_c), (-1, -2, metal_a))):
        a, b = Vector(pts[i]), Vector(pts[j])
        d = (a - b).normalized()
        ang = math.atan2(d.y, d.x)
        mw = m @ M(a.x + 10 * d.x, a.y + 10 * d.y, 3.4, rz=math.degrees(ang) + 180)
        objs.append(multi(f"Cable_USBC_fiche{k}", [(MAT.obtenir("noir"), fiche), (MAT.obtenir("acier"), metal)],
                          coll, ACHETE, "Câble USB-C", m=mw))
    return objs
