"""Bras imprimable à 5 servos : support de base, plateau tournant, épaule, coude, poignet, support de sonde.

Repère du bras « A » : origine sur le dessus du plateau supérieur, à l'aplomb de l'axe de la base
(robot X = BRAS["x_base"], Y = 0). Pose zéro : tous les segments à la verticale.

Articulations (objets vides, pivot exactement sur l'axe de sortie du servo, au sommet de la cannelure) :
  Servo_1_Base      rotation autour de Z (lacet)
  Servo_2_Epaule    rotation autour de Y (angle > 0 : le segment bascule vers l'avant +X)
  Servo_3_Coude     rotation autour de Y
  Servo_4_Poignet   rotation autour de Y
  Servo_5_Sonde     rotation autour de l'axe de la sonde (Z local)
  Pointe_Sonde      repère de la pointe du capteur (mesures)

Les pièces imprimées sont stockées dans leur orientation d'impression (Z objet = Z d'impression, posées
sur z = 0) ; la matrice de l'objet les replace sur le robot. Les STL sont donc exportés tels quels.
"""
import math

from mathutils import Matrix, Vector

import materiaux as MAT
import pieces_achetees as PA
import pieces_simulees as PS
from outils import (M, boite, boite_z, collection, cylindre, enveloppe, multi, oblong, parenter, prisme, solide, vide)
from parametres import (BRAS, CAPTEUR, JEU, MASSES_DIVERSES, MG996R, SG90, TROU_M2, TROU_M2_TARAUDE, TROU_M3,
                        TROU_M3_TARAUDE, mm)

SIM = "simule"
PIECE_BRAS = "Bras imprimé en 3D"

# ---------------------------------------------------------------------------------------------
# Géométrie dérivée des cotes (mm, repère A)
# ---------------------------------------------------------------------------------------------
G = {}
G["e"] = BRAS["ecart_palonnier"]
G["z1"] = MG996R["H"]                                                     # cannelure de la base
G["disque"] = (G["z1"] + G["e"], G["z1"] + G["e"] + BRAS["plateau_ep"])   # plateau tournant (z)
G["z2"] = G["disque"][1] + MG996R["l"] / 2                                # axe de l'épaule
G["y2"] = MG996R["H"] - MG996R["h_corps"] / 2                             # cannelure épaule (corps centré)
G["y_mur"] = G["y2"] - MG996R["H"] + MG996R["pattes_z"] - MG996R["pattes_ep"]  # face d'appui des pattes
G["seg1"] = (G["y2"] + G["e"], G["y2"] + G["e"] + BRAS["ep_mg"])          # segment d'épaule (y)
G["y3"] = G["seg1"][1] + MG996R["pattes_ep"] + MG996R["H"] - MG996R["pattes_z"]
G["z3"] = G["z2"] + BRAS["L1"]
G["seg2"] = (G["y3"] + G["e"], G["y3"] + G["e"] + BRAS["ep_mg"])          # segment de coude (y)
G["y4"] = G["seg2"][1] + SG90["pattes_ep"] + SG90["H"] - SG90["pattes_z"]
G["z4"] = G["z3"] + BRAS["L2"]
G["seg3"] = (G["y4"] + G["e"], G["y4"] + G["e"] + BRAS["ep_sg"])          # poignet (y)
G["y5"] = G["seg3"][0] - JEU - SG90["l"] / 2                              # axe du servo de sonde
G["tablette"] = (G["z4"] + BRAS["poignet_tablette"], G["z4"] + BRAS["poignet_tablette"] + BRAS["ep_sg"])
G["z5"] = G["tablette"][1] + SG90["H"] - SG90["pattes_z"] + SG90["pattes_ep"]  # cannelure servo de sonde
G["sonde_haut"] = 5.5 + 5.0                                               # bord haut du capteur (repère J5)
G["pointe"] = G["sonde_haut"] + CAPTEUR["L"]                              # pointe (repère J5, selon +Z)
XC_MG = (MG996R["axe_bord"] - (MG996R["L"] - MG996R["axe_bord"])) / 2     # centre du corps MG996R (repère servo)
XC_SG = (SG90["axe_bord"] - (SG90["L"] - SG90["axe_bord"])) / 2


def repere(o, X, Y, Z):
    """Matrice de repère (origine o en mm, axes donnés en colonnes)."""
    m = Matrix.Identity(4)
    for i, v in enumerate((X, Y, Z)):
        for k in range(3):
            m[k][i] = v[k]
    m.translation = Vector([mm(c) for c in o])
    return m


