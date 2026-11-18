"""Outils géométriques communs (bmesh, booléens, collections, propriétés).

Module ajouté à l'organisation demandée pour ne pas répéter ces fonctions dans chaque fichier.
Toutes les fonctions reçoivent des cotes en millimètres et produisent une géométrie en mètres.
"""
import math

import bmesh
import bpy
from mathutils import Matrix, Vector, geometry

from parametres import mm

# ---------------------------------------------------------------------------------------------
# Collections et propriétés
# ---------------------------------------------------------------------------------------------


def collection(chemin, scene=None):
    """Renvoie (et crée au besoin) une collection imbriquée, ex. « Robot/Achete »."""
    scene = scene or bpy.context.scene
    parent = scene.collection
    for nom in chemin.split("/"):
        c = bpy.data.collections.get(nom)
        if c is None:
            c = bpy.data.collections.new(nom)
        if nom not in [x.name for x in parent.children]:
            parent.children.link(c)
        parent = c
    return parent


def marquer(obj, statut, piece, **extra):
    """Pose les propriétés personnalisées exigées : statut (achete/simule) et piece."""
    assert statut in ("achete", "simule"), statut
    obj["statut"] = statut
    obj["piece"] = piece
    for k, v in extra.items():
        obj[k] = v
    return obj


def lisser(me, angle=32.0):
    """Ombrage lisse avec arêtes vives au-delà de l'angle donné."""
    for p in me.polygons:
        p.use_smooth = True
    try:
        me.set_sharp_from_angle(angle=math.radians(angle))
    except Exception:  # API absente : on garde l'ombrage lisse simple
        pass


def objet(nom, bm, coll, statut, piece, mat=None, lisse=False, angle=32.0, **extra):
    """Crée un objet maillage à partir d'un bmesh (coordonnées monde, en mètres)."""
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    if lisse:
        lisser(me, angle)
    ob = bpy.data.objects.new(nom, me)
    coll.objects.link(ob)
    if mat is not None:
        mats = mat if isinstance(mat, (list, tuple)) else [mat]
        for m in mats:
            me.materials.append(m)
    return marquer(ob, statut, piece, **extra)


def vide(nom, coll, position=(0, 0, 0), taille=0.02, forme="ARROWS", statut="simule", piece="Repère"):
    e = bpy.data.objects.new(nom, None)
    e.empty_display_type = forme
    e.empty_display_size = taille
    e.location = position
    coll.objects.link(e)
    return marquer(e, statut, piece)


def parenter(enfant, parent):
    """Parente en conservant la position monde."""
    bpy.context.view_layer.update()
    mw = enfant.matrix_world.copy()
    enfant.parent = parent
    enfant.matrix_world = mw


# ---------------------------------------------------------------------------------------------
# Primitives bmesh (cotes en mm ; « m » = matrice de placement en mètres)
# ---------------------------------------------------------------------------------------------


def M(x=0.0, y=0.0, z=0.0, rx=0.0, ry=0.0, rz=0.0):
    """Matrice de placement : translation en mm, rotations en degrés (ordre X puis Y puis Z)."""
    r = (Matrix.Rotation(math.radians(rz), 4, "Z") @ Matrix.Rotation(math.radians(ry), 4, "Y")
         @ Matrix.Rotation(math.radians(rx), 4, "X"))
    return Matrix.Translation((mm(x), mm(y), mm(z))) @ r


def boite(bm, sx, sy, sz, cx=0.0, cy=0.0, cz=0.0, m=None):
    """Pavé de côtés sx, sy, sz (mm) centré en (cx, cy, cz)."""
    mat = (m or Matrix()) @ Matrix.Translation((mm(cx), mm(cy), mm(cz))) @ Matrix.Diagonal(
        (mm(sx), mm(sy), mm(sz), 1.0))
    r = bmesh.ops.create_cube(bm, size=1.0, matrix=mat)
    return r["verts"]


