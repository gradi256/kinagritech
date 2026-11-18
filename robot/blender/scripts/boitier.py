"""Boîtier électronique imprimable + couvercle vissé + poussoirs de boutons, et son contenu acheté.

Repère « B » du boîtier : origine au centre du dessous du fond ; X vers l'avant du robot (côté bras).
Le boîtier est posé sur le plateau supérieur en (BOITIER["x_centre"], 0).

Contenu (pièces achetées) : plaque d'essai 400 points collée au fond, ESP32 enfiché à cheval sur la
plaque (rangées b et j), 4 LEDs vertes qui affleurent le couvercle, 3 boutons-poussoirs actionnés par
des poussoirs imprimés, fils de connexion vers le driver (fente du fond) et vers le bras (fente avant).
"""
import math

from mathutils import Matrix

import materiaux as MAT
import pieces_achetees as PA
import pieces_simulees as PS
from bras import _yz_vers_xyz
from outils import M, boite_z, cylindre, multi, oblong, parenter, prisme, rect_arrondi, revolution, solide
from parametres import BOITIER, ESP32, JEU, LED, PLAQUE, TROU_M3, TROU_M3_TARAUDE, mm

SIM = "simule"
P = BOITIER
IL, IW, IH = P["int_L"], P["int_l"], P["int_h"]
EP, FD, CV = P["paroi"], P["fond"], P["couvercle"]
OL, OW = IL + 2 * EP, IW + 2 * EP
Z_HAUT = FD + IH                      # dessus des parois = dessous du couvercle
BOSSAGES = [(sx * (IL / 2 - 3.5), sy * (IW / 2 - 3.5)) for sx in (-1, 1) for sy in (-1, 1)]
FIXATIONS = [(sx * (IL / 2 - 3.5), sy * 18.0) for sx in (-1, 1) for sy in (-1, 1)]
Z_PLAQUE = FD                         # dessous de la plaque d'essai
Z_PLAQUE_HAUT = FD + PLAQUE["h"]
ESP_POS = (-19.05, 1.27)              # broches en colonnes 1–15, rangées b et j
Z_ESP = Z_PLAQUE_HAUT + ESP32["entretoise"]
LEDS_X = [12.7, 20.32, 27.94, 35.56]  # pattes en colonnes 20-21, 23-24, 26-27, 29-30, rangée h
LEDS_Y = 8.89
BOUTONS_X = [13.97, 24.13, 34.29]     # à cheval sur le canal central (pattes colonnes 19/21, 23/25, 27/29)
USB_Y, USB_Z = ESP_POS[1], Z_ESP + ESP32["ep"] + ESP32["usbc_h"] / 2


def origine_robot():
    import pieces_simulees as PS_
    return (P["x_centre"], 0.0, PS_.Z_SUP_HAUT)


def B(x=0.0, y=0.0, z=0.0, **r):
    ox, oy, oz = origine_robot()
    return M(ox + x, oy + y, oz + z, **r)


def trous_fixation():
    ox, oy, _ = origine_robot()
    return [(ox + x, oy + y) for x, y in FIXATIONS]


def hauteur_pattes_led():
    """Hauteur des pattes visibles pour que le dôme dépasse de 1 mm du couvercle."""
    return Z_HAUT + CV + 1.0 - LED["h"] - Z_PLAQUE_HAUT


# ---------------------------------------------------------------------------------------------
# Pièces imprimées
# ---------------------------------------------------------------------------------------------


def piece_boitier():
    pos = [lambda bm: prisme(bm, rect_arrondi(OL, OW, 4.0), 0, Z_HAUT)]
    creux = [lambda bm: prisme(bm, rect_arrondi(IL, IW, 1.6), FD, Z_HAUT + 1)]
    # Ajoutés après l'évidement : bossages de vis et guides de la plaque d'essai
    ajouts = []
    for x, y in BOSSAGES:
        ajouts.append(lambda bm, x=x, y=y: cylindre(bm, 4.0, IH + 0.02, x, y, FD + IH / 2 - 0.01, seg=32))
    for s in (-1, 1):
        ajouts.append(lambda bm, s=s: boite_z(bm, -30, 30, s * (PLAQUE["l"] / 2 + JEU), s * (PLAQUE["l"] / 2 + JEU + 2.0), FD - 0.01, FD + 3.0))
        ajouts.append(lambda bm, s=s: boite_z(bm, s * (PLAQUE["L"] / 2 + JEU), s * (PLAQUE["L"] / 2 + JEU + 2.0), -12, 12, FD - 0.01, FD + 3.0))
    neg = []
    for x, y in BOSSAGES:
        neg.append(lambda bm, x=x, y=y: cylindre(bm, TROU_M3_TARAUDE / 2, 10.0, x, y, Z_HAUT - 4.99, seg=16))
    for x, y in FIXATIONS:
        neg.append(lambda bm, x=x, y=y: cylindre(bm, TROU_M3 / 2, FD + 2, x, y, FD / 2, seg=16))
    # Accès USB-C (côté -X, vers l'arrière du robot)
    neg.append(lambda bm: prisme(bm, [(USB_Y + a, USB_Z + b) for a, b in oblong(13.0, 8.0)], -OL / 2 - 1, -IL / 2 + 1, _yz_vers_xyz()))
    # Passage des fils vers le bras (face avant) et vers le driver (fond)
    neg.append(lambda bm: boite_z(bm, IL / 2 - 1, OL / 2 + 1, -10, 10, FD + 3.0, FD + 11.0))
    neg.append(lambda bm: boite_z(bm, IL / 2 - 6.0, IL / 2 - 1.0, -8, 8, -1, FD + 1))
    # Aération des flancs
    for k in range(11):
        x = -30 + 6 * k
        for s in (-1, 1):
            neg.append(lambda bm, x=x, s=s: boite_z(bm, x - 1, x + 1, s * (IW / 2 - 1), s * (OW / 2 + 1), FD + 6, FD + 18))
    return pos, creux, ajouts, neg


