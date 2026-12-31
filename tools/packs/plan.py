"""What the packs are made of: the sources (who recorded them, under which licence, where they lie) and the
instruments built from them. Everything else in this folder reads this file; to add an instrument, add a line
to PACKS and run `build.py` again.

Only sources whose licence allows giving the recordings on in a public repository are here. Left out on purpose:
the University of Iowa samples (their page allows use, but does not name giving them on), FluidR3 (its newer
notes call the licence "under discussion"), and every library that forbids redistribution.
"""

RAW = "https://raw.githubusercontent.com"

# key: (address of the files, branch, who, licence, page, what the credit must say)
SOURCES = {
    "vsco": dict(
        repo="sgossner/VSCO-2-CE", branch="master", by="Versilian Studios (Sam Gossner) and Ivy Audio (Simon Dalzell)",
        licence="CC0-1.0", page="https://github.com/sgossner/VSCO-2-CE",
        title="VSCO 2: Community Edition",
        note="Public domain. Its readme asks, without requiring it, to credit Versilian Studios/Sam Gossner and link to the VSCO: CE page.",
    ),
    "vcsl": dict(
        repo="sgossner/VCSL", branch="master", by="Versilian Studios", licence="CC0-1.0",
        page="https://github.com/sgossner/VCSL", title="Versilian Community Sample Library",
        note="Public domain: \"no royalties, no credit, no special terms\".",
    ),
    "mtg": dict(
        repo="sfzinstruments/MTG.SoloSax", branch="master",
        by="Music Technology Group, Universitat Pompeu Fabra (recordings); kinwie (trimmed, looped, mapped)",
        licence="CC-BY-4.0", page="https://github.com/sfzinstruments/MTG.SoloSax", title="MTG Solo Saxophones",
        note="Credit is required. The original recordings are on Freesound (packs 20251, 20239, 20247, 20253 of the user MTG).",
    ),
    "cello": dict(
        repo="sfzinstruments/karoryfer-bigcat.cello", branch="master", by="Karoryfer Samples and bigcat instruments",
        licence="CC0-1.0", page="https://github.com/sfzinstruments/karoryfer-bigcat.cello", title="Karoryfer x bigcat cello",
        note="Public domain. Cello played by Kamila Borowiak.",
    ),
    "meatbass": dict(
        repo="sfzinstruments/karoryfer.meatbass", branch="master", by="Karoryfer Samples (D. Smolken)", licence="CC0-1.0",
        page="https://github.com/sfzinstruments/karoryfer.meatbass", title="Meatbass", note="Public domain.",
    ),
    "growly": dict(
        repo="sfzinstruments/karoryfer.growlybass", branch="master", by="Karoryfer Samples (D. Smolken)", licence="CC0-1.0",
        page="https://github.com/sfzinstruments/karoryfer.growlybass", title="Growlybass", note="Public domain.",
    ),
    "shiny": dict(
        repo="sfzinstruments/karoryfer.shinyguitar", branch="master", by="Karoryfer Samples (D. Smolken)", licence="CC0-1.0",
        page="https://github.com/sfzinstruments/karoryfer.shinyguitar", title="Shinyguitar", note="Public domain.",
    ),
    "bng": dict(
        repo="sfzinstruments/karoryfer.black-and-green-guitars", branch="main", by="Karoryfer Samples (recorded by Brian Wood)",
        licence="CC0-1.0", page="https://github.com/sfzinstruments/karoryfer.black-and-green-guitars",
        title="Black And Green Guitars", note="Public domain.",
    ),
    # Archives, not single files: fetched whole and unpacked.
    "nylon": dict(
        archive="https://freepats.zenvoid.org/Guitar/SpanishClassicalGuitar/SpanishClassicalGuitar-SFZ+FLAC-20190618.7z",
        by="roberto@zenvoid.org for the FreePats project", licence="CC0-1.0",
        page="https://freepats.zenvoid.org/Guitar/acoustic-guitar.html", title="Spanish classical guitar", note="Public domain.",
    ),
    "dist": dict(
        archive="https://github.com/freepats/electric-guitar-FSBS-dist2/releases/download/2022-09-11/EGuitarFSBS-dist2-SFZ+FLAC-20220911.7z",
        by="the FreePats project", licence="CC0-1.0", page="https://github.com/freepats/electric-guitar-FSBS-dist2",
        title="Electric Guitar FSBS (dist2)", note="Public domain.",
    ),
}