# Repères servo (repère A) : origine au sommet de la cannelure, Z = axe de sortie
F_BASE = repere((0, 0, G["z1"]), (1, 0, 0), (0, 1, 0), (0, 0, 1))
F_EPAULE = repere((0, G["y2"], G["z2"]), (1, 0, 0), (0, 0, -1), (0, 1, 0))
F_COUDE = repere((0, G["y3"], G["z3"]), (0, 0, 1), (1, 0, 0), (0, 1, 0))
F_POIGNET = repere((0, G["y4"], G["z4"]), (0, 0, 1), (1, 0, 0), (0, 1, 0))
F_SONDE = repere((0, G["y5"], G["z5"]), (1, 0, 0), (0, 1, 0), (0, 0, 1))


def racine_monde():
    return M(BRAS["x_base"], 0, PS.Z_SUP_HAUT)


def trous_pied_base():
    """Trous de fixation du support de base dans le plateau supérieur (repère robot, mm)."""
    return [(BRAS["x_base"] + XC_MG + dx, dy) for dx in (-16.0, 16.0) for dy in (-17.5, 17.5)]


# ---------------------------------------------------------------------------------------------
# Aides de construction (repère A)
# ---------------------------------------------------------------------------------------------


def plaque_xz(bm, pts, y0, y1):
    """Polygone dans le plan (x, z) extrudé entre y0 et y1."""
    prisme(bm, pts, -y1, -y0, M(rx=90))


def oblong_z(longueur, largeur, cx, cz):
    return [(y + cx, x + cz) for x, y in oblong(longueur, largeur)]


def trous_palonnier_mg(cx, cz, y0, y1, liste):
    """Logement du palonnier rond MG996R sur la face y0, trou central et 4 trous de vis (axe Y)."""
    rp = MG996R["palonnier_d"] / 2 + JEU
    prof = MG996R["palonnier_ep"] - G["e"]
    liste.append(lambda bm: cylindre(bm, rp, prof + 0.1, cx, y0 + (prof - 0.1) / 2, cz, axe="Y", seg=64))
    liste.append(lambda bm: cylindre(bm, 4.0, y1 - y0 + 2, cx, (y0 + y1) / 2, cz, axe="Y", seg=32))
    for k in range(4):
        a = math.radians(45 + 90 * k)
        r = MG996R["palonnier_r_trous"]
        liste.append(lambda bm, a=a: cylindre(bm, TROU_M2 / 2, y1 - y0 + 2, cx + r * math.cos(a), (y0 + y1) / 2,
                                              cz + r * math.sin(a), axe="Y", seg=16))


def fenetre_servo(typ, frame_pos, axe_long, liste, y0, y1, trous=True):
    """Fenêtre de passage du corps d'un servo dans une plaque (x, z) + trous de pattes.

    ``frame_pos`` = (x, z) de l'axe ; ``axe_long`` = +1 si le corps s'étend vers -Z depuis l'axe.
    """
    S = MG996R if typ == "MG996R" else SG90
    x, z = frame_pos
    e, L, l = S["axe_bord"], S["L"], S["l"]
    za, zb = z - (L - e) - JEU, z + e + JEU
    liste.append(lambda bm: boite_z(bm, x - l / 2 - JEU, x + l / 2 + JEU, y0 - 1, y1 + 1, za, zb))
    if trous:
        xc = XC_MG if typ == "MG996R" else XC_SG
        zc = z + xc
        for s in (-1, 1):
            if typ == "MG996R":
                for dx in (-S["trous_y"] / 2, S["trous_y"] / 2):
                    liste.append(lambda bm, dx=dx, s=s: cylindre(bm, TROU_M3_TARAUDE / 2, y1 - y0 + 2, x + dx, (y0 + y1) / 2,
                                                                 zc + s * S["trous_x"] / 2, axe="Y", seg=16))
            else:
                liste.append(lambda bm, s=s: cylindre(bm, TROU_M2_TARAUDE / 2, y1 - y0 + 2, x, (y0 + y1) / 2,
                                                      zc + s * S["trous_x"] / 2, axe="Y", seg=16))


