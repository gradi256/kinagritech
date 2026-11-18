"""Export STL des pièces imprimables et contrôles (maillage fermé, dimensions, volume, parois, surplombs, masse).

Les maillages des pièces imprimées sont déjà dans leur orientation d'impression (voir bras.py) :
l'export écrit les sommets du maillage en millimètres, sans autre transformation.
"""
import math
import os
import struct

import bmesh
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from parametres import COQUE, PAROI_MIN, PLATEAU_IMPRIMANTE, PLA_DENSITE, REMPLISSAGE


def _bm(ob):
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    return bm


def ecrire_stl(chemin, ob):
    """STL binaire en millimètres (repère d'impression)."""
    bm = _bm(ob)
    with open(chemin, "wb") as f:
        f.write(("AgriKin " + ob.name).encode("ascii", "replace")[:80].ljust(80, b" "))
        f.write(struct.pack("<I", len(bm.faces)))
        for t in bm.faces:
            n = t.normal
            f.write(struct.pack("<3f", n.x, n.y, n.z))
            for v in t.verts:
                f.write(struct.pack("<3f", v.co.x * 1000, v.co.y * 1000, v.co.z * 1000))
            f.write(b"\0\0")
    bm.free()


def lire_stl(chemin):
    """Relit un STL binaire (contrôle de l'export) → (nb triangles, bornes min, bornes max)."""
    with open(chemin, "rb") as f:
        f.read(80)
        n = struct.unpack("<I", f.read(4))[0]
        lo, hi = [1e9] * 3, [-1e9] * 3
        for _ in range(n):
            d = struct.unpack("<12fH", f.read(50))
            for k in range(3):
                for c in range(3):
                    lo[c] = min(lo[c], d[3 + 3 * k + c])
                    hi[c] = max(hi[c], d[3 + 3 * k + c])
    return n, lo, hi


def epaisseur_min(bm):
    """Épaisseur locale minimale (mm) : rayon lancé depuis chaque face vers l'intérieur de la matière."""
    tree = BVHTree.FromBMesh(bm)
    mini, ou = float("inf"), None
    valeurs = []
    for f in bm.faces:
        if f.calc_area() < 1e-9:
            continue
        c = f.calc_center_median()
        n = f.normal
        hit = tree.ray_cast(c - n * 1e-6, -n)
        if hit[0] is None:
            continue
        d = hit[3] * 1000.0
        if d < 0.05:  # faces coplanaires
            continue
        valeurs.append(d)
        if d < mini:
            mini, ou = d, (c * 1000.0)
    valeurs.sort()
    p1 = valeurs[int(0.01 * len(valeurs))] if valeurs else None
    return mini, ou, p1


def controler(ob):
    bm = _bm(ob)
    non_manifold = sum(1 for e in bm.edges if not e.is_manifold)
    bords = sum(1 for e in bm.edges if e.is_boundary)
    vol = bm.calc_volume(signed=True) * 1e6  # cm³
    aire = sum(f.calc_area() for f in bm.faces) * 1e4  # cm²
    xs = [v.co.x * 1000 for v in bm.verts]
    ys = [v.co.y * 1000 for v in bm.verts]
    zs = [v.co.z * 1000 for v in bm.verts]
    dims = (max(xs) - min(xs), max(ys) - min(ys), max(zs) - min(zs))
    # Surplombs : faces orientées vers le bas à plus de 45° de la verticale, hors plateau d'impression
    surplomb, ponts = 0.0, 0.0
    for f in bm.faces:
        if f.calc_center_median().z * 1000 <= 0.2:
            continue
        if f.normal.z < -0.999:
            ponts += f.calc_area() * 1e6          # plafond horizontal : pont entre deux appuis
        elif f.normal.z < -math.cos(math.radians(46)):
            surplomb += f.calc_area() * 1e6       # incliné à plus de 45° : demanderait un support
    ep, ou, p1 = epaisseur_min(bm)
    bm.free()
    coque = min(vol, aire * COQUE / 10.0)
    masse = PLA_DENSITE * (coque + REMPLISSAGE * (vol - coque))
    return {
        "objet": ob.name, "stl": ob.get("stl", ""), "quantite": int(ob.get("quantite", 1)),
        "triangles": len(ob.data.polygons), "aretes_non_manifold": non_manifold, "aretes_de_bord": bords,
        "volume_cm3": round(vol, 2), "aire_cm2": round(aire, 1),
        "dimensions_mm": [round(d, 1) for d in dims],
        "tient_sur_plateau": dims[0] <= PLATEAU_IMPRIMANTE and dims[1] <= PLATEAU_IMPRIMANTE and dims[2] <= PLATEAU_IMPRIMANTE,
        "surplomb_mm2": round(surplomb, 0), "ponts_mm2": round(ponts, 0),
        "epaisseur_min_mm": round(ep, 2), "epaisseur_min_ou_mm": [round(c, 1) for c in ou] if ou else None,
        "epaisseur_p1_mm": round(p1, 2) if p1 else None, "paroi_ok": ep >= PAROI_MIN - 1e-3,
        "masse_g": round(masse, 1),
    }


def masse_piece(ob):
    return controler(ob)["masse_g"]


def exporter(objets, dossier):
    os.makedirs(dossier, exist_ok=True)
    for f in os.listdir(dossier):
        if f.endswith(".stl"):
            os.remove(os.path.join(dossier, f))
    res = []
    for ob in objets:
        r = controler(ob)
        chemin = os.path.join(dossier, ob["stl"])
        ecrire_stl(chemin, ob)
        n, lo, hi = lire_stl(chemin)
        r["stl_relu_triangles"] = n
        r["stl_relu_dimensions_mm"] = [round(hi[k] - lo[k], 1) for k in range(3)]
        r["stl_octets"] = os.path.getsize(chemin)
        res.append(r)
    return res
