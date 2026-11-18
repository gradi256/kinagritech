"""Poses « transport » et « mesure », animation de la prise de mesure (images 0 à 120) et mesures.

Conventions d'angle (degrés, pose zéro = segments verticaux) :
  base     lacet autour de Z (> 0 : vers la gauche, +Y)
  epaule   inclinaison du segment d'épaule depuis la verticale (> 0 : vers l'avant)
  coude    pliage du coude (> 0 : l'avant-bras bascule vers l'avant / le bas)
  poignet  pliage du poignet (même sens)
  sonde    rotation de la sonde autour de son axe
La consigne du servo vaut 90° + angle pour la base, l'épaule, le poignet et la sonde, et l'angle lui-même
pour le coude (plage 0–180°) ; voir PLAGES dans parametres.py.
"""
import math
import random

from mathutils import Vector
from mathutils.bvhtree import BVHTree

from bras import G
from outils import bm_monde, centre_volume
from parametres import BRAS, CAPTEUR, MG996R, PLAGES, POSES, SG90
import pieces_simulees as PS
import terrain as T

ORDRE = ["base", "epaule", "coude", "poignet", "sonde"]
VIDES = ["Servo_1_Base", "Servo_2_Epaule", "Servo_3_Coude", "Servo_4_Poignet", "Servo_5_Sonde"]


def appliquer(vides, a):
    r = {k: math.radians(v) for k, v in a.items()}
    vides["Servo_1_Base"].rotation_euler = (0, 0, r["base"])
    vides["Servo_2_Epaule"].rotation_euler = (0, r["epaule"], 0)
    vides["Servo_3_Coude"].rotation_euler = (0, r["coude"], 0)
    vides["Servo_4_Poignet"].rotation_euler = (0, r["poignet"], 0)
    vides["Servo_5_Sonde"].rotation_euler = (0, 0, r["sonde"])


def ik_pointe_verticale(x, y, z, sonde=0.0):
    """Angles pour placer la pointe en (x, y, z) mm (repère robot), sonde verticale pointe en bas."""
    dx, dy = x - BRAS["x_base"], y
    yo = G["y5"]
    r = math.sqrt(max(dx * dx + dy * dy - yo * yo, 0.0))
    base = math.degrees(math.atan2(dy, dx) - math.atan2(yo, r))
    d_pointe = (G["z5"] - G["z4"]) + G["pointe"]
    h = (z + d_pointe) - (PS.Z_SUP_HAUT + G["z2"])
    L1, L2 = BRAS["L1"], BRAS["L2"]
    D = math.hypot(r, h)
    c = (D * D - L1 * L1 - L2 * L2) / (2 * L1 * L2)
    if abs(c) > 1:
        raise ValueError(f"cible hors d'atteinte ({x:.0f}, {y:.0f}, {z:.0f})")
    coude = math.degrees(math.acos(c))
    epaule = math.degrees(math.atan2(r, h) - math.atan2(L2 * math.sin(math.radians(coude)), L1 + L2 * math.cos(math.radians(coude))))
    poignet = 180.0 - epaule - coude
    return {"base": base, "epaule": epaule, "coude": coude, "poignet": poignet, "sonde": sonde}


def consignes(a):
    """Consignes servo (degrés 0–180) et contrôle des plages."""
    out = {}
    for k in ORDRE:
        lo, hi = PLAGES[k]
        out[k] = {"angle": round(a[k], 1), "consigne": round(a[k] - lo, 1), "dans_plage": lo - 1e-6 <= a[k] <= hi + 1e-6}
    return out


def _lisse(t):
    return t * t * (3 - 2 * t)


def _mel(a, b, t):
    return {k: a[k] + (b[k] - a[k]) * t for k in ORDRE}


def cibles():
    xt = POSES["cible_x"]
    zs = T.sol_z(xt, 0.0)
    return xt, zs


def poses_cles():
    xt, zs = cibles()
    transport = dict(POSES["transport"])
    approche = ik_pointe_verticale(xt, 0.0, zs + POSES["approche"])
    mesure = ik_pointe_verticale(xt, 0.0, zs - POSES["profondeur"])
    return transport, approche, mesure


def angles_image(f):
    """Angles à l'image f (0–120) : transport → approche → descente verticale → mesure → remontée → transport."""
    xt, zs = cibles()
    transport, approche, mesure = poses_cles()
    if f <= 10:
        return transport
    if f <= 40:
        return _mel(transport, approche, _lisse((f - 10) / 30))
    if f <= 58:  # descente verticale : cinématique inverse à chaque image
        t = _lisse((f - 40) / 18)
        return ik_pointe_verticale(xt, 0.0, zs + POSES["approche"] - t * (POSES["approche"] + POSES["profondeur"]))
    if f <= 72:
        return mesure
    if f <= 88:
        t = _lisse((f - 72) / 16)
        return ik_pointe_verticale(xt, 0.0, zs - POSES["profondeur"] + t * (POSES["approche"] + POSES["profondeur"]))
    if f <= 112:
        return _mel(approche, transport, _lisse((f - 88) / 24))
    return transport