def logement_palonnier_sg(cx, cz, y0, y1, liste, axe="Z"):
    """Logement du palonnier double SG90 (le long de Z) sur la face y0, trou central, 2 trous de vis."""
    prof = SG90["palonnier_ep"] - G["e"]
    lg = SG90["palonnier_L"] + 2 * JEU
    lr = SG90["palonnier_l"] + 2 * JEU
    liste.append(lambda bm: plaque_xz(bm, oblong_z(lg, lr, cx, cz), y0 - 0.1, y0 + prof))
    liste.append(lambda bm: cylindre(bm, 3.0, y1 - y0 + 2, cx, (y0 + y1) / 2, cz, axe="Y", seg=24))
    for s in (-1, 1):
        liste.append(lambda bm, s=s: cylindre(bm, TROU_M2 / 2, y1 - y0 + 2, cx, (y0 + y1) / 2,
                                              cz + s * SG90["palonnier_trous"], axe="Y", seg=16))


# ---------------------------------------------------------------------------------------------
# Les six pièces imprimées
# ---------------------------------------------------------------------------------------------


def piece_support_base():
    hx = MG996R["L"] / 2 + JEU + 2.4
    hy = MG996R["l"] / 2 + JEU + 2.4
    zt = MG996R["pattes_z"] - MG996R["pattes_ep"]
    xc = XC_MG
    lx = MG996R["trous_x"] / 2 + TROU_M3_TARAUDE / 2 + 2.5
    pos = [
        lambda bm: boite_z(bm, xc - hx, xc + hx, -hy, hy, 0, zt),
        lambda bm: boite_z(bm, xc - hx, xc + hx, -hy - 10, hy + 10, 0, 3.0),
    ]
    for s in (-1, 1):
        prof = [(xc + s * (hx - 0.01), zt - 11.6 - (lx - hx)), (xc + s * lx, zt - 11), (xc + s * lx, zt), (xc + s * (hx - 0.01), zt)]
        pos.append(lambda bm, prof=prof: plaque_xz(bm, prof, -hy, hy))
    neg = [lambda bm: boite_z(bm, xc - MG996R["L"] / 2 - JEU, xc + MG996R["L"] / 2 + JEU,
                              -MG996R["l"] / 2 - JEU, MG996R["l"] / 2 + JEU, -1, zt + 1)]
    for s in (-1, 1):
        for dy in (-MG996R["trous_y"] / 2, MG996R["trous_y"] / 2):
            neg.append(lambda bm, s=s, dy=dy: cylindre(bm, TROU_M3_TARAUDE / 2, 9, xc + s * MG996R["trous_x"] / 2, dy, zt - 3.5, seg=16))
        for dy in (-17.5, 17.5):
            neg.append(lambda bm, s=s, dy=dy: cylindre(bm, TROU_M3 / 2, 6, xc + s * 16.0, dy, 1.5, seg=16))
    neg.append(lambda bm: boite_z(bm, xc - hx - 1, xc - hx + 3.0, -5, 5, -1, 8))  # sortie du câble
    return pos, neg


def piece_plateau_tournant():
    d0, d1 = G["disque"]
    ym = G["y_mur"]
    zh = G["z2"] + MG996R["l"] / 2 + 7.0
    xa, xb = -44.0, 24.0
    pos = [
        lambda bm: cylindre(bm, BRAS["plateau_d"] / 2, d1 - d0, 0, 0, (d0 + d1) / 2, seg=96),
        lambda bm: boite_z(bm, xa, xb, ym - 4.0, ym, d0, zh),
        lambda bm: boite_z(bm, xa, xa + 4.0, -20.0, ym - 3.9, d0, zh),
        lambda bm: boite_z(bm, xb - 4.0, xb, -20.0, ym - 3.9, d0, zh),
    ]
    neg = []
    rp = MG996R["palonnier_d"] / 2 + JEU
    prof = MG996R["palonnier_ep"] - G["e"]
    neg.append(lambda bm: cylindre(bm, rp, prof + 0.1, 0, 0, d0 + (prof - 0.1) / 2, seg=64))
    neg.append(lambda bm: cylindre(bm, 4.0, 10, 0, 0, (d0 + d1) / 2, seg=32))
    for k in range(4):
        a = math.radians(45 + 90 * k)
        r = MG996R["palonnier_r_trous"]
        neg.append(lambda bm, a=a: cylindre(bm, TROU_M2 / 2, 10, r * math.cos(a), r * math.sin(a), (d0 + d1) / 2, seg=16))
    # fenêtre du servo d'épaule (corps couché, axe selon +Y) et trous des pattes
    neg.append(lambda bm: boite_z(bm, -(MG996R["L"] - MG996R["axe_bord"]) - JEU, MG996R["axe_bord"] + JEU,
                                  ym - 4.1, ym + 0.1, d1, d1 + MG996R["l"] + JEU))
    for s in (-1, 1):
        for dz in (-MG996R["trous_y"] / 2, MG996R["trous_y"] / 2):
            neg.append(lambda bm, s=s, dz=dz: cylindre(bm, TROU_M3_TARAUDE / 2, 6, XC_MG + s * MG996R["trous_x"] / 2, ym - 2,
                                                       G["z2"] + dz, axe="Y", seg=16))
    return pos, neg


