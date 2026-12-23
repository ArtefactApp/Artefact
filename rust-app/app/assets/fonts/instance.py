"""Pins the variable axes Kotlin sets per style, the way Android does at run time,
into static fonts with their own family names (cosmic-text varies only wght)."""
import sys, os
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer

src, out = sys.argv[1], sys.argv[2]

def rename(f, family):
    name = f['name']
    for rec in list(name.names):
        if rec.nameID in (16, 17, 21, 22, 25):
            name.removeNames(nameID=rec.nameID)
    name.setName(family, 1, 3, 1, 0x409)
    name.setName('Regular', 2, 3, 1, 0x409)
    name.setName(family + ' Regular', 4, 3, 1, 0x409)
    name.setName(family.replace(' ', '') + '-Regular', 6, 3, 1, 0x409)
    for rec in list(name.names):
        if rec.platformID != 3 and rec.nameID in (1, 2, 4, 6):
            name.removeNames(nameID=rec.nameID, platformID=rec.platformID)
    f['OS/2'].usWeightClass = 400
    f['OS/2'].usWidthClass = 5

def make(file, family, axes, outname):
    f = TTFont(os.path.join(src, file))
    f = instancer.instantiateVariableFont(f, axes)
    rename(f, family)
    if 'STAT' in f:
        del f['STAT']
    f.save(os.path.join(out, outname))
    print(outname, os.path.getsize(os.path.join(out, outname)))

# ClearType.DotTitle / DeskTodo: Doto at 800, ROND 60.
make('doto.ttf', 'Artefact Doto', {'wght': 800, 'ROND': 60}, 'doto_800_rond60.ttf')
# DeskNotes: fraunces(600, soft 50, 72 sp), WONK 0.
make('fraunces.ttf', 'Artefact Fraunces Notes', {'wght': 600, 'SOFT': 50, 'opsz': 72, 'WONK': 0}, 'fraunces_notes.ttf')
# DeskSlides: fraunces(900, soft 0, 72 sp), WONK 0.
make('fraunces.ttf', 'Artefact Fraunces Slides', {'wght': 900, 'SOFT': 0, 'opsz': 72, 'WONK': 0}, 'fraunces_slides.ttf')
# ToolsTitle: fraunces(700, soft 100, 72 sp, wonk 1).
make('fraunces.ttf', 'Artefact Fraunces Tools', {'wght': 700, 'SOFT': 100, 'opsz': 72, 'WONK': 1}, 'fraunces_tools.ttf')
# DeskSheets: bricolage(650, width 75, 72 sp).
make('bricolage.ttf', 'Artefact Bricolage Sheets', {'wght': 650, 'wdth': 75, 'opsz': 72}, 'bricolage_sheets.ttf')
# DeskAudio: bricolage(300, width 100, 72 sp).
make('bricolage.ttf', 'Artefact Bricolage Audio', {'wght': 300, 'wdth': 100, 'opsz': 72}, 'bricolage_audio.ttf')