def boite_z(bm, x0, x1, y0, y1, z0, z1, m=None):
    """Pavé défini par ses bornes (mm), dans n'importe quel ordre."""
    x0, x1 = sorted((x0, x1))
    y0, y1 = sorted((y0, y1))
    z0, z1 = sorted((z0, z1))
    return boite(bm, x1 - x0, y1 - y0, z1 - z0, (x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2, m)


def cylindre(bm, r, h, cx=0.0, cy=0.0, cz=0.0, axe="Z", seg=32, r2=None, m=None):
    """Cylindre (ou tronc de cône si r2) centré en (cx, cy, cz), axe X, Y ou Z."""
    rot = {"Z": Matrix(), "X": Matrix.Rotation(math.pi / 2, 4, "Y"), "Y": Matrix.Rotation(math.pi / 2, 4, "X")}[axe]
    mat = (m or Matrix()) @ Matrix.Translation((mm(cx), mm(cy), mm(cz))) @ rot
    res = bmesh.ops.create_cone(bm, cap_ends=True, cap_tris=False, segments=seg, radius1=mm(r),
                                radius2=mm(r if r2 is None else r2), depth=mm(h), matrix=mat)
    return res["verts"]


def sphere(bm, r, cx=0.0, cy=0.0, cz=0.0, sub=2, m=None, echelle=(1, 1, 1)):
    mat = (m or Matrix()) @ Matrix.Translation((mm(cx), mm(cy), mm(cz))) @ Matrix.Diagonal((*echelle, 1))
    return bmesh.ops.create_icosphere(bm, subdivisions=sub, radius=mm(r), matrix=mat)["verts"]


def sphere_uv(bm, r, cx=0.0, cy=0.0, cz=0.0, seg=24, anneaux=12, m=None, echelle=(1, 1, 1)):
    mat = (m or Matrix()) @ Matrix.Translation((mm(cx), mm(cy), mm(cz))) @ Matrix.Diagonal((*echelle, 1))
    return bmesh.ops.create_uvsphere(bm, u_segments=seg, v_segments=anneaux, radius=mm(r), matrix=mat)["verts"]


def prisme(bm, pts, z0, z1, m=None):
    """Extrusion d'un polygone 2D (liste de (x, y) en mm, sens quelconque) entre z0 et z1."""
    if _aire(pts) < 0:
        pts = list(reversed(pts))
    mat = m or Matrix()
    bas = [bm.verts.new(mat @ Vector((mm(x), mm(y), mm(z0)))) for x, y in pts]
    haut = [bm.verts.new(mat @ Vector((mm(x), mm(y), mm(z1)))) for x, y in pts]
    n = len(pts)
    bm.faces.new(list(reversed(bas)))
    bm.faces.new(haut)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((bas[i], bas[j], haut[j], haut[i]))
    return bas + haut


def _aire(pts):
    return 0.5 * sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1]
                     for i in range(len(pts)))


def cercle_pts(cx, cy, r, n=32, a0=0.0, a1=360.0):
    ferme = abs(a1 - a0) >= 360.0
    k = n if ferme else n + 1
    return [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
             cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(k)]


def enveloppe(cercles, n=48):
    """Enveloppe convexe de plusieurs cercles [(cx, cy, r), …] → polygone (mm)."""
    pts = []
    for cx, cy, r in cercles:
        pts += cercle_pts(cx, cy, r, n)
    idx = geometry.convex_hull_2d([Vector(p) for p in pts])
    return [pts[i] for i in idx]


def rect_arrondi(lx, ly, r, cx=0.0, cy=0.0, n=8):
    """Rectangle à coins arrondis centré (mm)."""
    hx, hy = lx / 2 - r, ly / 2 - r
    pts = []
    for (sx, sy, a) in ((1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)):
        pts += cercle_pts(cx + sx * hx, cy + sy * hy, r, n, a, a + 90)
    return pts