def piece_segment_epaule():
    y0, y1 = G["seg1"]
    z2, z3 = G["z2"], G["z3"]
    pos = [lambda bm: plaque_xz(bm, enveloppe([(0, z2, BRAS["largeur_seg1"] / 2), (0, z3 + 4.0, BRAS["largeur_seg1"] / 2 + 1)], 64), y0, y1)]
    neg = []
    trous_palonnier_mg(0, z2, y0, y1, neg)
    fenetre_servo("MG996R", (0, z3), 1, neg, y0, y1)
    neg.append(lambda bm: plaque_xz(bm, oblong_z(40.0, 12.0, 0, (z2 + 12.8 + z3 - 30.8) / 2), y0 - 1, y1 + 1))
    return pos, neg


def piece_segment_coude():
    y0, y1 = G["seg2"]
    z3, z4 = G["z3"], G["z4"]
    pos = [lambda bm: plaque_xz(bm, enveloppe([(0, z3, 16.0), (0, z4 + 2.0, BRAS["largeur_seg2"] / 2)], 64), y0, y1)]
    neg = []
    trous_palonnier_mg(0, z3, y0, y1, neg)
    fenetre_servo("SG90", (0, z4), 1, neg, y0, y1)
    neg.append(lambda bm: plaque_xz(bm, oblong_z(44.0, 10.0, 0, (z3 + 12.8 + z4 - 16.6) / 2), y0 - 1, y1 + 1))
    return pos, neg


def piece_poignet():
    y0, y1 = G["seg3"]
    z4 = G["z4"]
    t0, t1 = G["tablette"]
    y5 = G["y5"]
    ys = y5 - SG90["l"] / 2 - JEU - 2.5
    pos = [
        lambda bm: boite_z(bm, -10.0, 10.0, y0, y1, z4 - SG90["palonnier_L"] / 2 - 3.5, t1),
        lambda bm: boite_z(bm, -23.0, 12.5, ys, y1, t0, t1),
        # raidisseur triangulaire sous la tablette, côté opposé au corps du servo de sonde
        lambda bm: prisme(bm, [(y0 + 0.5, t0 + 0.5), (y0 - 12.6, t0 + 0.5), (y0 + 0.5, t0 - 12.0)], 7.0, 10.0, _yz_vers_xyz()),
    ]
    neg = []
    logement_palonnier_sg(0, z4, y0, y1, neg)
    e, L = SG90["axe_bord"], SG90["L"]
    neg.append(lambda bm: boite_z(bm, -(L - e) - JEU, e + JEU, y5 - SG90["l"] / 2 - JEU, y0, t0 - 1, t1 + 1))
    for s in (-1, 1):
        neg.append(lambda bm, s=s: cylindre(bm, TROU_M2_TARAUDE / 2, t1 - t0 + 1.0, XC_SG + s * SG90["trous_x"] / 2, y5,
                                            (t0 + t1) / 2 + 0.5, seg=16))
    return pos, neg


def _yz_vers_xyz():
    """Matrice qui envoie un polygone (y, z) extrudé selon « z » vers le repère A (extrusion selon X)."""
    m = Matrix.Identity(4)
    # colonnes : poly X -> A Y, poly Y -> A Z, extrusion -> A X
    m[0][0], m[1][0], m[2][0] = 0, 1, 0
    m[0][1], m[1][1], m[2][1] = 0, 0, 1
    m[0][2], m[1][2], m[2][2] = 1, 0, 0
    return m


