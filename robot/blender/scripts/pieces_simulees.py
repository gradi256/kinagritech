"""Pièces SIMULÉES (pas encore achetées) : cotes usuelles du commerce, notées HYPOTHESE dans parametres.py.

Le robot est construit dans son repère : X vers l'avant, Y vers la gauche, Z vers le haut, origine au sol.
"""
import math
import random

import bmesh
from mathutils import Matrix, Vector

import materiaux as MAT
from outils import (M, boite, boite_z, cercle_pts, cylindre, enveloppe, multi, oblong, prisme, rect_arrondi,
                    solide, sphere, sphere_uv, texte, tube)
from parametres import (BATTERIE, CHASSIS, DCDC, INTER, L298N, MG996R, MOTEUR_TT, RECEPTEUR_PS2, ROUE, SG90, mm)

SIM = "simule"
Z_INF = CHASSIS["z_inf"]                      # dessous du plateau inférieur
Z_INF_HAUT = Z_INF + CHASSIS["ep"]            # dessus du plateau inférieur
Z_SUP = Z_INF_HAUT + CHASSIS["entretoise"]    # dessous du plateau supérieur
Z_SUP_HAUT = Z_SUP + CHASSIS["ep"]            # dessus du plateau supérieur (pose du boîtier et du bras)
Z_AXE = ROUE["d"] / 2                         # axe des roues

# Implantation sur les plateaux (mm, repère robot) — choix de conception
POS_BATTERIE = (-55.0, 0.0)
POS_L298N = (40.0, -38.0)
POS_XL4015 = (40.0, 35.0)
POS_LM2596 = (-55.0, 52.0)
POS_FUSIBLE = (-55.0, -45.0)
POS_INTER = (-80.0, 58.0)
POS_RECEPTEUR = (-40.0, -58.0)
PASSAGE_FILS = (6.5, 0.0)       # lumière dans le plateau supérieur, sous la fente du fond du boîtier
ROUES = [(sx * ROUE["empattement"], sy * ROUE["voie"]) for sx in (1, -1) for sy in (1, -1)]


# ---------------------------------------------------------------------------------------------
# Visserie
# ---------------------------------------------------------------------------------------------


def vis(bm, x, y, z, axe=(0, 0, 1), d=3.0, longueur=8.0, tete="cylindrique"):
    """Vis : tête posée en (x, y, z) côté +axe, tige vers -axe (mm)."""
    a = Vector(axe).normalized()
    rot = a.to_track_quat("Z", "Y").to_matrix().to_4x4()
    m = Matrix.Translation((mm(x), mm(y), mm(z))) @ rot
    h = 0.6 * d
    if tete == "cylindrique":
        cylindre(bm, 0.92 * d, h, 0, 0, h / 2, seg=16, m=m)
    else:
        cylindre(bm, 1.0 * d, h * 0.7, 0, 0, h * 0.35, seg=16, r2=0.7 * d, m=m)
    cylindre(bm, d / 2, longueur, 0, 0, -longueur / 2, seg=10, m=m)
    boite(bm, 0.25 * d, 1.4 * d, 0.3, 0, 0, h + 0.05, m=m)  # fente
    boite(bm, 1.4 * d, 0.25 * d, 0.3, 0, 0, h + 0.05, m=m)


# ---------------------------------------------------------------------------------------------
# Châssis
# ---------------------------------------------------------------------------------------------