# Where each licence text and readme is copied from, so that a copy travels with the packs.
LICENCE_FILES = {
    "vsco": ["LICENSE", "Readme.txt"], "vcsl": ["LICENSE", "README.md"], "mtg": ["LICENSE", "README.md"],
    "cello": ["LICENSE", "readme.txt"], "meatbass": ["LICENSE", "readme.txt"], "growly": ["LICENSE", "readme.txt"],
    "shiny": ["LICENSE", "readme.txt"], "bng": ["LICENSE", "readme.txt"],
}


def P(id, family, group, en, es, kind, src, tags=(), layers=2, takes=1, step=3, stereo=False, rate=44100, maxlen=None,
      loop=(1.0, 2.2), params=None, low=None, high=None, drop=(), trim=0.0, bodyweight=None):
    """One instrument.
    kind: "long" (held, gets a loop), "short" (a short note, played once), "pluck" (rings out, played once).
    src: [(source key, folder, regex a file name must match)]. step: the least distance in keys between two
    recordings that are kept. loop: the shortest and longest loop in seconds. maxlen: the longest recording kept.
    low/high: recordings outside these keys are dropped. drop: file names never used (bad takes).
    trim: dB added to the whole pack, set from what the real player measures (packcheck), so that all packs are
    as loud as each other and as the synth sounds. What makes two notes "equally loud" follows from the kind
    (`bodyweight` in the result): held notes ("body") by the level from 0.12 to 0.4 s after the note speaks; short
    and plucked notes ("stroke") by their loudest 75 ms as the ear weighs them."""
    return dict(id=id, family=family, group=group, en=en, es=es, kind=kind, src=src, tags=list(tags), layers=layers,
                takes=takes, step=step, stereo=stereo, rate=rate, maxlen=maxlen, loop=loop, params=params or {}, low=low,
                high=high, drop=set(drop), trim=trim, bodyweight="body" if kind == "long" else "stroke")


V = "vsco"
# "blend" mixes each note with the neighbouring recording. Two recordings of steady tones cancel each other in
# part when mixed (measured in the real player: holes of 7 to 11 dB between neighbouring keys), so it starts at 0.
LONG = dict(attack=0.01, release=0.3, blend=0.0)
SHORT = dict(attack=0.002, release=0.2, blend=0.0)
PLUCK = dict(attack=0.002, release=0.35, blend=0.0)