def piece_support_sonde():
    """Support de sonde (repère J5 : u = x, v = y - y5, w = z - z5) converti en repère A."""
    oy, oz = G["y5"], G["z5"]
    sh = G["sonde_haut"]

    def B(bm, u0, u1, v0, v1, w0, w1):
        boite_z(bm, u0, u1, oy + v0, oy + v1, oz + w0, oz + w1)

    pos = [
        lambda bm: B(bm, -15.0, 15.0, -18.5, 18.5, G["e"], 7.5),
        lambda bm: B(bm, -15.0, 15.0, -5.0, 11.0, 5.5, sh + BRAS["sonde_insertion"]),
    ]
    haut = sh + BRAS["sonde_insertion"]
    prof = SG90["palonnier_ep"] - G["e"]
    lg = SG90["palonnier_L"] + 2 * JEU
    lr = SG90["palonnier_l"] + 2 * JEU
    # Palonnier double orienté selon v : ses deux bras dépassent du corps du servo, ce qui permet de visser
    # le support par-dessous (2 vis M2 autotaraudeuses) une fois le palonnier fixé sur la cannelure.
    neg = [
        lambda bm: prisme(bm, [(y, x + oy) for x, y in oblong(lg, lr)], oz + G["e"] - 0.1, oz + G["e"] + prof),
        lambda bm: cylindre(bm, 3.0, 4.6, 0, oy, oz + G["e"] + 2.0, seg=24),  # tête de la vis centrale
        lambda bm: B(bm, -(CAPTEUR["l"] / 2 + JEU), CAPTEUR["l"] / 2 + JEU, -(CAPTEUR["ep"] / 2 + JEU), CAPTEUR["ep"] / 2 + JEU, sh, haut + 1),
        lambda bm: B(bm, -9.5, 9.5, 1.0, 8.0, 7.0, haut + 1),
        lambda bm: B(bm, -5.0, 5.0, 7.9, 11.1, 7.0, 14.0),
        lambda bm: cylindre(bm, TROU_M3_TARAUDE / 2, 5, 6.0, oy - 3.5, oz + 19.0, axe="Y", seg=16),
    ]
    for s in (-1, 1):
        neg.append(lambda bm, s=s: cylindre(bm, TROU_M2_TARAUDE / 2, 5.0, 0, oy + s * SG90["palonnier_trous"], oz + G["e"] + 2.4, seg=12))
    return pos, neg


# Liste des pièces imprimées : (nom objet, fichier STL, fonction, articulation, rotation d'impression)
RX_M90 = Matrix.Rotation(math.radians(-90), 4, "X")  # face +Y du segment posée sur le plateau
PIECES = [
    ("Bras_00_Support_Servo_Base", "bras_00_support_servo_base.stl", piece_support_base, "racine", Matrix()),
    ("Bras_01_Plateau_Tournant", "bras_01_plateau_tournant.stl", piece_plateau_tournant, "Servo_1_Base", Matrix()),
    ("Bras_02_Segment_Epaule", "bras_02_segment_epaule.stl", piece_segment_epaule, "Servo_2_Epaule", RX_M90),
    ("Bras_03_Segment_Coude", "bras_03_segment_coude.stl", piece_segment_coude, "Servo_3_Coude", RX_M90),
    ("Bras_04_Poignet", "bras_04_poignet.stl", piece_poignet, "Servo_4_Poignet", RX_M90),
    ("Bras_05_Support_Sonde", "bras_05_support_sonde.stl", piece_support_sonde, "Servo_5_Sonde", Matrix()),
]


def poser_pour_impression(ob, rot, monde):
    """Met le maillage dans son orientation d'impression (posé sur z = 0, centré) et replace l'objet."""
    me = ob.data
    me.transform(rot)
    xs = [v.co.x for v in me.vertices]
    ys = [v.co.y for v in me.vertices]
    zs = [v.co.z for v in me.vertices]
    t = Matrix.Translation((-(min(xs) + max(xs)) / 2, -(min(ys) + max(ys)) / 2, -min(zs)))
    me.transform(t)
    ob.matrix_world = monde @ (t @ rot).inverted()


# ---------------------------------------------------------------------------------------------
# Construction complète du bras
# ---------------------------------------------------------------------------------------------