def animer(scene, vides):
    scene.frame_start, scene.frame_end = 0, 120
    scene.render.fps = 24
    for f in range(0, 121):
        appliquer(vides, angles_image(f))
        for n in VIDES:
            vides[n].keyframe_insert("rotation_euler", frame=f)
    for n in VIDES:
        ad = vides[n].animation_data
        if ad and ad.action:
            try:
                for fc in ad.action.fcurves:
                    for kp in fc.keyframe_points:
                        kp.interpolation = "LINEAR"
            except AttributeError:  # actions « en couches » (Blender ≥ 4.4)
                for layer in ad.action.layers:
                    for strip in layer.strips:
                        for cb in strip.channelbags:
                            for fc in cb.fcurves:
                                for kp in fc.keyframe_points:
                                    kp.interpolation = "LINEAR"


# ---------------------------------------------------------------------------------------------
# Mesures
# ---------------------------------------------------------------------------------------------


def _bvh(objs, dg):
    verts, polys = [], []
    for o in objs:
        bm = bm_monde(o, dg)
        off = len(verts)
        verts += [v.co.copy() for v in bm.verts]
        polys += [[v.index + off for v in f.verts] for f in bm.faces]
        bm.free()
    return BVHTree.FromPolygons(verts, polys), verts, polys


def _echantillons(verts, polys, n_par_face=6, rng=None):
    rng = rng or random.Random(1)
    pts = list(verts)
    for p in polys:
        a, b, c = (verts[i] for i in p[:3])
        for _ in range(n_par_face):
            u, v = rng.random(), rng.random()
            if u + v > 1:
                u, v = 1 - u, 1 - v
            pts.append(a + (b - a) * u + (c - a) * v)
    return pts


def distance_min(objs_a, objs_b, dg):
    """Distance minimale (mm) entre deux groupes d'objets ; 0 si les maillages se coupent."""
    ta, va, pa = _bvh(objs_a, dg)
    tb, vb, pb = _bvh(objs_b, dg)
    if ta.overlap(tb):
        return 0.0
    d = float("inf")
    for p in _echantillons(va, pa):
        r = tb.find_nearest(p)
        if r[0] is not None:
            d = min(d, r[3])
    for p in _echantillons(vb, pb, 2):
        r = ta.find_nearest(p)
        if r[0] is not None:
            d = min(d, r[3])
    return d * 1000.0


def profondeur_pointe(scene, vides, sol_objs):
    """Profondeur (mm) de la pointe sous la surface du sol, mesurée par lancer de rayon vertical."""
    import bpy
    dg = bpy.context.evaluated_depsgraph_get()
    p = vides["Pointe_Sonde"].matrix_world.translation.copy()
    tree, _, _ = _bvh(sol_objs, dg)
    hit = tree.ray_cast(Vector((p.x, p.y, p.z + 1.0)), Vector((0, 0, -1)))
    if hit[0] is None:
        return None, p
    return (hit[0].z - p.z) * 1000.0, p


def angle_sonde_verticale(vides):
    """Écart (degrés) entre l'axe de la sonde et la verticale descendante."""
    m = vides["Servo_5_Sonde"].matrix_world
    axe = (m.to_3x3() @ Vector((0, 0, 1))).normalized()
    return math.degrees(axe.angle(Vector((0, 0, -1))))


HORIZONTAL = {"base": 0, "epaule": 90, "coude": 0, "poignet": 0, "sonde": 0}


def couples(scene, vides, masse_piece, angles=None):
    """Couples statiques de pesanteur (kg·cm) autour de l'axe de chaque articulation.

    Par défaut bras tendu à l'horizontale vers l'avant, sonde comprise (cas le plus défavorable).
    masse_piece(obj) -> grammes pour les pièces imprimées ; les autres objets portent « masse_g ».
    Renvoie aussi « levier_pointe_cm » : couple (kg·cm) créé par 1 kgf vertical appliqué à la pointe
    (effort d'enfoncement de la sonde).
    """
    import bpy
    appliquer(vides, angles or HORIZONTAL)
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    elements = []
    for o in bpy.data.objects:
        if o.type != "MESH" and o.type != "CURVE":
            continue
        if o.get("impression"):
            m = masse_piece(o)
            bm = bm_monde(o, dg)
            c, _ = centre_volume(bm)
            bm.free()
        elif "masse_g" in o:
            m = o["masse_g"]
            corners = [o.matrix_world @ Vector(c) for c in o.bound_box]
            c = sum(corners, Vector()) / 8
        else:
            continue
        chaine = []
        p = o.parent
        while p is not None:
            chaine.append(p.name)
            p = p.parent
        elements.append((o.name, m, c, chaine))
    res = {}
    bas = Vector((0, 0, -1))
    pointe = vides["Pointe_Sonde"].matrix_world.translation
    for j, nom in (("epaule", "Servo_2_Epaule"), ("coude", "Servo_3_Coude"), ("poignet", "Servo_4_Poignet")):
        mw = vides[nom].matrix_world
        o = mw.translation
        a = (mw.to_3x3() @ Vector((0, 1, 0))).normalized()  # axe de rotation de l'articulation
        tot, masse, detail = 0.0, 0.0, []
        for n, m, c, chaine in elements:
            if nom in chaine:
                bras_levier = ((c - o).cross(bas)).dot(a) * 1000.0  # mm
                tot += m * bras_levier
                masse += m
                detail.append((n, round(m, 1), round(bras_levier, 1)))
        levier = abs(((pointe - o).cross(Vector((0, 0, 1)))).dot(a)) * 100.0  # cm
        res[j] = {"couple_kgcm": abs(tot) / 1000.0 / 10.0, "masse_portee_g": masse, "detail": detail,
                  "levier_pointe_cm": levier}
    return res