def chassis(coll):
    objs = []
    acry = MAT.obtenir("acrylique")
    ex, ey = CHASSIS["entretoise_x"], CHASSIS["entretoise_y"]
    ent = [(sx * ex, sy * ey) for sx in (1, -1) for sy in (1, -1)]

    def trous_communs(z0, z1):
        t = [lambda bm, x=x, y=y: cylindre(bm, 1.6, z1 - z0 + 2, x, y, (z0 + z1) / 2, seg=16) for x, y in ent]
        return t

    # Plateau inférieur : trous d'entretoises, vis des moteurs, passage des fils moteurs, ajours
    def inf(bm):
        prisme(bm, rect_arrondi(CHASSIS["inf_L"], CHASSIS["inf_l"], 8), Z_INF, Z_INF_HAUT)

    neg = trous_communs(Z_INF, Z_INF_HAUT)
    for (x, y) in ROUES:
        for dx in (-18.0, 18.0):
            xm = x - math.copysign(MOTEUR_TT["axe_bord"], x) * -1 - math.copysign(24.0, x)
            neg.append(lambda bm, x=xm + dx, y=y - math.copysign(30.0, y): cylindre(bm, 1.6, 8, x, y, Z_INF + 1.5, seg=16))
        neg.append(lambda bm, x=x * 0.55, y=y * 0.45: prisme(bm, oblong(14, 6, x, y), Z_INF - 1, Z_INF_HAUT + 1))
    for k in range(5):
        neg.append(lambda bm, k=k: prisme(bm, oblong(26, 5, -20 + (k - 2) * 2, 0), Z_INF - 1, Z_INF_HAUT + 1,
                                          M(0, (k - 2) * 12.0, 0)))
    objs.append(solide("Chassis_plateau_inferieur", [inf], neg, coll, SIM, "Châssis 4 roues (découpe laser)", acry))

    # Plateau supérieur : entretoises, pied du support de base du bras, boîtier, interrupteur, passage de fils
    def sup(bm):
        prisme(bm, rect_arrondi(CHASSIS["sup_L"], CHASSIS["sup_l"], 8), Z_SUP, Z_SUP_HAUT)

    neg = trous_communs(Z_SUP, Z_SUP_HAUT)
    from bras import trous_pied_base  # positions des vis du support de base (repère robot)
    from boitier import trous_fixation  # positions des vis du boîtier (repère robot)
    for (x, y) in trous_pied_base() + trous_fixation():
        neg.append(lambda bm, x=x, y=y: cylindre(bm, 1.7, 8, x, y, Z_SUP + 1.5, seg=16))
    neg.append(lambda bm: prisme(bm, rect_arrondi(8, 16, 2, *PASSAGE_FILS), Z_SUP - 1, Z_SUP_HAUT + 1))
    neg.append(lambda bm: boite(bm, INTER["L"] - 2, INTER["l"] - 2, 8, POS_INTER[0], POS_INTER[1], Z_SUP + 1.5))
    neg.append(lambda bm: prisme(bm, rect_arrondi(20, 10, 3, POS_RECEPTEUR[0] + 30, POS_RECEPTEUR[1]), Z_SUP - 1, Z_SUP_HAUT + 1))
    neg.append(lambda bm: prisme(bm, rect_arrondi(14, 10, 3, 80, -45), Z_SUP - 1, Z_SUP_HAUT + 1))  # câbles des servos
    objs.append(solide("Chassis_plateau_superieur", [sup], neg, coll, SIM, "Châssis 4 roues (découpe laser)", acry))

    # Entretoises laiton hexagonales M3 et vis
    def entretoises(bm):
        for x, y in ent:
            cylindre(bm, 2.89, CHASSIS["entretoise"], x, y, (Z_INF_HAUT + Z_SUP) / 2, seg=6)

    def visserie(bm):
        for x, y in ent:
            vis(bm, x, y, Z_SUP_HAUT, (0, 0, 1), 3.0, 6.0)
            vis(bm, x, y, Z_INF, (0, 0, -1), 3.0, 6.0)

    objs.append(multi("Chassis_entretoises", [(MAT.obtenir("laiton"), entretoises), (MAT.obtenir("acier"), visserie)],
                      coll, SIM, "Visserie et supports", lisse=True))
    return objs


# ---------------------------------------------------------------------------------------------
# Moteurs TT et roues
# ---------------------------------------------------------------------------------------------