def construire(robot_racine, coll_bras, coll_achete):
    W = racine_monde()
    R = {}
    # Articulations
    racine = vide("Bras_Racine", coll_bras, taille=0.03, forme="PLAIN_AXES")
    racine.matrix_world = W
    parenter(racine, robot_racine)
    noms = [("Servo_1_Base", F_BASE), ("Servo_2_Epaule", F_EPAULE), ("Servo_3_Coude", F_COUDE),
            ("Servo_4_Poignet", F_POIGNET), ("Servo_5_Sonde", F_SONDE)]
    parent = racine
    vides = {"racine": racine}
    for nom, F in noms:
        e = vide(nom, coll_bras, taille=0.025, forme="ARROWS")
        e.matrix_world = W @ Matrix.Translation(F.translation)
        e.rotation_mode = "XYZ"
        parenter(e, parent)
        e["articulation"] = True
        vides[nom] = e
        parent = e
    pointe = vide("Pointe_Sonde", coll_bras, taille=0.008, forme="SPHERE")
    pointe.matrix_world = W @ F_SONDE @ M(0, 0, G["pointe"])
    parenter(pointe, vides["Servo_5_Sonde"])
    vides["Pointe_Sonde"] = pointe

    # Pièces imprimées
    pla = MAT.obtenir("pla_orange")
    imprimees = []
    for nom, stl, fn, art, rot in PIECES:
        pos, neg = fn()
        ob = solide(nom, pos, neg, coll_bras, SIM, PIECE_BRAS, pla, stl=stl, impression=True)
        poser_pour_impression(ob, rot, W)
        parenter(ob, vides[art])
        imprimees.append(ob)
    R["imprimees"] = imprimees

    # Servos, palonniers et visserie
    servos = [("MG996R_base", "MG996R", F_BASE, "racine", "Servo_1_Base"),
              ("MG996R_epaule", "MG996R", F_EPAULE, "Servo_1_Base", "Servo_2_Epaule"),
              ("MG996R_coude", "MG996R", F_COUDE, "Servo_2_Epaule", "Servo_3_Coude"),
              ("SG90_poignet", "SG90", F_POIGNET, "Servo_3_Coude", "Servo_4_Poignet"),
              ("SG90_sonde", "SG90", F_SONDE, "Servo_4_Poignet", "Servo_5_Sonde")]
    R["servos"] = []
    for nom, typ, F, porteur, sortie in servos:
        S = MG996R if typ == "MG996R" else SG90
        objs = PS.servo(nom, typ, W @ F, coll_bras)
        objs[0]["masse_g"] = S["masse"]
        for o in objs:
            parenter(o, vides[porteur])
        R["servos"].append(objs[0])
        p = PS.palonnier(nom + "_palonnier", typ, W @ F @ (M(rz=90) if nom == "SG90_sonde" else Matrix()), coll_bras)
        p["masse_g"] = MASSES_DIVERSES["palonnier_mg" if typ == "MG996R" else "palonnier_sg"]
        parenter(p, vides[sortie])
        xc = XC_MG if typ == "MG996R" else XC_SG
        zt = -S["H"] + S["pattes_z"]

        def vis_pattes(bm, S=S, xc=xc, zt=zt, typ=typ):
            for s in (-1, 1):
                if typ == "MG996R":
                    for dy in (-S["trous_y"] / 2, S["trous_y"] / 2):
                        PS.vis(bm, xc + s * S["trous_x"] / 2, dy, zt, (0, 0, 1), 3.0, 12.0)
                else:
                    PS.vis(bm, xc + s * S["trous_x"] / 2, 0, zt, (0, 0, 1), 2.0, 8.0)

        v = multi(nom + "_vis", [(MAT.obtenir("acier"), vis_pattes)], coll_bras, SIM, "Visserie et supports",
                  m=W @ F, lisse=True)
        v["masse_g"] = MASSES_DIVERSES["visserie_articulation"]
        parenter(v, vides[porteur])

    # Vis de pincement de la sonde
    v = multi("Support_sonde_vis", [(MAT.obtenir("acier"), lambda bm: PS.vis(bm, 6.0, -5.0, 19.0, (0, -1, 0), 3.0, 4.0))],
              coll_bras, SIM, "Visserie et supports", m=W @ F_SONDE, lisse=True)
    parenter(v, vides["Servo_5_Sonde"])

    # Capteur acheté, glissé dans la pince du support
    cap = PA.capteur(W @ F_SONDE @ M(0, 0, G["sonde_haut"]), coll_achete)
    cap[0]["masse_g"] = CAPTEUR["masse"]
    for o in cap:
        parenter(o, vides["Servo_5_Sonde"])
    R["capteur"] = cap
    R["vides"] = vides
    return R
