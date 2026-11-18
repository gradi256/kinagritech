"""Fabrique guide-manipuler-le-robot.html et guide-conduire-le-robot.html (puis les PDF avec Chrome).

Les captures font 1372 × 892 ; la bande noire du haut (30 px) est masquée par le viewBox.
Chaque repère : (x, y, rayon, numéro, texte) dans les coordonnées de la capture.
"""
import html
from pathlib import Path

ICI = Path(__file__).parent

ETAPES = [
    {
        "titre": "Mettre les couleurs",
        "image": "4-tout-gris.jpg",
        "zoom": (900, 40, 1140, 105),
        "texte": [
            "Si ton robot est tout gris, c'est normal : Blender montre parfois les objets sans leur peinture.",
            "En haut à droite de la grande image, il y a <b>4 petites boules</b>. Clique sur la <b>3<sup>e</sup> boule</b> (repère 1).",
            "Et voilà : le sable, les plantes et le robot orange reviennent en couleurs.",
        ],
        "reperes": [(1072, 67, 22, 1, "3e boule = couleurs")],
    },
    {
        "titre": "Regarder autour du robot",
        "image": "1-depart.jpg",
        "zoom": (950, 95, 1135, 265),
        "texte": [
            "La grande image, c'est comme une caméra que tu tiens dans la main.",
            "<b>Tourner autour</b> : pose la souris sur les boules de couleur X Y Z (repère 1), garde le clic appuyé et bouge la souris.",
            "<b>S'approcher / s'éloigner</b> : la <b>loupe</b> (repère 2), clic appuyé et bouge vers le haut ou le bas. Sur le pavé tactile : pince avec deux doigts.",
            "<b>Glisser l'image</b> : la <b>main</b> (repère 3), clic appuyé et bouge.",
        ],
        "reperes": [(1055, 150, 42, 1, "tourner"), (1080, 205, 16, 2, "loupe"), (1080, 234, 16, 3, "main")],
    },
    {
        "titre": "Vérifier que le pupitre est choisi",
        "image": "1-depart.jpg",
        "zoom": (1130, 250, 1372, 320),
        "texte": [
            "Le <b>pupitre</b>, c'est la télécommande du bras. Il s'appelle <b>Pupitre_Bras</b>.",
            "Regarde en haut à gauche de la grande image (repère 1) et en haut du panneau de droite (repère 2) : il faut lire <b>Pupitre_Bras</b>.",
            "Si tu lis un autre nom, ce n'est pas grave : menu <b>Fichier → Recharger</b>, puis <b>Revenir</b>. Blender recharge le fichier et choisit le pupitre tout seul.",
        ],
        "reperes": [(195, 135, 30, 1, "Pupitre_Bras"), (1234, 273, 34, 2, "Pupitre_Bras")],
    },
    {
        "titre": "Ouvrir la boîte à curseurs",
        "image": "1-depart.jpg",
        "zoom": (1128, 450, 1372, 745),
        "texte": [
            "Dans la colonne d'icônes à droite, clique sur le <b>petit carré orange</b> (repère 1).",
            "Descends un peu et clique sur <b>Propriétés personnalisées</b> (repère 2) pour l'ouvrir.",
            "Tu vois maintenant les 5 curseurs : <b>Base, Coude, Epaule, Poignet, Sonde</b> (repère 3).",
            "Les cases <b>jaunes</b> (anim_…) gardent le film du robot : <b>on n'y touche pas</b>.",
        ],
        "reperes": [(1144, 474, 16, 1, "carré orange"), (1245, 538, 26, 2, ""), (1283, 646, 54, 3, "5 curseurs")],
    },
    {
        "titre": "Allumer la télécommande",
        "image": "2-base-60.jpg",
        "zoom": (1150, 585, 1372, 735),
        "texte": [
            "Coche la case <b>Utiliser_les_curseurs</b> (repère 1). Une coche bleue apparaît.",
            "Case cochée : <b>c'est toi qui commandes le bras</b>. Case vide : le robot joue son film tout seul.",
        ],
        "reperes": [(1256, 717, 16, 1, "coche ici")],
    },
    {
        "titre": "Faire tourner le bras",
        "image": "2-base-60.jpg",
        "zoom": (380, 170, 770, 560),
        "texte": [
            "<b>Double-clique</b> sur le nombre de <b>Base</b> (repère 1), tape <b>60</b> puis la touche <b>Entrée</b>.",
            "Le bras tourne sur lui-même, comme quand tu tournes la tête pour dire « non » (repère 2).",
            "Autre façon : clic appuyé sur le nombre et glisse vers la gauche ou la droite.",
        ],
        "reperes": [(1283, 600, 20, 1, "60"), (575, 390, 80, 2, "le bras a tourné")],
    },
    {
        "titre": "Plier le bras",
        "image": "3-bras-penche.jpg",
        "zoom": (470, 140, 890, 520),
        "texte": [
            "Mets <b>Epaule</b> à <b>35</b> et <b>Coude</b> à <b>70</b> (repère 1), de la même façon : double-clic, le nombre, Entrée.",
            "L'épaule penche le bras en avant et le coude le déplie, comme quand tu tends le bras pour attraper un jouet (repère 2).",
        ],
        "reperes": [(1283, 635, 30, 1, "35 et 70"), (690, 330, 95, 2, "bras penché")],
    },
    {
        "titre": "Regarder le film du robot",
        "image": "1-depart.jpg",
        "zoom": (480, 690, 1372, 850),
        "texte": [
            "<b>Décoche</b> la case Utiliser_les_curseurs (repère 1).",
            "Pose la souris sur la grande image et appuie sur la <b>barre d'espace</b>, ou clique sur le bouton <b>Lecture ▶</b> (repère 2).",
            "Le robot plante sa sonde dans le sable, puis la remonte (images 0 à 120). Barre d'espace encore une fois pour arrêter.",
            "Pour revenir au début du film : <b>Maj + flèche gauche</b>.",
        ],
        "reperes": [(1256, 717, 16, 1, "décoche"), (558, 824, 18, 2, "Lecture")],
    },
]