def moteur_tt(nom, x, y, coll):
    """Moteur à réducteur « TT » : axe de sortie en (x, y, Z_AXE), corps vers le centre du robot."""
    sx, sy = math.copysign(1, x), math.copysign(1, y)
    L, l, h = MOTEUR_TT["L"], MOTEUR_TT["l"], MOTEUR_TT["h"]
    xr0 = x + sx * MOTEUR_TT["axe_bord"]          # bout extérieur du réducteur
    lr = 48.0                                     # longueur du réducteur (hypothèse)
    yi = y - sy * (ROUE["l"] / 2 + 2.0)           # face côté roue
    yc = yi - sy * l / 2

    def reducteur(bm):
        boite_z(bm, min(xr0, xr0 - sx * lr), max(xr0, xr0 - sx * lr), yc - l / 2, yc + l / 2, Z_INF - h, Z_INF)
        cylindre(bm, 5.0, 2.0, x, yi + sy * 1.0, Z_AXE, axe="Y", seg=24)

    def can(bm):
        xm = xr0 - sx * (lr + 11.0)
        cylindre(bm, MOTEUR_TT["moteur_d"] / 2, 22.0, xm, yc, Z_INF - 13.0, axe="X", seg=28)
        boite(bm, 22.0, 15.0, 20.0, xm, yc, Z_INF - 13.0)

    def bornes(bm):
        xm = xr0 - sx * (lr + 22.5)
        for dz in (-5, 5):
            boite(bm, 1.0, 2.5, 1.5, xm, yc, Z_INF - 13.0 + dz)

    def arbre(bm):
        cylindre(bm, 2.7, ROUE["l"] / 2 + 4.0, x, yi + sy * (ROUE["l"] / 2 + 4.0) / 2, Z_AXE, axe="Y", seg=12)

    def vis_(bm):
        for dx in (-18.0, 18.0):
            xx = x + sx * MOTEUR_TT["axe_bord"] - sx * 24.0 + dx
            vis(bm, xx, y - sy * 30.0, Z_INF_HAUT, (0, 0, 1), 3.0, 30.0)

    return multi(nom, [(MAT.obtenir("jaune"), reducteur), (MAT.obtenir("blindage"), can), (MAT.obtenir("cuivre"), bornes),
                       (MAT.obtenir("blanc"), arbre), (MAT.obtenir("acier"), vis_)],
                 coll, SIM, "Moteurs DC à réducteur", lisse=True)


def roue(nom, x, y, coll):
    """Roue de 66 mm : pneu caoutchouc à crampons + jante jaune à rayons (profil tourné)."""
    R, W = ROUE["d"] / 2, ROUE["l"]
    sy = math.copysign(1, y)

    def pneu(bm):
        # Profil fermé (r, y) à épaulements arrondis, tourné autour de l'axe Y
        prof = rect_arrondi(R - 24.0, W, 4.0, (R + 24.0) / 2, 0, n=6)
        verts = [bm.verts.new((mm(r), mm(yy), 0)) for r, yy in prof]
        edges = [bm.edges.new((verts[i], verts[(i + 1) % len(verts)])) for i in range(len(verts))]
        bmesh.ops.spin(bm, geom=verts + edges, cent=(0, 0, 0), axis=(0, 1, 0), angle=math.radians(360),
                       steps=72, use_duplicate=False)
        bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-7)
        # Crampons en chevrons
        for k in range(30):
            a = 2 * math.pi * k / 30
            for s in (-1, 1):
                m = Matrix.Rotation(a, 4, "Y") @ M(R - 0.2, s * 5.5, 0, rz=0, rx=s * 25)
                boite(bm, 2.2, 9.0, 4.0, 0, 0, 0, m=m)

    def jante(bm):
        cylindre(bm, 24.5, W - 3, 0, 0, 0, axe="Y", seg=48)
        cylindre(bm, 7.0, W + 1, 0, 0, 0, axe="Y", seg=24)

    def rayons(bm):
        for k in range(6):
            m = Matrix.Rotation(k * math.pi / 3, 4, "Y")
            boite(bm, 3.0, 4.0, 40.0, 0, sy * (W / 2 - 1.5), 0, m=m)

    obj = multi(nom, [(MAT.obtenir("caoutchouc"), pneu), (MAT.obtenir("jaune"), jante), (MAT.obtenir("jaune"), rayons)],
                coll, SIM, "Châssis 4 roues (découpe laser)", m=M(x, y, Z_AXE), lisse=True, angle=40)
    return obj