def piece_couvercle():
    z0, z1 = Z_HAUT, Z_HAUT + CV
    lv = P["levre"]
    pos = [lambda bm: prisme(bm, rect_arrondi(OL, OW, 4.0), z0, z1)]
    a = IL / 2 - JEU
    b = IW / 2 - JEU
    for s in (-1, 1):
        pos.append(lambda bm, s=s: boite_z(bm, -38, 38, s * (b - 2.0), s * b, z0 - lv, z0 + 0.01))
        pos.append(lambda bm, s=s: boite_z(bm, s * (a - 2.0), s * a, -24, 24, z0 - lv, z0 + 0.01))
    neg = []
    for x, y in BOSSAGES:
        neg.append(lambda bm, x=x, y=y: cylindre(bm, TROU_M3 / 2, CV + 2, x, y, (z0 + z1) / 2, seg=16))
    for x in LEDS_X:
        neg.append(lambda bm, x=x: cylindre(bm, LED["d"] / 2 + JEU, CV + 2, x, LEDS_Y, (z0 + z1) / 2, seg=32))
    for x in BOUTONS_X:
        neg.append(lambda bm, x=x: cylindre(bm, 3.0 + JEU, CV + 2, x, 0, (z0 + z1) / 2, seg=32))
    for k in range(6):
        x = -40 + 6 * k
        neg.append(lambda bm, x=x: prisme(bm, [(p[1] + x, p[0]) for p in oblong(22.0, 2.0, 1.0, 0)], z0 - 1, z1 + 1))
    return pos, neg, [], []


def z_poussoir():
    """Bas et haut du poussoir de bouton (repère B)."""
    from parametres import BOUTON
    bas = Z_PLAQUE_HAUT + BOUTON["h"] + 0.9 + BOUTON["cap_h"] + 0.2
    return bas, Z_HAUT + CV + 1.5


def piece_poussoir(x=0.0, y=0.0):
    bas, haut = z_poussoir()
    zc = Z_HAUT - 0.5  # dessus de la collerette, 0,5 mm sous le couvercle
    # Profil tourné : tige Ø6, cône à 45° (imprimable sans support), collerette Ø9 de 2 mm
    profil = [(0, bas), (3.0, bas), (3.0, zc - 3.7), (4.5, zc - 2.0), (4.5, zc), (3.0, zc), (3.0, haut), (0, haut)]
    pos = [lambda bm: revolution(bm, profil, x, y, 48)]
    return pos, [], [], []


PIECES = [
    ("Boitier_01_Fond", "boitier_01_fond.stl", piece_boitier, Matrix()),
    ("Boitier_02_Couvercle", "boitier_02_couvercle.stl", piece_couvercle, Matrix.Rotation(math.pi, 4, "X")),
]