CURSEURS = [
    ("Base", "−90 à 90", "Le bras tourne sur lui-même, comme ta tête qui dit « non »."),
    ("Epaule", "−90 à 90", "Le bras se penche en avant ou en arrière."),
    ("Coude", "0 à 180", "Le bras se plie au milieu, comme ton coude."),
    ("Poignet", "−90 à 90", "Le bout du bras se plie, comme ta main qui dit « coucou »."),
    ("Sonde", "−90 à 90", "Le capteur tourne sur lui-même, comme un tournevis."),
]


def svg(etape, zoom=None):
    if zoom:
        x0, y0, x1, y1 = zoom
        k = max((x1 - x0) / 1372 * 2.2, 0.3)
        vb, cls = f"{x0} {y0} {x1 - x0} {y1 - y0}", "loupe"
    else:
        k, vb, cls = 1.0, "0 30 1372 862", "capture"
    marques = []
    for rep in etape["reperes"]:
        x, y, r, n, txt = rep[:5]
        ry = rep[5] if len(rep) > 5 else r
        bx, by = x + r * 0.72, y - ry * 0.72
        marques.append(f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{ry}" class="anneau" stroke-width="{6 * k:.2f}"/>')
        marques.append(f'<circle cx="{bx}" cy="{by}" r="{17 * k:.2f}" class="pastille" stroke-width="{3 * k:.2f}"/>')
        marques.append(f'<text x="{bx}" y="{by + 7 * k:.2f}" class="num" font-size="{20 * k:.2f}">{n}</text>')
        if txt and not zoom:
            if x > 1000:
                tx, ty, anchor = x - r - 8, y + 8, "end"
            else:
                tx, ty, anchor = x, y + ry + 30, "middle"
            marques.append(f'<text x="{tx}" y="{ty}" text-anchor="{anchor}" class="etiq">{html.escape(txt)}</text>')
    return (
        f'<svg viewBox="{vb}" class="{cls}" role="img">'
        f'<image href="images/{etape["image"]}" x="0" y="0" width="1372" height="892"/>'
        + "".join(marques)
        + "</svg>"
    )


def page():
    blocs = []
    for i, e in enumerate(ETAPES, 1):
        paras = "".join(f"<p>{t}</p>" for t in e["texte"])
        blocs.append(
            f'<section class="etape"><h2><span class="rond">{i}</span>{e["titre"]}</h2>{svg(e)}<div class="texte">{paras}</div><p class="legende-loupe">🔍 La même chose, en plus gros :</p>{svg(e, e["zoom"])}</section>'
        )
    lignes = "".join(f"<tr><td><b>{n}</b></td><td>{p}</td><td>{d}</td></tr>" for n, p, d in CURSEURS)
    return f"""<!doctype html>
<html lang="fr"><head><meta charset="utf-8">
<title>Manipuler le robot dans Blender</title>
<style>
@page {{ size: A4; margin: 14mm 13mm; }}
:root {{ --encre:#1d2a22; --doux:#55645a; --orange:#e8590c; --vert:#2f7d4a; --fond:#fffaf2; }}
* {{ box-sizing:border-box; }}
body {{ font-family: -apple-system, "Helvetica Neue", Arial, sans-serif; color:var(--encre); margin:0; font-size:12.5pt; line-height:1.45; }}
h1 {{ font-size:25pt; margin:0 0 4mm; line-height:1.15; }}
h1 small {{ display:block; font-size:13pt; color:var(--doux); font-weight:500; margin-top:2mm; }}
.couverture {{ page-break-after: always; }}
.histoire {{ background:var(--fond); border:2px solid #f1d9b5; border-radius:5mm; padding:5mm 6mm; margin:5mm 0; }}
.histoire p {{ margin:0 0 2mm; }}
table {{ width:100%; border-collapse:collapse; margin:3mm 0 5mm; font-size:11.5pt; }}
td, th {{ border-bottom:1px solid #ddd; padding:2.2mm 2mm; text-align:left; vertical-align:top; }}
th {{ background:#eef5ef; }}
.regles {{ display:grid; grid-template-columns:1fr 1fr 1fr; gap:3mm; }}
.regle {{ border:2px solid var(--vert); border-radius:4mm; padding:3mm 4mm; font-size:11pt; }}
.regle strong {{ display:block; color:var(--vert); font-size:12pt; margin-bottom:1mm; }}
.etape {{ page-break-inside: avoid; break-inside: avoid; margin-bottom:7mm; }}
.etape {{ page-break-after: always; }}
h2 {{ font-size:17pt; margin:0 0 3mm; display:flex; align-items:center; gap:3mm; }}
.rond {{ display:inline-grid; place-items:center; width:10mm; height:10mm; border-radius:50%; background:var(--orange); color:#fff; font-size:15pt; }}
.capture {{ width:100%; display:block; border-radius:3mm; border:1px solid #ccc; }}
.anneau {{ fill:none; stroke:#ff3b30; }}
.pastille {{ fill:#ff3b30; stroke:#fff; }}
.num {{ fill:#fff; font-weight:700; font-family:-apple-system, Arial, sans-serif; text-anchor:middle; }}
.loupe {{ width:100%; height:64mm; display:block; background:#2b2b2b; border-radius:3mm; border:3px solid #ff3b30; margin-top:1mm; }}
.legende-loupe {{ margin:3mm 0 1mm; font-weight:600; color:var(--doux); }}
.etiq {{ font:700 24px -apple-system, Arial, sans-serif; fill:#fff; stroke:#ff3b30; stroke-width:9; paint-order:stroke; stroke-linejoin:round; }}
.texte p {{ margin:2mm 0; }}
.fin {{ page-break-before: always; }}
.fin li {{ margin-bottom:2mm; }}
code {{ background:#f3f3f3; padding:0.5mm 1.5mm; border-radius:1mm; font-size:10pt; }}
pre {{ background:#f3f3f3; padding:3mm; border-radius:2mm; font-size:9pt; white-space:pre-wrap; }}
</style></head><body>
<section class="couverture">
<h1>Faire bouger le robot AgriKin dans Blender<small>Le guide expliqué tout simplement, pas à pas, avec les vraies images de ton écran</small></h1>
<div class="histoire">
<p>Notre robot, c'est une <b>petite voiture avec un bras</b>. Au bout du bras, il y a une <b>sonde</b> : on la plante dans le sable pour savoir si les plantes ont soif.</p>
<p>Le bras a <b>5 articulations</b>, comme ton bras à toi. Dans Blender, chaque articulation a un <b>curseur</b> : un nombre que tu changes, et le bras bouge.</p>
<p>Tous les curseurs sont rangés dans une sorte de <b>télécommande</b> qui s'appelle <b>Pupitre_Bras</b>.</p>
</div>
<h2>Les 5 curseurs</h2>
<table><tr><th>Curseur</th><th>Valeurs</th><th>Ce que fait le bras</th></tr>{lignes}</table>
<p style="font-size:11pt;color:var(--doux)">Les nombres sont des degrés. Au départ, le bras est replié : Base 0, Epaule −40, Coude 130, Poignet −90, Sonde 0.</p>
<h2>Les 3 règles d'or</h2>
<div class="regles">
<div class="regle"><strong>Je me suis trompé ?</strong>Appuie sur <b>Cmd + Z</b> : Blender annule. Tu peux le faire plusieurs fois.</div>
<div class="regle"><strong>Les touches ne marchent pas ?</strong>La souris doit être <b>posée sur la grande image</b> quand tu appuies sur une touche.</div>
<div class="regle"><strong>Je quitte ?</strong>Blender demande d'enregistrer : choisis <b>Ne pas enregistrer</b>. Le fichier reste propre.</div>
</div>
</section>
{''.join(blocs)}
<section class="fin">
<h2><span class="rond">★</span>Le tour en 5 gestes</h2>
<ol>
<li>Couleurs : 3<sup>e</sup> petite boule en haut à droite.</li>
<li>Vérifier <b>Pupitre_Bras</b> (sinon Fichier → Recharger).</li>
<li>Carré orange → <b>Propriétés personnalisées</b>.</li>
<li>Cocher <b>Utiliser_les_curseurs</b>.</li>
<li>Double-clic sur un nombre, taper la valeur, Entrée : le bras bouge.</li>
</ol>
<h2>Si tout est cassé</h2>
<p>Pas de panique : tout le robot se reconstruit à partir des scripts. Dans le Terminal, depuis le dossier du projet :</p>
<pre>/Applications/Blender.app/Contents/MacOS/Blender --background --factory-startup --python robot/blender/scripts/construire.py</pre>
<p>Cela refait <code>robot/blender/agrikin_robot.blend</code> en quelques minutes (sans les rendus d'images). Les explications techniques sont dans <code>robot/blender/README.md</code>.</p>
</section>
</body></html>"""


ETAPES_CONDUITE = [
    {
        "titre": "Autoriser le script de conduite",
        "image": "6-autoriser.jpg",
        "zoom": (390, 395, 985, 525),
        "texte": [
            "La conduite au clavier est un petit programme rangé dans le fichier. À l'ouverture, Blender demande la permission de le lancer.",
            "Clique sur <b>Autoriser l'exécution</b> (repère 1). C'est notre propre programme : il ne touche qu'au robot.",
            "Tu as cliqué « Continuer en sécurité » par erreur ? Menu <b>Fichier → Recharger</b>, puis <b>Revenir</b> : la question revient.",
        ],
        "reperes": [(710, 496, 90, 1, "", 22)],
    },
    {
        "titre": "Ouvrir l'onglet AgriKin",
        "image": "7-onglet-agrikin.jpg",
        "zoom": (870, 100, 1130, 330),
        "texte": [
            "Le panneau latéral est ouvert à droite de la grande image (sinon : souris sur la grande image et touche <b>N</b>).",
            "Clique sur l'onglet <b>AgriKin</b>, tout en bas de la colonne d'onglets (repère 1).",
            "Clique sur le gros bouton <b>Conduire au clavier</b> (repère 2). La liste des touches est juste en dessous.",
        ],
        "reperes": [(1113, 333, 14, 1, "AgriKin", 32), (985, 153, 110, 2, "", 20)],
    },
    {
        "titre": "Conduire avec les flèches",
        "image": "8-conduite-depart.jpg",
        "zoom": (300, 75, 830, 110),
        "texte": [
            "En haut de la grande image, Blender écrit les touches de conduite (repère 1) : tu es en train de conduire.",
            "<b>↑</b> avance, <b>↓</b> recule, <b>←</b> et <b>→</b> font tourner le robot sur place. Garde la touche appuyée pour rouler.",
            "Appuie sur <b>V</b> pour te placer derrière le robot, comme dans un jeu de voiture (c'est la vue de l'image). <b>F</b> : la vue suit le robot sans tourner avec lui.",
            "Les roues tournent vraiment, et le robot monte et penche sur les planches de terre.",
        ],
        "reperes": [(565, 92, 240, 1, "", 16), (565, 480, 110, 2, "le robot")],
    },
    {
        "titre": "Les obstacles arrêtent le robot",
        "image": "10-obstacle.jpg",
        "zoom": (380, 75, 760, 110),
        "texte": [
            "Comme dans la vraie vie, le robot ne traverse pas les rochers, l'arbre, la citerne, la souche, les panneaux ni la clôture.",
            "S'il touche un obstacle, Blender écrit <b>Obstacle !</b> en haut de l'image (repère 1). Recule avec <b>↓</b> ou tourne avec <b>←</b> <b>→</b>.",
            "Les plantes ne bloquent pas, mais un bon pilote passe dans l'allée sans les écraser !",
        ],
        "reperes": [(565, 92, 160, 1, "", 16)],
    },
    {
        "titre": "Prendre une mesure",
        "image": "11-mesure.jpg",
        "zoom": (360, 250, 780, 500),
        "texte": [
            "Arrête-toi au-dessus de la terre (une planche) et appuie sur <b>M</b>.",
            "Le bras descend et plante la sonde dans le sol (repère 1), puis il remonte. Pendant la mesure, le robot ne roule pas.",
            "En bas, le compteur d'images avance de 0 à 120 (repère 2) : c'est le film de la mesure.",
        ],
        "reperes": [(560, 380, 110, 1, "la sonde descend"), (843, 824, 34, 2, "", 16)],
    },
    {
        "titre": "Arrêter et revenir au départ",
        "image": "7-onglet-agrikin.jpg",
        "zoom": (870, 100, 1130, 330),
        "texte": [
            "Pour arrêter de conduire : touche <b>Échap</b>. Le texte d'aide disparaît du haut de l'image.",
            "Pour ramener le robot au milieu de l'allée : bouton <b>Remettre le robot au départ</b> (repère 1).",
            "En quittant Blender, choisis <b>Ne pas enregistrer</b> : le robot repartira du départ la prochaine fois.",
        ],
        "reperes": [(985, 310, 110, 1, "", 18)],
    },
]


def page_conduite():
    entete = page().split("<body>")[0].replace("<title>Manipuler le robot dans Blender</title>", "<title>Conduire le robot dans Blender</title>")
    blocs = []
    for i, e in enumerate(ETAPES_CONDUITE, 1):
        paras = "".join(f"<p>{t}</p>" for t in e["texte"])
        blocs.append(
            f'<section class="etape"><h2><span class="rond">{i}</span>{e["titre"]}</h2>{svg(e)}<div class="texte">{paras}</div>'
            f'<p class="legende-loupe">🔍 La même chose, en plus gros :</p>{svg(e, e["zoom"])}</section>'
        )
    touches = "".join(f"<tr><td><b>{t}</b></td><td>{d}</td></tr>" for t, d in (
        ("↑", "avancer"), ("↓", "reculer"), ("← →", "tourner sur place"), ("M", "prendre une mesure (le bras plante la sonde)"),
        ("V", "vue derrière le robot, comme un jeu de voiture"), ("F", "la vue suit le robot"), ("Échap", "arrêter de conduire")))
    return f"""{entete}<body>
<section class="couverture">
<h1>Conduire le robot AgriKin dans Blender<small>Avec les flèches du clavier, comme dans la maquette web</small></h1>
<div class="histoire">
<p>Le robot a <b>4 roues</b> et des moteurs. Dans Blender, tu peux le <b>conduire</b> dans l'allée du champ avec les <b>flèches du clavier</b>.</p>
<p>Il s'arrête devant les obstacles, et la touche <b>M</b> lui fait prendre une mesure avec sa sonde, comme le vrai robot.</p>
<p>Le vrai robot se conduira avec la <b>manette PS2</b> : la croix de la manette fera la même chose que les flèches.</p>
</div>
<h2>Les touches</h2>
<table><tr><th>Touche</th><th>Ce que fait le robot</th></tr>{touches}</table>
<p style="font-size:11pt;color:var(--doux)">Sur un clavier français, <b>Z Q S D</b> marchent aussi. Le robot roule à 25 cm par seconde, à peu près la vitesse d'un châssis à moteurs TT.</p>
<h2>Les 3 règles d'or</h2>
<div class="regles">
<div class="regle"><strong>Rien ne bouge ?</strong>Vérifie que le texte des touches est écrit en haut de la grande image. Sinon, reclique sur <b>Conduire au clavier</b>.</div>
<div class="regle"><strong>Le robot est perdu ?</strong>Bouton <b>Remettre le robot au départ</b> dans l'onglet AgriKin.</div>
<div class="regle"><strong>Je quitte ?</strong>Choisis <b>Ne pas enregistrer</b>. Le fichier reste propre.</div>
</div>
</section>
{''.join(blocs)}
<section class="fin">
<h2><span class="rond">★</span>Le tour en 4 gestes</h2>
<ol>
<li>À l'ouverture : <b>Autoriser l'exécution</b>.</li>
<li>Onglet <b>AgriKin</b> → <b>Conduire au clavier</b>.</li>
<li>Flèches pour rouler, <b>V</b> pour la vue arrière, <b>M</b> pour mesurer.</li>
<li><b>Échap</b> pour arrêter, <b>Remettre le robot au départ</b> pour recommencer.</li>
</ol>
<p>Pour bouger le bras à la main avec les 5 curseurs, voir l'autre guide : <code>guide-manipuler-le-robot.pdf</code>.</p>
</section>
</body></html>"""


if __name__ == "__main__":
    (ICI / "guide-manipuler-le-robot.html").write_text(page(), encoding="utf-8")
    (ICI / "guide-conduire-le-robot.html").write_text(page_conduite(), encoding="utf-8")
    print("écrit", ICI / "guide-manipuler-le-robot.html")