# ---------------------------------------------------------------------------------------------
# Électronique de puissance (plateau inférieur)
# ---------------------------------------------------------------------------------------------


def _condo(bm, x, y, z, d=8.0, h=11.0):
    cylindre(bm, d / 2, h, x, y, z + h / 2, seg=24)


def l298n(coll):
    cx, cy = POS_L298N
    z = Z_INF_HAUT + 5.0  # entretoises nylon de 5 mm
    c = L298N["c"]

    def pcb(bm):
        boite(bm, c, c, 1.6, cx, cy, z + 0.8)

    def dissip(bm):
        dl, dp, dh = L298N["dissip_l"], L298N["dissip_p"], L298N["dissip_h"]
        x0 = cx - c / 2 + dp / 2 + 3
        boite(bm, dp, dl, 3, x0, cy, z + 1.6 + 1.5)
        for k in range(7):
            boite(bm, dp, 1.2, dh, x0, cy - dl / 2 + 0.6 + k * (dl - 1.2) / 6, z + 1.6 + dh / 2)

    def puce(bm):
        boite(bm, 4.0, 20.0, 10.0, cx - c / 2 + 3 + 16 + 2, cy, z + 1.6 + 6)

    def borniers(bm):
        for s in (-1, 1):
            boite(bm, 10.0, 7.6, 10.0, cx + 2, cy + s * (c / 2 - 3.8), z + 1.6 + 5)
        boite(bm, 7.6, 15.0, 10.0, cx + c / 2 - 3.8, cy, z + 1.6 + 5)

    def vis_borniers(bm):
        for s in (-1, 1):
            for d in (-2.5, 2.5):
                cylindre(bm, 1.3, 0.6, cx + 2 + d, cy + s * (c / 2 - 3.8), z + 1.6 + 10.2, seg=12)
        for d in (-5, 0, 5):
            cylindre(bm, 1.3, 0.6, cx + c / 2 - 3.8, cy + d, z + 1.6 + 10.2, seg=12)

    def condos(bm):
        _condo(bm, cx + 12, cy - 12, z + 1.6)
        _condo(bm, cx + 12, cy + 12, z + 1.6)

    def broches(bm):
        boite(bm, 2.5, 15.2, 2.5, cx - 2, cy + 6, z + 1.6 + 1.25)
        for k in range(6):
            boite(bm, 0.64, 0.64, 8.5, cx - 2, cy + 6 - 6.35 + k * 2.54, z + 1.6 + 4.2)

    def cavaliers(bm):
        for d in (-12, 12):
            boite(bm, 5.0, 2.5, 6.0, cx + c / 2 - 12, cy + d, z + 1.6 + 3)

    def entretoises(bm):
        for sx in (-1, 1):
            for sy in (-1, 1):
                cylindre(bm, 2.5, 5.0, cx + sx * (c / 2 - 3), cy + sy * (c / 2 - 3), Z_INF_HAUT + 2.5, seg=12)

    return multi("L298N", [(MAT.obtenir("pcb_rouge"), pcb), (MAT.obtenir("alu_noir"), dissip), (MAT.obtenir("noir"), puce),
                           (MAT.obtenir("bleu_bornier"), borniers), (MAT.obtenir("acier"), vis_borniers),
                           (MAT.obtenir("condensateur"), condos), (MAT.obtenir("or"), broches),
                           (MAT.obtenir("noir"), cavaliers), (MAT.obtenir("blanc"), entretoises)],
                 coll, SIM, "Driver moteur L298N", lisse=True, angle=40)