PACKS = [
    # ---- strings
    P("violin", "strings", "strings", "Violin", "Violín", "long", [(V, "Strings/Solo Violin/Arco Vib", r".")],
      tags=["violin", "solo", "bowed"], step=2, loop=(1.0, 2.4), params=dict(LONG, release=0.28)),
    P("violin-short", "strings", "strings", "Violin, short notes", "Violín, notas cortas", "short",
      [(V, "Strings/Solo Violin/spic", r"rr[12]")], tags=["violin", "solo", "short", "spiccato"], takes=2, step=3, params=SHORT),
    P("violin-plucked", "strings", "strings", "Violin, plucked", "Violín, pizzicato", "pluck",
      [(V, "Strings/Solo Violin/Pizz", r".")], tags=["violin", "solo", "pizzicato", "plucked"], takes=2, step=3, maxlen=1.6, params=PLUCK),
    P("violin-tremolo", "strings", "strings", "Violin, tremolo", "Violín, trémolo", "long",
      [(V, "Strings/Solo Violin/Trem", r".")], tags=["violin", "solo", "tremolo"], layers=1, step=4, loop=(1.2, 2.2), params=LONG),  # see SOFTEN below
    P("cello", "strings", "strings", "Cello", "Violonchelo", "long", [("cello", "Samples/sus", r"_(p|f)_d\.")],
      tags=["cello", "solo", "bowed"], step=2, loop=(1.0, 2.4), params=dict(LONG, release=0.32)),
    P("cello-short", "strings", "strings", "Cello, short notes", "Violonchelo, notas cortas", "short",
      [("cello", "Samples/staccato", r"_(p|f)_[12]\.")], tags=["cello", "solo", "short", "staccato"], takes=2, step=3, params=SHORT),
    P("cello-plucked", "strings", "strings", "Cello, plucked", "Violonchelo, pizzicato", "pluck",
      [("cello", "Samples/pizzcato", r"_[12]\.")], tags=["cello", "solo", "pizzicato", "plucked"], layers=1, takes=2, step=3, maxlen=2.2, params=PLUCK),
    P("double-bass", "strings", "strings", "Double bass, bowed", "Contrabajo con arco", "long",
      [("meatbass", "Samples/arco_looped", r"_vl[13]_down")], tags=["double bass", "contrabass", "solo", "bowed"], step=3,
      rate=32000, loop=(1.0, 2.2), params=dict(LONG, release=0.35)),
    P("double-bass-short", "strings", "strings", "Double bass, short notes", "Contrabajo, notas cortas", "short",
      [(V, "Strings/Solo Contrabass/Spic", r"rr[12]")], tags=["double bass", "contrabass", "short"], layers=1, takes=2, step=3, rate=32000, params=SHORT),
    # No double bass tremolo: only two of its sixteen recordings hold their pitch through the first half second.
    P("viola-section", "strings", "strings", "Violas (section)", "Violas (sección)", "long",
      [(V, "Strings/Viola Section/susvib", r".")], tags=["viola", "section", "bowed"], layers=1, step=4, loop=(1.4, 2.6),
      params=dict(LONG, attack=0.03, release=0.4)),
    P("string-section", "strings", "strings", "String section", "Sección de cuerdas", "long",
      [(V, "Strings/Cello Section/susvib", r"."), (V, "Strings/Viola Section/susvib", r"."), (V, "Strings/Violin Section/susVib", r".")],
      tags=["section", "ensemble", "orchestra", "bowed"], layers=2, step=4, stereo=True, loop=(1.6, 2.8),
      params=dict(LONG, attack=0.04, release=0.45)),
    P("string-section-short", "strings", "strings", "String section, short notes", "Sección de cuerdas, notas cortas", "short",
      [(V, "Strings/Cello Section/spic", r"(rr[12]|RR[12]|_[12]\.)"), (V, "Strings/Viola Section/spic", r"(rr[12]|RR[12]|_[12]\.)"), (V, "Strings/Violin Section/Spic", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["section", "ensemble", "short", "spiccato"], layers=1, takes=2, step=4, stereo=True, params=SHORT),
    P("string-section-plucked", "strings", "strings", "String section, plucked", "Sección de cuerdas, pizzicato", "pluck",
      [(V, "Strings/Cello Section/pizzT", r"(rr[12]|RR[12]|_[12]\.)"), (V, "Strings/Viola Section/pizz", r"(rr[12]|RR[12]|_[12]\.)"), (V, "Strings/Violin Section/Pizz", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["section", "ensemble", "pizzicato", "plucked"], layers=1, takes=2, step=4, stereo=True, maxlen=1.6, params=PLUCK),
    P("string-section-tremolo", "strings", "strings", "String section, tremolo", "Sección de cuerdas, trémolo", "long",
      [(V, "Strings/Cello Section/trem", r"."), (V, "Strings/Viola Section/trem", r"."), (V, "Strings/Violin Section/Trem", r".")],
      tags=["section", "ensemble", "tremolo"], layers=1, step=5, stereo=True, loop=(1.6, 2.6), params=dict(LONG, attack=0.03, release=0.4)),

    # ---- saxophones (credit required)
    P("soprano-sax", "saxes", "winds.sax", "Soprano sax", "Saxofón soprano", "long", [("mtg", "MTG Solo Saxophones/Samples", r"^sop_[pf]_")],
      tags=["sax", "saxophone", "soprano"], step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("alto-sax", "saxes", "winds.sax", "Alto sax", "Saxofón alto", "long", [("mtg", "MTG Solo Saxophones/Samples", r"^alt_[pf]_")],
      tags=["sax", "saxophone", "alto"], step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("tenor-sax", "saxes", "winds.sax", "Tenor sax", "Saxofón tenor", "long", [("mtg", "MTG Solo Saxophones/Samples", r"^ten_[pf]_")],
      tags=["sax", "saxophone", "tenor"], step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("baritone-sax", "saxes", "winds.sax", "Baritone sax", "Saxofón barítono", "long", [("mtg", "MTG Solo Saxophones/Samples", r"^bar_[pf]_")],
      tags=["sax", "saxophone", "baritone"], step=2, drop=("bar_f_21.flac",), loop=(0.8, 2.0), params=dict(LONG, release=0.2)),
    P("tenor-sax-short", "saxes", "winds.sax", "Tenor sax, short notes", "Saxofón tenor, notas cortas", "short",
      [("vcsl", "Aerophones/Reed Aerophones/Tenor Saxophone/Staccato", r"rr[12]\.")], tags=["sax", "saxophone", "tenor", "short", "staccato"],
      layers=2, takes=2, step=3, params=SHORT),

    # ---- winds
    P("flute", "winds", "winds.flutes", "Flute", "Flauta", "long", [(V, "Woodwinds/Flute/susvib", r".")],
      tags=["flute", "vibrato"], layers=1, step=2, loop=(1.0, 2.4), params=dict(LONG, release=0.2)),
    P("flute-plain", "winds", "winds.flutes", "Flute, no vibrato", "Flauta sin vibrato", "long", [(V, "Woodwinds/Flute/susNV", r".")],
      tags=["flute", "plain"], layers=1, step=3, loop=(0.8, 2.0), params=dict(LONG, release=0.2),
      high=88),  # a6 and c7 begin with a puff of air
    P("flute-short", "winds", "winds.flutes", "Flute, short notes", "Flauta, notas cortas", "short", [(V, "Woodwinds/Flute/stac", r"rr[12]")],
      tags=["flute", "short", "staccato"], layers=2, takes=2, step=3, params=SHORT),
    P("piccolo", "winds", "winds.flutes", "Piccolo", "Flautín", "long", [(V, "Woodwinds/Piccolo/Sus", r".")],
      tags=["piccolo", "flute"], layers=1, step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18),
      drop=("piccolo_G4_sustain1.wav",)),  # flutters: held, it falls 9 to 11 dB again and again; c6 plays those keys
    P("recorder", "winds", "winds.flutes", "Recorder", "Flauta dulce", "long",
      [("vcsl", "Aerophones/Edge-blown Aerophones/Baroque Alto Recorder/Sustain", r"."), ("vcsl", "Aerophones/Edge-blown Aerophones/Baroque Soprano Recorder/Sustain", r".")],
      tags=["recorder", "flute", "baroque"], layers=1, step=3, loop=(0.8, 2.0), params=dict(LONG, release=0.15),
      high=86),  # above that the soprano recorder's notes flutter (9 to 12 dB)
    P("recorder-short", "winds", "winds.flutes", "Recorder, short notes", "Flauta dulce, notas cortas", "short",
      [("vcsl", "Aerophones/Edge-blown Aerophones/Baroque Alto Recorder/Staccato", r"."), ("vcsl", "Aerophones/Edge-blown Aerophones/Baroque Soprano Recorder/Staccato", r".")],
      tags=["recorder", "flute", "short"], layers=1, takes=2, step=3, params=SHORT),
    P("ocarina", "winds", "winds.flutes", "Ocarina", "Ocarina", "long",
      [("vcsl", "Aerophones/Edge-blown Aerophones/Ocarina, Typical/Sustains/Sus", r"."), ("vcsl", "Aerophones/Edge-blown Aerophones/Ocarina, Small/Sustain", r".")],
      tags=["ocarina", "flute"], layers=1, step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.15)),
    P("clarinet", "winds", "winds.other", "Clarinet", "Clarinete", "long", [(V, "Woodwinds/Clarinet/susLong", r"_v[13]_")],
      tags=["clarinet"], step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("clarinet-short", "winds", "winds.other", "Clarinet, short notes", "Clarinete, notas cortas", "short", [(V, "Woodwinds/Clarinet/stac", r"rr[12]")],
      tags=["clarinet", "short", "staccato"], layers=1, takes=2, step=3, params=SHORT),
    P("oboe", "winds", "winds.other", "Oboe", "Oboe", "long", [(V, "Woodwinds/Oboe/Vib", r"."), (V, "Woodwinds/Oboe/Sus", r".")],
      tags=["oboe"], step=3, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("oboe-short", "winds", "winds.other", "Oboe, short notes", "Oboe, notas cortas", "short", [(V, "Woodwinds/Oboe/Stacc", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["oboe", "short", "staccato"], layers=1, takes=2, step=3, params=SHORT),
    P("bassoon", "winds", "winds.other", "Bassoon", "Fagot", "long", [(V, "Woodwinds/Bassoon/sus", r".")],
      tags=["bassoon"], step=3, loop=(0.8, 2.0), params=dict(LONG, release=0.2)),
    P("bassoon-short", "winds", "winds.other", "Bassoon, short notes", "Fagot, notas cortas", "short", [(V, "Woodwinds/Bassoon/stac", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["bassoon", "short", "staccato"], layers=1, takes=2, step=3, params=SHORT),

    # ---- brass
    P("trumpet", "brass", "brass", "Trumpet", "Trompeta", "long", [(V, "Brass/Trumpet/sus", r".")],
      tags=["trumpet"], step=2, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("trumpet-short", "brass", "brass", "Trumpet, short notes", "Trompeta, notas cortas", "short", [(V, "Brass/Trumpet/stac", r"_v[13]_rr[12]")],
      tags=["trumpet", "short", "staccato"], takes=2, step=3, params=SHORT),
    P("trumpet-muted", "brass", "brass", "Trumpet with mute", "Trompeta con sordina", "long", [(V, "Brass/Trumpet/straightM-sus", r".")],
      tags=["trumpet", "mute", "muted"], layers=1, step=3, loop=(0.8, 2.0), params=dict(LONG, release=0.18)),
    P("trombone", "brass", "brass", "Trombone", "Trombón", "long", [(V, "Brass/Tenor Trombone/sus", r".")],
      tags=["trombone"], step=3, rate=40000, loop=(0.8, 2.0), params=dict(LONG, release=0.2)),
    P("trombone-short", "brass", "brass", "Trombone, short notes", "Trombón, notas cortas", "short", [(V, "Brass/Tenor Trombone/stac", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["trombone", "short", "staccato"], layers=1, takes=2, step=3, rate=40000, params=SHORT),
    P("french-horn", "brass", "brass", "French horn", "Corno francés", "long", [(V, "Brass/F Horn/sus", r".")],
      tags=["horn", "french horn"], step=3, rate=40000, loop=(0.8, 2.0), params=dict(LONG, release=0.22),
      drop=("MOHorn_sus_F2_v3_1.wav",)),  # begins 40 cents flat and 6 dB soft
    P("french-horn-short", "brass", "brass", "French horn, short notes", "Corno francés, notas cortas", "short", [(V, "Brass/F Horn/stac", r"(rr[12]|RR[12]|_[12]\.)")],
      tags=["horn", "french horn", "short", "staccato"], layers=1, takes=2, step=3, rate=40000, params=SHORT),
    P("tuba", "brass", "brass", "Tuba", "Tuba", "long", [(V, "Brass/Tuba/sus", r".")],
      tags=["tuba"], layers=1, step=3, rate=32000, loop=(0.8, 2.0), params=dict(LONG, release=0.22)),

    # ---- guitars
    P("nylon-guitar", "guitars", "guitar", "Nylon guitar", "Guitarra de nailon", "pluck", [("nylon", "", r"\.flac$")],
      tags=["guitar", "nylon", "classical", "spanish", "acoustic"], layers=1, step=2, maxlen=5.0, params=PLUCK),
    P("archtop-guitar", "guitars", "guitar", "Archtop guitar (acoustic)", "Guitarra de jazz (acústica)", "pluck",
      [("shiny", "Samples/acoustic", r"_vl[24]_rr[12]_1")], tags=["guitar", "archtop", "jazz", "acoustic", "steel"], layers=2, takes=2, step=2,
      maxlen=4.5, params=PLUCK),
    P("electric-guitar", "guitars", "guitar", "Electric guitar, clean", "Guitarra eléctrica limpia", "pluck",
      [("bng", "Samples/black/ord", r"_(p|f)_rr[12]")], tags=["guitar", "electric", "clean"], layers=2, takes=2, step=2, maxlen=5.0, params=PLUCK),
    P("electric-guitar-muted", "guitars", "guitar", "Electric guitar, short muted notes", "Guitarra eléctrica, notas cortas apagadas", "short",
      [("bng", "Samples/black/stac", r"rr[12]")], tags=["guitar", "electric", "muted", "short", "staccato"], layers=1, takes=2, step=3, params=SHORT),
    P("electric-guitar-distorted", "guitars", "guitar", "Electric guitar, distorted", "Guitarra eléctrica distorsionada", "pluck",
      [("dist", "", r"\.flac$")], tags=["guitar", "electric", "distorted", "rock", "overdrive"], layers=1, step=3, maxlen=6.0,
      params=dict(PLUCK, release=0.12)),

    # ---- basses
    P("electric-bass", "basses", "bass.plucked", "Electric bass", "Bajo eléctrico", "pluck", [("growly", "sustain", r"_(p|f)_rr[12]")],
      tags=["bass", "electric", "fingered"], layers=2, takes=2, step=2, rate=32000, maxlen=4.5, params=dict(PLUCK, release=0.15)),
    P("upright-bass", "basses", "bass.plucked", "Upright bass, plucked", "Contrabajo pulsado", "pluck",
      [("meatbass", "Samples/pizz", r"_vl[24]_rr[12]")], tags=["bass", "upright", "double bass", "jazz", "pizzicato"], layers=2, takes=2, step=3,
      rate=32000, maxlen=3.5, params=dict(PLUCK, release=0.2),
      drop=("a0_vl2_rr1.wav", "a0_vl2_rr2.wav")),  # the soft a0 stops after 1.3 s; c1 plays those keys softly
]
# Held packs whose notes may open at most this many dB above their held part; a louder opening is turned down.
SOFTEN = {"violin-tremolo": 4.0}
for _p in PACKS:
    if _p["id"] in SOFTEN:
        _p["soften"] = SOFTEN[_p["id"]]
# Knobs of single ready-made sounds beyond their variant's. The clean electric guitar loses 4 to 5 dB when it is
# made mellow (its highs carry its loudness), so that sound is raised by as much.
VARIANT_EXTRA = {("electric-guitar", "mellow"): dict(level=4.5)}

FAMILIES = {
    "strings": ("Strings", "Cuerdas"), "saxes": ("Saxophones", "Saxofones"), "winds": ("Winds", "Vientos"),
    "brass": ("Brass", "Metales"), "guitars": ("Guitars", "Guitarras"), "basses": ("Basses", "Bajos"),
}


# Ready-made sounds beside each pack's own: the same recordings with the knobs of `multi` set another way.
# (which packs, ending of the id, English, Spanish, knobs)
SOLO_LONG = {p["id"] for p in PACKS if p["kind"] == "long" and "section" not in p["id"]}
NO_VIBRATO = {"soprano-sax", "alto-sax", "tenor-sax", "baritone-sax", "flute-plain", "piccolo", "recorder", "ocarina", "clarinet", "bassoon",
              "trumpet", "trumpet-muted", "trombone", "french-horn", "tuba", "double-bass"} - {"flute-plain"}
VARIANTS = [
    ({p["id"] for p in PACKS if p["kind"] == "long"}, "soft", "{}, slow and soft", "{}, lento y suave",
     dict(attack=0.18, release=0.7, bright=0.75, velocity=0.85)),
    (SOLO_LONG, "legato", "{}, notes joined", "{}, notas ligadas", dict(legato=1.0, glide=0.05)),
    (NO_VIBRATO, "vibrato", "{}, with vibrato", "{}, con vibrato", dict(vibrato=16.0, vibRate=5.4, vibDelay=0.3)),
    ({p["id"] for p in PACKS if p["family"] in ("guitars", "basses") and p["kind"] == "pluck"}, "mellow", "{}, mellow", "{}, sonido suave",
     dict(bright=0.55, velBright=0.5)),
]


# How many dB each pack is raised or lowered so that one note in the middle, played through the real player
# (packcheck: "loud" and "peak" with the fader at -12 dB), is as loud as the synth sounds (-32) and peaks under
# -17.5. Written by `python tools/packs/trims.py <packcheck.jsonl>` after a build; run it and build again until
# it changes nothing.
TRIMS = {"alto-sax": 0.3, "archtop-guitar": 6.2, "baritone-sax": 0.4, "bassoon": 0.7, "bassoon-short": 6.0, "cello": -0.8, "cello-plucked": 7.7, "cello-short": 5.9, "clarinet": 0.0, "clarinet-short": 9.7, "double-bass": 0.8, "double-bass-short": 8.5, "electric-bass": 5.6, "electric-guitar": 2.6, "electric-guitar-distorted": 3.0, "electric-guitar-muted": 0.8, "flute": 0.4, "flute-plain": 0.6, "flute-short": 8.5, "french-horn": 1.0, "french-horn-short": 7.3, "nylon-guitar": 6.4, "oboe": -0.7, "oboe-short": 7.3, "ocarina": 0.9, "piccolo": 0.5, "recorder": 0.3, "recorder-short": 7.4, "soprano-sax": 0.7, "string-section": -3.0, "string-section-plucked": 6.8, "string-section-short": 7.2, "string-section-tremolo": -2.9, "tenor-sax": 0.4, "tenor-sax-short": 7.8, "trombone": 0.3, "trombone-short": 7.7, "trumpet": -0.7, "trumpet-muted": -2.2, "trumpet-short": 6.9, "tuba": 0.7, "upright-bass": 6.5, "viola-section": -0.1, "violin": 0.4, "violin-plucked": 8.5, "violin-short": 8.9, "violin-tremolo": -0.0}
for _p in PACKS:
    _p["trim"] = TRIMS.get(_p["id"], 0.0)


def es_variant(tail, name, pack_id):
    """The Spanish name of a ready-made sound. Spanish words agree with the instrument: "Flauta, lenta y suave",
    "Violas, lentas y suaves", "Contrabajo con arco y vibrato"."""
    first = name.split()[0].strip(",")
    if tail == "soft":
        if first == "Violas":
            return f"{name}, lentas y suaves"
        feminine = first in ("Flauta", "Trompeta", "Tuba", "Ocarina", "Sección")
        return f"{name}, lenta y suave" if feminine else f"{name}, lento y suave"
    if tail == "vibrato":
        return f"{name} y vibrato" if " con " in name else f"{name}, con vibrato"
    if tail == "legato":
        return f"{name}, notas ligadas"
    if tail == "mellow":
        return f"{name}, sonido oscuro" if pack_id == "electric-guitar-distorted" else f"{name}, sonido suave"
    raise ValueError(tail)