def oblong(longueur, largeur, cx=0.0, cy=0.0, n=12):
    """Trou oblong (stade) d'axe X."""
    r = largeur / 2
    d = longueur / 2 - r
    return cercle_pts(cx + d, cy, r, n, -90, 90) + cercle_pts(cx - d, cy, r, n, 90, 270)


def biseauter(bm, largeur, segments=2, filtre=None):
    """Chanfrein/arrondi des arêtes (pièces non imprimées seulement)."""
    aretes = [e for e in bm.edges if (filtre is None or filtre(e))]
    if aretes:
        bmesh.ops.bevel(bm, geom=aretes, offset=mm(largeur), segments=segments, profile=0.5,
                        affect="EDGES", clamp_overlap=True)


# ---------------------------------------------------------------------------------------------
# Solides imprimables : union de volumes positifs puis soustraction des volumes négatifs
# ---------------------------------------------------------------------------------------------


def _obj_temp(nom, bm, coll):
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(nom, me)
    coll.objects.link(ob)
    return ob


def solide(nom, positifs, negatifs, coll, statut, piece, mat=None, ajouts=None, trous2=None, **extra):
    """Construit un solide fermé par étapes booléennes (solveur MANIFOLD) :

    1. union des ``positifs`` ; 2. retrait des ``negatifs`` ; 3. union des ``ajouts`` ; 4. retrait des ``trous2``.
    Chaque élément est une fonction qui ajoute un volume fermé dans un bmesh neuf (repère monde, mm → m).
    Le solveur MANIFOLD garantit un maillage fermé quand les volumes d'entrée le sont.
    """
    tmp = bpy.data.collections.new("_tmp_" + nom)
    bpy.context.scene.collection.children.link(tmp)
    bm0 = bmesh.new()
    positifs[0](bm0)
    base = _obj_temp(nom, bm0, coll)
    etapes = [("UNION", positifs[1:]), ("DIFFERENCE", negatifs), ("UNION", ajouts or []), ("DIFFERENCE", trous2 or [])]
    for k, (op, fns) in enumerate(etapes):
        if not fns:
            continue
        c = bpy.data.collections.new(f"_{k}_{nom}")
        tmp.children.link(c)
        for i, f in enumerate(fns):
            b = bmesh.new()
            f(b)
            _obj_temp(f"{nom}_{k}_{i}", b, c)
        md = base.modifiers.new(f"etape{k}", "BOOLEAN")
        md.operation = op
        md.operand_type = "COLLECTION"
        md.collection = c
        md.solver = "MANIFOLD"
    appliquer_modificateurs(base)
    for c in list(tmp.children):
        for o in list(c.objects):
            me = o.data
            bpy.data.objects.remove(o)
            bpy.data.meshes.remove(me)
        bpy.data.collections.remove(c)
    bpy.data.collections.remove(tmp)
    # Le booléen recopie des emplacements de matériau (vides) des volumes de découpe : on les retire.
    base.data.materials.clear()
    for p in base.data.polygons:
        p.material_index = 0
    if mat is not None:
        base.data.materials.append(mat)
    lisser(base.data, 35.0)
    return marquer(base, statut, piece, **extra)


def appliquer_modificateurs(ob):
    dg = bpy.context.evaluated_depsgraph_get()
    dg.update()
    ev = ob.evaluated_get(dg)
    me = bpy.data.meshes.new_from_object(ev)
    ancien = ob.data
    ob.modifiers.clear()
    ob.data = me
    me.name = ob.name
    bpy.data.meshes.remove(ancien)


# ---------------------------------------------------------------------------------------------
# Courbes (fils, câbles) et textes
# ---------------------------------------------------------------------------------------------