def batterie(coll):
    cx, cy = POS_BATTERIE
    L, l, h = BATTERIE["L"], BATTERIE["l"], BATTERIE["h"]
    z0 = Z_INF_HAUT

    def support(bm):
        boite(bm, L, l, 2.0, cx, cy, z0 + 1.0)
        for s in (-1, 1):
            boite(bm, L, 1.5, h * 0.6, cx, cy + s * (l / 2 - 0.75), z0 + h * 0.3)
            boite(bm, 1.5, l, h, cx + s * (L / 2 - 0.75), cy, z0 + h / 2)
        boite(bm, L - 3, 1.2, h * 0.5, cx, cy, z0 + h * 0.25)

    def cellules(bm):
        for s in (-1, 1):
            cylindre(bm, BATTERIE["cellule_d"] / 2, BATTERIE["cellule_L"], cx, cy + s * 10.0, z0 + 2 + 9.2, axe="X", seg=32)

    def bornes(bm):
        for s in (-1, 1):
            cylindre(bm, 3.0, 1.0, cx + BATTERIE["cellule_L"] / 2 + 0.5, cy + s * 10.0, z0 + 11.2, axe="X", seg=16)
            for k in range(4):  # ressort
                cylindre(bm, 3.5 - k * 0.4, 0.6, cx - BATTERIE["cellule_L"] / 2 - 1 - k * 1.1, cy + s * 10.0, z0 + 11.2, axe="X", seg=16)

    return multi("Batterie_2S_support", [(MAT.obtenir("noir"), support), (MAT.obtenir("cellule"), cellules),
                                         (MAT.obtenir("acier"), bornes)],
                 coll, SIM, "Batterie Li-ion 2S + support", lisse=True, angle=40)


def dcdc(nom, centre, L, l, coll, grosse_bobine=True):
    cx, cy = centre
    z = Z_INF_HAUT + 4.0

    def pcb(bm):
        boite(bm, L, l, 1.6, cx, cy, z + 0.8)

    def bobine(bm):
        if grosse_bobine:
            boite(bm, 12.0, 12.0, 7.0, cx - 4, cy - 2, z + 1.6 + 3.5)
        else:
            cylindre(bm, 6.0, 6.0, cx - 4, cy, z + 1.6 + 3, seg=24)

    def condos(bm):
        _condo(bm, cx - L / 2 + 6, cy + l / 2 - 5.5, z + 1.6, 8, 11)
        _condo(bm, cx + L / 2 - 6, cy + l / 2 - 5.5, z + 1.6, 8, 11)

    def pot(bm):
        boite(bm, 9.5, 4.5, 10.0, cx + 8, cy - l / 2 + 3, z + 1.6 + 5)

    def vis_pot(bm):
        cylindre(bm, 1.2, 1.5, cx + 8 - 3, cy - l / 2 + 3, z + 1.6 + 10.5, seg=12)

    def puce(bm):
        boite(bm, 10.0, 9.0, 4.5, cx + 6, cy + 3, z + 1.6 + 2.25)

    def entretoises(bm):
        for sx in (-1, 1):
            for sy in (-1, 1):
                cylindre(bm, 2.0, 4.0, cx + sx * (L / 2 - 3), cy + sy * (l / 2 - 3), Z_INF_HAUT + 2.0, seg=12)

    return multi(nom, [(MAT.obtenir("pcb_bleu"), pcb), (MAT.obtenir("ferrite"), bobine), (MAT.obtenir("condensateur"), condos),
                       (MAT.obtenir("bleu_bornier"), pot), (MAT.obtenir("laiton"), vis_pot), (MAT.obtenir("noir"), puce),
                       (MAT.obtenir("blanc"), entretoises)],
                 coll, SIM, "Convertisseur DC-DC + protections", lisse=True, angle=40)


def fusible(coll):
    cx, cy = POS_FUSIBLE

    def corps(bm):
        boite(bm, 30.0, 11.0, 9.0, cx, cy, Z_INF_HAUT + 4.5)

    def capot(bm):
        boite(bm, 10.0, 9.0, 1.5, cx, cy, Z_INF_HAUT + 9.5)

    return multi("Porte_fusible", [(MAT.obtenir("noir"), corps), (MAT.obtenir("rouge"), capot)],
                 coll, SIM, "Convertisseur DC-DC + protections")


