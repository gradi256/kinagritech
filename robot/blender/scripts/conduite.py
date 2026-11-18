"""Installe la conduite au clavier dans le .blend : texte « agrikin_conduite.py » enregistré (exécuté à l'ouverture
après « Autoriser l'exécution »). Le code exécuté est conduite_blender.py, recopié tel quel."""
from pathlib import Path

import bpy

NOM_TEXTE = "agrikin_conduite.py"


def installer():
    source = (Path(__file__).parent / "conduite_blender.py").read_text(encoding="utf-8")
    texte = bpy.data.texts.get(NOM_TEXTE) or bpy.data.texts.new(NOM_TEXTE)
    texte.clear()
    texte.write(source)
    texte.use_module = True
    return texte
