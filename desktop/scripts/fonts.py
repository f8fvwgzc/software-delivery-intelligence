"""Makes assets/fonts/Inter-*.ttf out of InterVariable.ttf (SIL Open Font License 1.1).

    uv run --no-project --with fonttools python scripts/fonts.py InterVariable.ttf assets/fonts

GPUI picks a weight among files, not on an axis, so each weight that is used becomes a file.
"""
import sys
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from fontTools import subset
src, out = sys.argv[1], sys.argv[2]
for weight, style in [(400, "Regular"), (500, "Medium"), (600, "SemiBold")]:
    f = TTFont(src)
    axes = {a.axisTag: a.defaultValue for a in f["fvar"].axes}
    axes["wght"] = weight
    f = instancer.instantiateVariableFont(f, axes)
    # Latin, Greek, Cyrillic, punctuation, arrows, maths: everything else falls back to the system.
    o = subset.Options(); o.layout_features = ["kern","mark","mkmk","calt","ccmp","locl","tnum","case","zero"]; o.name_IDs = ["*"]; o.hinting = False; o.notdef_outline = True
    s = subset.Subsetter(o); s.populate(unicodes=list(range(0x20,0x530))+list(range(0x1E00,0x2300))+[0x2318,0x21E7,0x2325,0x25CF,0x2713,0xFFFD]); s.subset(f)
    # Tabular figures only: Inter also widens the hyphen, which tears "payments-api" apart.
    digits = {f.getBestCmap()[c] for c in range(0x30, 0x3A)}
    gsub = f["GSUB"].table
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "tnum":
            for ix in record.Feature.LookupListIndex:
                for table in gsub.LookupList.Lookup[ix].SubTable:
                    table = getattr(table, "ExtSubTable", table)
                    table.mapping = {a: b for a, b in table.mapping.items() if a in digits}
    n = f["name"]; n.names = [r for r in n.names if r.nameID in (0,5,13,14)]
    for i, t in {1:"Inter" if weight == 400 else f"Inter {style}", 2:"Regular", 3:f"Inter-{style}-SDI", 4:f"Inter {style}", 6:f"Inter-{style}", 16:"Inter", 17:style}.items():
        n.setName(t, i, 3, 1, 0x409)
    f["OS/2"].usWeightClass = weight
    if "STAT" in f: del f["STAT"]
    f.save(f"{out}/Inter-{style}.ttf")