def interrupteur(coll):
    cx, cy = POS_INTER
    L, l = INTER["L"], INTER["l"]

    def corps(bm):
        boite(bm, L, l, 2.0, cx, cy, Z_SUP_HAUT + 1.0)
        boite(bm, L - 2.4, l - 2.4, 14.0, cx, cy, Z_SUP_HAUT - 7.0)
        for d in (-4, 4):
            boite(bm, 0.8, 4.8, 6.0, cx + d, cy, Z_SUP_HAUT - 17.0)

    def bascule(bm):
        boite(bm, L - 5, l - 4.5, 4.0, cx, cy, Z_SUP_HAUT + 2.6, m=None)

    o = multi("Interrupteur_general", [(MAT.obtenir("noir"), corps), (MAT.obtenir("rouge"), bascule)],
              coll, SIM, "Interrupteur général")
    return o


def recepteur_ps2(coll):
    cx, cy = POS_RECEPTEUR
    L, l, h = RECEPTEUR_PS2["L"], RECEPTEUR_PS2["l"], RECEPTEUR_PS2["h"]

    def corps(bm):
        prisme(bm, rect_arrondi(L, l, 4, cx, cy), Z_SUP_HAUT, Z_SUP_HAUT + h)

    def leds(bm):
        cylindre(bm, 1.0, 0.6, cx - 12, cy + 6, Z_SUP_HAUT + h + 0.2, seg=12)

    def leds2(bm):
        cylindre(bm, 1.0, 0.6, cx - 8, cy + 6, Z_SUP_HAUT + h + 0.2, seg=12)

    def prise(bm):
        boite(bm, 8.0, 18.0, 7.0, cx + L / 2 + 3, cy, Z_SUP_HAUT + 4)

    objs = [multi("Recepteur_PS2", [(MAT.obtenir("gris"), corps), (MAT.obtenir("rouge"), leds), (MAT.obtenir("led_on"), leds2),
                                    (MAT.obtenir("noir"), prise)], coll, SIM, "Manette PS2 + récepteur", lisse=True)]
    objs.append(texte("Recepteur_PS2_marquage", "2.4G", 4.0, M(cx + 4, cy - 2, Z_SUP_HAUT + h + 0.05), coll, SIM,
                      "Manette PS2 + récepteur", MAT.obtenir("silk")))
    return objs


# ---------------------------------------------------------------------------------------------
# Manette PS2 (posée au sol près de l'opérateur)
# ---------------------------------------------------------------------------------------------


def manette(m, coll):
    def corps(bm):
        prisme(bm, enveloppe([(-38, 8, 18), (38, 8, 18), (0, 12, 14)], 32), -9, 9)
        for s in (-1, 1):
            cylindre(bm, 15.0, 52.0, 0, 0, 0, axe="Y", seg=28, r2=11.0,
                     m=Matrix.Translation((mm(s * 44), mm(-20), 0)) @ Matrix.Rotation(math.radians(-s * 18), 4, "Z"))

    def details(bm):
        # Croix directionnelle
        boite(bm, 18.0, 6.0, 2.5, -38, 10, 10)
        boite(bm, 6.0, 18.0, 2.5, -38, 10, 10)
        # Gâchettes
        for s in (-1, 1):
            boite(bm, 20.0, 8.0, 7.0, s * 38, 27, 3)
            boite(bm, 20.0, 8.0, 5.0, s * 38, 27, -5)
        # Start / select
        for s in (-1, 1):
            boite(bm, 6.0, 3.0, 1.5, s * 8, 14, 9.5)

    def boutons(bm):
        for (dx, dy) in ((0, 8), (0, -8), (8, 0), (-8, 0)):
            cylindre(bm, 3.2, 3.0, 38 + dx, 10 + dy, 10, seg=20)

    def manches(bm):
        for s in (-1, 1):
            cylindre(bm, 7.0, 4.0, s * 18, -8, 10, seg=24)
            cylindre(bm, 1.8, 6.0, s * 18, -8, 14, seg=12)
            cylindre(bm, 6.5, 3.0, s * 18, -8, 18, seg=24)

    def led(bm):
        cylindre(bm, 1.2, 1.0, 0, -2, 9.3, seg=12)

    return multi("Manette_PS2", [(MAT.obtenir("gris"), corps), (MAT.obtenir("noir"), details), (MAT.obtenir("creme"), boutons),
                                 (MAT.obtenir("noir_mat"), manches), (MAT.obtenir("rouge"), led)],
                 coll, SIM, "Manette PS2 + récepteur", m=m, lisse=True, angle=35)