def tube(nom, pts, rayon, coll, statut, piece, mat=None, resolution=10, **extra):
    """Courbe de Bézier lissée passant par des points (mm), avec section circulaire."""
    cu = bpy.data.curves.new(nom, "CURVE")
    cu.dimensions = "3D"
    cu.bevel_depth = mm(rayon)
    cu.bevel_resolution = 3
    cu.resolution_u = resolution
    cu.use_fill_caps = True
    sp = cu.splines.new("BEZIER")
    sp.bezier_points.add(len(pts) - 1)
    for bp, p in zip(sp.bezier_points, pts):
        bp.co = Vector([mm(c) for c in p])
        bp.handle_left_type = bp.handle_right_type = "AUTO"
    ob = bpy.data.objects.new(nom, cu)
    coll.objects.link(ob)
    if mat is not None:
        cu.materials.append(mat)
    return marquer(ob, statut, piece, **extra)


def texte(nom, chaine, taille, matrice, coll, statut, piece, mat=None, epaisseur=0.0, align="CENTER"):
    cu = bpy.data.curves.new(nom, "FONT")
    cu.body = chaine
    cu.size = mm(taille)
    cu.extrude = mm(epaisseur)
    cu.align_x = align
    cu.align_y = "CENTER"
    ob = bpy.data.objects.new(nom, cu)
    ob.matrix_world = matrice
    coll.objects.link(ob)
    if mat is not None:
        cu.materials.append(mat)
    return marquer(ob, statut, piece)


# ---------------------------------------------------------------------------------------------
# Mesures sur les maillages
# ---------------------------------------------------------------------------------------------


def bm_monde(ob, dg=None):
    """bmesh triangulé de l'objet évalué, en coordonnées monde."""
    dg = dg or bpy.context.evaluated_depsgraph_get()
    ev = ob.evaluated_get(dg)
    me = ev.to_mesh()
    bm = bmesh.new()
    bm.from_mesh(me)
    bm.transform(ob.matrix_world)
    ev.to_mesh_clear()
    bmesh.ops.triangulate(bm, faces=bm.faces)
    return bm


def centre_volume(bm):
    """Centre de gravité volumique d'un maillage fermé (tétraèdres signés)."""
    v_tot, c = 0.0, Vector()
    for f in bm.faces:
        a, b, d = (v.co for v in f.verts[:3])
        v = a.dot(b.cross(d)) / 6.0
        v_tot += v
        c += v * (a + b + d) / 4.0
    return (c / v_tot if abs(v_tot) > 1e-15 else Vector()), v_tot


def multi(nom, parties, coll, statut, piece, m=None, lisse=False, angle=32.0, **extra):
    """Objet à plusieurs matériaux : ``parties`` = liste de (matériau, fonction(bm)).

    Les fonctions construisent dans le repère local de la pièce (mm) ; ``m`` place l'objet dans le monde.
    """
    bm = bmesh.new()
    mats = []
    for mat, fn in parties:
        n0 = len(bm.faces)
        fn(bm)
        bm.faces.ensure_lookup_table()
        if mat not in mats:
            mats.append(mat)
        idx = mats.index(mat)
        for f in bm.faces[n0:]:
            f.material_index = idx
    me = bpy.data.meshes.new(nom)
    bm.to_mesh(me)
    bm.free()
    if lisse:
        lisser(me, angle)
    for mt in mats:
        me.materials.append(mt)
    ob = bpy.data.objects.new(nom, me)
    if m is not None:
        ob.matrix_world = m
    coll.objects.link(ob)
    return marquer(ob, statut, piece, **extra)


def revolution(bm, profil, cx=0.0, cy=0.0, seg=48):
    """Solide de révolution autour de l'axe Z passant par (cx, cy) ; profil = [(r, z), …] fermé sur l'axe."""
    vs = [bm.verts.new((mm(cx + r), mm(cy), mm(z))) for r, z in profil]
    es = [bm.edges.new((vs[i], vs[i + 1])) for i in range(len(vs) - 1)]
    res = bmesh.ops.spin(bm, geom=vs + es, cent=(mm(cx), mm(cy), 0), axis=(0, 0, 1), angle=2 * math.pi,
                         steps=seg, use_duplicate=False)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-8)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return res