def construire(robot_racine, coll_boitier, coll_achete):
    from bras import poser_pour_impression
    W = B()
    R = {"imprimees": []}
    pla = MAT.obtenir("pla_orange")
    for nom, stl, fn, rot in PIECES:
        pos, neg, aj, neg2 = fn()
        ob = solide(nom, pos, neg, coll_boitier, SIM, "Boîtier électronique (impression 3D)",
                    MAT.obtenir("pla_orange_fonce") if "Couvercle" in nom else pla, ajouts=aj, trous2=neg2,
                    stl=stl, impression=True)
        poser_pour_impression(ob, rot, W)
        parenter(ob, robot_racine)
        R["imprimees"].append(ob)
    for i, x in enumerate(BOUTONS_X):
        pos, neg, _, _ = piece_poussoir(x, 0)
        ob = solide(f"Boitier_03_Poussoir_{i + 1}", pos, neg, coll_boitier, SIM, "Boîtier électronique (impression 3D)",
                    MAT.obtenir("pla_orange_fonce"), stl="boitier_03_poussoir.stl" if i == 0 else "", impression=(i == 0),
                    quantite=3)
        poser_pour_impression(ob, Matrix(), W)
        parenter(ob, robot_racine)
        if i == 0:
            R["imprimees"].append(ob)
        R.setdefault("poussoirs", []).append(ob)

    # Visserie : 4 vis du couvercle, 4 vis de fixation au châssis
    def vis_couv(bm):
        for x, y in BOSSAGES:
            PS.vis(bm, x, y, Z_HAUT + CV, (0, 0, 1), 3.0, 12.0)
        for x, y in FIXATIONS:
            PS.vis(bm, x, y, FD, (0, 0, 1), 3.0, 8.0)

    v = multi("Boitier_vis", [(MAT.obtenir("acier"), vis_couv)], coll_boitier, SIM, "Visserie et supports", m=W, lisse=True)
    parenter(v, robot_racine)

    # Contenu acheté
    contenu = []
    contenu += PA.plaque_essai(W @ M(0, 0, Z_PLAQUE), coll_achete)
    contenu += PA.esp32(W @ M(ESP_POS[0], ESP_POS[1], Z_ESP), coll_achete)
    hp = hauteur_pattes_led()
    for i, x in enumerate(LEDS_X):
        contenu.append(PA.led(f"LED_{['alimentation', 'wifi', 'mesure', 'erreur'][i]}", W @ M(x, LEDS_Y, Z_PLAQUE_HAUT),
                              coll_achete, hp, allumee=(i < 2)))
    for i, x in enumerate(BOUTONS_X):
        contenu.append(PA.bouton(f"Bouton_{['mesure', 'mission', 'reinit'][i]}", W @ M(x, 0, Z_PLAQUE_HAUT), coll_achete))
    contenu += fils(coll_achete)
    for o in contenu:
        parenter(o, robot_racine)
    R["contenu"] = contenu
    return R


def fils(coll):
    """Fils Dupont : ESP32 (rangée a) → driver L298N par la fente du fond ; → bras par la fente avant."""
    ox, oy, oz = origine_robot()

    def w(x, y, z):
        return (ox + x, oy + y, oz + z)

    objs = []
    za = Z_PLAQUE_HAUT
    ya = PA.trou(1, "a")[1]
    # IN1–IN4 du L298N (broches mâles) : couleurs orange, jaune, vert, bleu
    lx, ly = PS.POS_L298N
    zb = PS.Z_INF_HAUT + 5.0 + 1.6
    for k, (col, c) in enumerate(((3, "orange"), (5, "jaune"), (7, "vert"), (9, "bleu"))):
        x = PA.trou(col, "a")[0]
        xb, yb = IL / 2 - 3.5, -6 + k * 3.0
        pin_y = ly + 6 - 6.35 + (k + 1) * 2.54
        pts = [w(x, ya, za), w(x, ya, za + 15.0), w(x + 6, ya - 2, Z_HAUT - 2.5), w(xb - 8, yb, Z_HAUT - 4), w(xb, yb, FD + 6),
               w(xb, yb, -6), (ox + xb + 4, oy + yb - 6, PS.Z_INF_HAUT + 30), (lx - 2, pin_y, zb + 26), (lx - 2, pin_y, zb + 1.5)]
        objs += PA.fil_dupont(f"Fil_IN{k + 1}", pts, c, coll)
    # Alimentation logique : 5 V et masse depuis le LM2596 vers les rails de la plaque
    for k, (yr, c) in enumerate(((-22.86, "rouge"), (-20.32, "noir"))):
        x = -36.0 + k * 2.54 * 6
        pts = [w(x + 20, yr, za), w(x + 20, yr, za + 15), w(IL / 2 - 10, -14, Z_HAUT - 3), w(IL / 2 - 3.5, 4 + k * 3, FD + 6),
               w(IL / 2 - 3.5, 4 + k * 3, -6), (PS.POS_LM2596[0] + 30, PS.POS_LM2596[1] - 8, PS.Z_INF_HAUT + 25),
               (PS.POS_LM2596[0] + 18, PS.POS_LM2596[1] - 6 + k * 3, PS.Z_INF_HAUT + 18),
               (PS.POS_LM2596[0] + 18, PS.POS_LM2596[1] - 6 + k * 3, PS.Z_INF_HAUT + 9)]
        objs += PA.fil_dupont(f"Fil_alim_{c}", pts, c, coll)
    # Signaux des servos et du capteur : vers la fente avant puis le pied du bras
    from bras import XC_MG, trous_pied_base
    from parametres import BRAS
    xs = BRAS["x_base"] + XC_MG - 23.05
    for k, (col, c) in enumerate(((11, "violet"), (13, "blanc"), (15, "gris"))):
        x = PA.trou(col, "a")[0]
        pts = [w(x, ya, za), w(x, ya, za + 15), w(x + 12, -6 + k * 3, Z_HAUT - 3), w(IL / 2 - 4, -4 + k * 4, FD + 7),
               w(OL / 2 + 6, -4 + k * 4, FD + 7), (xs - 6, -3 + k * 3, PS.Z_SUP_HAUT + 4), (xs - 1, -3 + k * 3, PS.Z_SUP_HAUT + 3)]
        objs += PA.fil_dupont(f"Fil_signal_{k + 1}", pts, c, coll, bouts=(True, False))
    return objs