# ---------------------------------------------------------------------------------------------
# Servomoteurs et palonniers
# Repère servo : origine au sommet de la cannelure, Z = axe de sortie, corps vers -X depuis l'axe.
# ---------------------------------------------------------------------------------------------


def servo(nom, typ, m, coll, piece="Servomoteurs"):
    S = MG996R if typ == "MG996R" else SG90
    L, l, H, hc, e = S["L"], S["l"], S["H"], S["h_corps"], S["axe_bord"]
    xc = (e - (L - e)) / 2  # centre du corps le long de X
    zt = -H + S["pattes_z"]

    def corps(bm):
        boite_z(bm, -(L - e), e, -l / 2, l / 2, -H, -H + hc)
        boite_z(bm, xc - S["pattes_L"] / 2, xc + S["pattes_L"] / 2, -l / 2, l / 2, zt - S["pattes_ep"], zt)
        if typ == "MG996R":
            cylindre(bm, 6.0, 1.8, 0, 0, -H + hc + 0.9, seg=32)
        else:
            cylindre(bm, l / 2, 4.3, 0, 0, -H + hc + 2.15, seg=32)
            cylindre(bm, 3.0, 4.3, -7.0, 0, -H + hc + 2.15, seg=24)

    def trous(bm):
        for sx in (-1, 1):
            if typ == "MG996R":
                for sy in (-1, 1):
                    cylindre(bm, 2.1, S["pattes_ep"] + 0.1, xc + sx * S["trous_x"] / 2, sy * S["trous_y"] / 2,
                             zt - S["pattes_ep"] / 2, seg=12)
            else:
                cylindre(bm, 1.0, S["pattes_ep"] + 0.1, xc + sx * S["trous_x"] / 2, 0, zt - S["pattes_ep"] / 2, seg=12)

    def etiquette(bm):
        boite_z(bm, -(L - e) + 3, e - 3, -l / 2 - 0.1, l / 2 + 0.1, -H + 6, zt - S["pattes_ep"] - 2)

    def cannelure(bm):
        r = 2.9 if typ == "MG996R" else 2.4
        cylindre(bm, r, -(-H + hc + (1.8 if typ == "MG996R" else 4.3)), 0, 0, (-H + hc + (1.8 if typ == "MG996R" else 4.3)) / 2, seg=20)

    def cable(bm):
        for k, dy in enumerate((-1.3, 0, 1.3)):
            cylindre(bm, 0.6, 18.0, -(L - e) - 9.0, dy, -H + 4.0, axe="X", seg=8)

    mat_corps = MAT.obtenir("servo_noir" if typ == "MG996R" else "servo_bleu")
    parties = [(mat_corps, corps), (MAT.obtenir("noir_mat"), trous),
               (MAT.obtenir("gris" if typ == "MG996R" else "blanc"), etiquette),
               (MAT.obtenir("laiton" if typ == "MG996R" else "blanc"), cannelure),
               (MAT.obtenir("fil_marron"), cable)]
    obj = multi(nom, parties, coll, SIM, piece, m=m, lisse=True, angle=40, modele=typ)
    t = texte(nom + "_marquage", typ if typ == "MG996R" else "SG90 9g", 4.0 if typ == "MG996R" else 2.6,
              m @ M(xc, l / 2 + 0.12, (-H + 6 + zt - S["pattes_ep"] - 2) / 2) @ M(rx=90), coll, SIM, piece,
              MAT.obtenir("silk" if typ == "MG996R" else "noir"))
    return [obj, t]


def palonnier(nom, typ, m, coll):
    """Palonnier monté sur la cannelure (repère servo)."""
    S = MG996R if typ == "MG996R" else SG90
    if typ == "MG996R":
        def disque(bm):
            cylindre(bm, S["palonnier_d"] / 2, S["palonnier_ep"], 0, 0, S["palonnier_ep"] / 2, seg=48)
            cylindre(bm, 4.5, 3.5, 0, 0, -1.75, seg=24)

        def trous(bm):
            for k in range(8):
                a = math.radians(22.5 + 45 * k)
                cylindre(bm, 0.8, 0.1, S["palonnier_r_trous"] * math.cos(a), S["palonnier_r_trous"] * math.sin(a),
                         S["palonnier_ep"] + 0.03, seg=10)
            cylindre(bm, 2.6, 0.1, 0, 0, S["palonnier_ep"] + 0.03, seg=16)
    else:
        def disque(bm):
            ep = S["palonnier_ep"]
            prisme(bm, enveloppe([(-S["palonnier_L"] / 2 + 2, 0, 2.0), (S["palonnier_L"] / 2 - 2, 0, 2.0), (0, 0, 3.5)], 24), 0, ep)
            cylindre(bm, 3.5, 3.0, 0, 0, -1.5, seg=20)

        def trous(bm):
            for x in (-S["palonnier_trous"], S["palonnier_trous"]):
                cylindre(bm, 0.7, 0.1, x, 0, S["palonnier_ep"] + 0.03, seg=10)
            cylindre(bm, 1.6, 0.1, 0, 0, S["palonnier_ep"] + 0.03, seg=12)
    return multi(nom, [(MAT.obtenir("blanc"), disque), (MAT.obtenir("noir_mat"), trous)], coll, SIM, "Servomoteurs",
                 m=m, lisse=True, angle=40)


# ---------------------------------------------------------------------------------------------
# Câblage de puissance (fils simulés : moteurs, batterie)
# ---------------------------------------------------------------------------------------------


def cablage_puissance(coll):
    objs = []
    lx, ly = POS_L298N
    for i, (x, y) in enumerate(ROUES):
        sx, sy = math.copysign(1, x), math.copysign(1, y)
        xm = x + sx * MOTEUR_TT["axe_bord"] - sx * (48.0 + 22.5)
        ym = y - sy * (ROUE["l"] / 2 + 2.0) - sy * MOTEUR_TT["l"] / 2
        for k, c in enumerate(("rouge", "noir")):
            dz = 5 if k == 0 else -5
            yt = ly + (17.7 if y > 0 else -17.7)
            xt = lx + 2 + (2.5 if x > 0 else -2.5)
            pts = [(xm - sx * 1, ym, Z_INF - 13 + dz), (xm - sx * 6, ym - sy * 4, Z_INF - 6),
                   (x * 0.55 - sx * 2 + k * 2, y * 0.45, Z_INF - 2), (x * 0.55 + k * 2, y * 0.45, Z_INF_HAUT + 4),
                   ((x * 0.55 + xt) / 2, (y * 0.45 + yt) / 2, Z_INF_HAUT + 18), (xt, yt + k * 0.8, Z_INF_HAUT + 17.5)]
            objs.append(tube(f"Fil_moteur_{i}_{c}", pts, 0.7, coll, SIM, "Moteurs DC à réducteur", MAT.obtenir("fil_" + c)))
    bx, by = POS_BATTERIE
    for k, c in enumerate(("rouge", "noir")):
        pts = [(bx + 40, by + (k - 0.5) * 20, Z_INF_HAUT + 11), (bx + 48, by + (k - 0.5) * 14, Z_INF_HAUT + 16),
               (POS_XL4015[0] - 30, POS_XL4015[1] - 6 + k * 3, Z_INF_HAUT + 12), (POS_XL4015[0] - 26, POS_XL4015[1] - 4 + k * 3, Z_INF_HAUT + 7)]
        objs.append(tube(f"Fil_batterie_{c}", pts, 0.9, coll, SIM, "Batterie Li-ion 2S + support", MAT.obtenir("fil_" + c)))
    return objs
