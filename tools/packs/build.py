"""Makes the packs of recorded instruments from the source recordings.

    python tools/packs/fetch.py                  once: fetches the sources (about 1.5 GB) into out/packs-src
    python tools/packs/build.py                  every pack of plan.py into out/packs/<family>/<id>/
    python tools/packs/build.py violin cello     only these
    python tools/packs/check.py                  measures the finished packs again and draws pictures

For every recording it finds the true pitch (file names are wrong in places), cuts the silence before the note,
makes neighbouring notes equally loud, finds a stretch that can repeat for held notes, and writes FLAC files with
a `pack.json` that the instrument `multi` plays (docs/packs.md). `CREDITS.md` names every source.
Needs numpy, scipy and soundfile (py7zr for fetch.py), in a Python environment of their own:
    uv venv --python 3.12 out/packs-venv && uv pip install --python out/packs-venv/Scripts/python.exe numpy scipy soundfile matplotlib py7zr
"""
import json
import math
import re
import shutil
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
import soundfile as sf

sys.path.insert(0, str(Path(__file__).parent))
import dsp  # noqa: E402
import plan  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "out" / "packs-src"
OUT = ROOT / "out" / "packs"
WORKERS = 3

RANK = {"pp": 0, "p": 1, "mp": 2, "m": 2, "mf": 3, "f": 4, "ff": 5}
NAMES = ["c", "cs", "d", "ds", "e", "f", "fs", "g", "gs", "a", "as", "b"]
# Where the soft recordings end and the loud ones begin, as keyboard strengths.
SPLIT = 80
# How loud the loud recordings of every pack are made, so that changing the instrument does not change the mix.
TARGET = {"long": -24.0, "short": -20.0, "pluck": -20.0}
# Notes that are played once are compared by their loudest 0.2 seconds.
WINDOW = 0.2


def key_name(key):
    return f"{NAMES[key % 12]}{key // 12 - 1}"


def name_parts(name):
    """(strength rank, take) as the file name tells them."""
    stem = re.sub(r"\.(wav|flac|aif+)$", "", name, flags=re.I)
    rank = 0.0
    m = re.search(r"_v[l]?(\d)(?=_|$)", stem)
    if m:
        rank = float(m.group(1))
    else:
        m = re.search(r"_(pp|p|mp|mf|m|f|ff)(?=_|$)", stem)
        if m:
            rank = float(RANK[m.group(1)])
    take = 1
    m = re.search(r"(?:rr|RR|var)(\d)", stem)
    if m:
        take = int(m.group(1))
    else:
        m = re.search(r"_(\d)$", stem)
        if m:
            take = int(m.group(1))
    return rank, take


def files_of(pack):
    """[(source index, source key, path on disk)]."""
    out = []
    for i, (key, folder, pattern) in enumerate(pack["src"]):
        rx = re.compile(pattern)
        if "archive" in plan.SOURCES[key]:
            found = sorted(p for p in (SRC / key).rglob("*") if p.suffix.lower() in (".flac", ".wav") and rx.search(p.name))
        else:
            found = sorted(p for p in (SRC / key / folder).glob("*") if p.suffix.lower() in (".flac", ".wav", ".aif", ".aiff") and rx.search(p.name))
        out += [(i, key, p) for p in found if p.name not in pack["drop"]]
    return out


def measure_region(kind, on, end, sr):
    """The stretch of a recording whose pitch counts."""
    length = end - on
    if kind == "long":
        return on + int(0.25 * sr), max(on + int(0.3 * sr), end - int(0.15 * sr))
    if kind == "pluck":
        return on + int(0.06 * sr), on + int(min(0.9 * sr, 0.6 * length))
    return on + int(0.03 * sr), on + int(max(0.06 * sr, min(0.5 * sr, 0.55 * length)))


def survey(job):
    """First pass over one source file: what note is it?"""
    kind, path = job
    try:
        x, sr = dsp.load(path)
        m = dsp.mono(x)
        if len(m) < 0.05 * sr or np.abs(m).max() < 1e-4:
            return dict(path=str(path), error="empty")
        on = dsp.onset(m, sr)
        end = dsp.tail(m, sr, on)
        lo, hi = measure_region(kind, on, end, sr)
        hi = max(hi, lo + 1024)
        named = dsp.note_in_name(path.name)
        key, unsure, how = dsp.pitch(m, sr, lo, min(hi, len(m)), named, most=5 if kind == "pluck" else 8)
        if key is None:
            return dict(path=str(path), error="no pitch")
        return dict(path=str(path), key=key, unsure=unsure, how=how, named=named[1] if named else None, seconds=(end - on) / sr)
    except Exception as e:  # one broken file must not stop the rest
        return dict(path=str(path), error=f"{type(e).__name__}: {e}")


def cut(job):
    """Second pass over a chosen file: trim, loop, measure. Returns the sound and what was found."""
    try:
        return cut_one(job)
    except Exception as e:  # one odd recording is left out, the pack is still made
        return None, dict(key=None, key1=None, key2=None, error=f"{type(e).__name__}: {e}")


def cut_one(job):
    pack, path, key_guess = job
    kind, sr = pack["kind"], pack["rate"]
    x, sr0 = dsp.load(path)
    if not pack["stereo"]:
        x = dsp.mono(x)[:, None]
    elif x.shape[1] == 1:
        x = np.repeat(x, 2, axis=1)
    x = dsp.resample(x, sr0, sr)
    m = dsp.mono(x)
    on = dsp.onset(m, sr)
    end = dsp.tail(m, sr, on)
    start = max(0, on - int(0.003 * sr))
    info_swell = False
    if pack.get("maxrise"):
        # A section that swells for a second cannot play a rhythm: begin where the swell is 30 dB under the note.
        at0, db0 = dsp.env_db(m, sr, 0.02, 0.005)
        full = int(np.argmax(db0 > db0.max() - 6.0))
        if (at0[full] - on) / sr > pack["maxrise"]:
            late = np.nonzero(db0[:full] < db0.max() - 30.0)[0]
            if len(late) and at0[late[-1]] > start:
                start = int(at0[late[-1]])
                info_swell = True
    info = dict(source=str(path.relative_to(SRC)).replace("\\", "/"), kind=kind, noise_db=dsp.noise_floor(m, sr))
    f0 = dsp.hz_of(key_guess)
    loop = None
    if kind == "long":
        at, db = dsp.env_db(m, sr, 0.03, 0.005)
        body = db[(at > on + 0.25 * sr) & (at < end)]
        steady = np.median(body) if len(body) else db.max()
        alive = at[(db > steady - 4.0) & (at > on)]
        s1 = int(alive[-1] - 0.08 * sr) if len(alive) else end
        s0 = max(on, start) + int(0.3 * sr)
        if s1 - s0 > 0.5 * sr:
            x = dsp.flatten(x, sr, s0, s1)
            m = dsp.mono(x)
            loop = dsp.find_loop(m, sr, f0, s0, s1, *pack["loop"])
        if loop is None and end - on > 0.7 * sr:
            # A short note: look closer to its beginning and accept a shorter loop.
            loop = dsp.find_loop(m, sr, f0, on + int(0.12 * sr), max(s1, on + int(0.6 * sr)), 0.3, pack["loop"][1])
    if loop is not None:
        y, fade, r = dsp.bake_loop(x, loop["a"], loop["b"], sr)
        y = y[start:]
        a, b = loop["a"] - start, loop["b"] - start
        info.update(loop=[a, b], loop_seconds=(b - a) / sr, loop_match=loop["match"], fade_seconds=fade / sr, fade_agree=r)
        level = dsp.loudness(y[a:b], sr)
    else:
        longest = pack["maxlen"] or (1.0 if kind == "short" else 3.5)
        stop = min(end, start + int(longest * sr))
        y = x[start:stop].copy()
        clipped = stop < end
        y = dsp.fade_out(y, int(min(0.35 * len(y), 0.9 * sr)) if clipped else int(0.02 * sr), 2.0 if clipped else 1.0)
        level = dsp.loudness(y, sr, WINDOW)
        if kind == "long":
            info["no_loop"] = True
    # How loud the very first 2 ms are against the loudest moment (a note that begins with a bang cannot be far
    # below), and how loud the loudest thing was that the trim took away before it (must be next to nothing).
    head = dsp.mono(y)
    _, head_env = dsp.env_db(head, sr, 0.004, 0.001)
    n2 = max(8, int(0.002 * sr))
    info["head_db"] = float(10 * np.log10(np.mean(head[:n2] ** 2) + 1e-14) - head_env.max())
    info["cut_seconds"] = start / sr
    info["swell_cut"] = info_swell
    if start > n2:
        _, gone = dsp.env_db(m[:start], sr, 0.004, 0.001)
        info["cut_db"] = float(gone.max() - head_env.max()) if len(gone) else None
    y = dsp.fade_in(y, int((0.02 if info_swell else 0.001) * sr))
    my = dsp.mono(y)
    lo, hi = dsp.pitch_region(my, sr, info.get("loop"))
    most = 5 if kind == "pluck" else 8
    key = dsp.track_harmonic(my, sr, lo, hi, f0, most)
    if key is not None and abs(key - key_guess) > 0.3:
        key = dsp.track_harmonic(my, sr, lo, hi, dsp.hz_of(key), most) or key
    key2 = dsp.track_period(my, sr, lo, hi, dsp.hz_of(key)) if key is not None else None
    # What is written down is the middle of the two measures: each is then at most 3 cents from it, or the
    # recording is left out.
    info.update(key=None if key is None or key2 is None else (key + key2) / 2, key1=key, key2=key2, level=level, frames=len(y), region=[int(lo), int(hi)])
    return y, info


def unfit(pack, f, info):
    """Why a cut recording cannot go into the pack, or None."""
    if "error" in info:
        return info["error"]
    if info["key"] is None or info["key2"] is None:
        return "no steady pitch"
    # A plucked string is not quite harmonic: its overtones sit a little above whole multiples, so the two measures
    # part by a few cents by nature. They may be 9 cents apart there (each 4.5 from what is written), 6 elsewhere.
    if abs(info["key1"] - info["key2"]) > (0.06 if pack["kind"] == "long" else 0.09):
        return f"two pitch measures {abs(info['key1'] - info['key2']) * 100:.0f} cents apart"
    if abs(info["key"] - f["key"]) > 0.7:
        return "another note after the cut than before"
    if pack["kind"] == "long" and info.get("no_loop"):
        return "no stretch that can repeat"
    return None


def choose(pack, found):
    """Which recordings make the pack: per strength, notes at least `step` keys apart, with their takes."""
    notes = {}
    for f in found:
        key = int(round(f["key"]))
        if (pack["low"] and key < pack["low"]) or (pack["high"] and key > pack["high"]):
            continue
        notes.setdefault(key, []).append(f)
    layers = {"loud": {}, "soft": {}}
    for key, group in notes.items():
        # Where two sources have the same note, the later one in the plan plays it (it is the smaller instrument).
        src = max(f["src"] for f in group)
        group = [f for f in group if f["src"] == src]
        ranks = sorted({f["rank"] for f in group})
        layers["loud"][key] = sorted((f for f in group if f["rank"] == ranks[-1]), key=lambda f: f["take"])[: pack["takes"]]
        if pack["layers"] == 2 and len(ranks) > 1:
            layers["soft"][key] = sorted((f for f in group if f["rank"] == ranks[0]), key=lambda f: f["take"])[: pack["takes"]]
    picked = []
    for layer, by_key in layers.items():
        keys = sorted(by_key)
        if not keys:
            continue
        kept = [keys[0]]
        for k in keys[1:]:
            if k - kept[-1] >= pack["step"]:
                kept.append(k)
        if kept[-1] != keys[-1]:
            if len(kept) > 1 and keys[-1] - kept[-2] < pack["step"] + 2:
                kept[-1] = keys[-1]
            else:
                kept.append(keys[-1])
        for k in kept:
            for n, f in enumerate(by_key[k]):
                picked.append(dict(f, layer=layer, take_no=n + 1, note=k))
    return picked


def build(pack, pool):
    files = files_of(pack)
    if not files:
        print(f"{pack['id']}: no source files; run fetch.py", flush=True)
        return None
    found, bad = [], []
    for (i, key, path), s in zip(files, pool.map(survey, [(pack["kind"], p) for _, _, p in files], chunksize=4)):
        if "error" in s:
            bad.append(s)
            continue
        rank, take = dsp_name(path.name)
        found.append(dict(s, src=i, source=key, rank=rank, take=take, file=path))
    # A note is kept only if two different ways of measuring its pitch agree; where they do not, the recording
    # is left out and another one (another take, a neighbouring note) is chosen in its place.
    cache, rejected = {}, []
    for _ in range(5):
        picked = choose(pack, found)
        todo = [f for f in picked if f["file"] not in cache]
        for f, got in zip(todo, pool.map(cut, [(pack, f["file"], f["key"]) for f in todo], chunksize=2)):
            cache[f["file"]] = got
        out = {f["file"]: unfit(pack, f, cache[f["file"]][1]) for f in picked}
        out = {k: v for k, v in out.items() if v}
        if not out:
            break
        rejected += [dict(file=k.name, why=v) for k, v in out.items()]
        found = [f for f in found if f["file"] not in out]
    picked = [f for f in picked if not unfit(pack, f, cache[f["file"]][1])]
    if not any(f["layer"] == "loud" for f in picked):
        print(f"{pack['id']}: nothing usable ({len(rejected)} recordings left out)", flush=True)
        return None
    done = [cache[f["file"]] for f in picked]
    # Loudness: inside a strength every note as loud as the others; the soft strength a few dB under the loud one.
    by_layer = {}
    for f, (_, info) in zip(picked, done):
        by_layer.setdefault(f["layer"], []).append(info["level"])
    loud_now = float(np.median(by_layer["loud"]))
    target = {"loud": TARGET[pack["kind"]]}
    if "soft" in by_layer:
        target["soft"] = target["loud"] - float(np.clip(loud_now - np.median(by_layer["soft"]), 3.0, 7.0))
    gains = [target[f["layer"]] - info["level"] for f, (_, info) in zip(picked, done)]
    peak = max(float(np.abs(y).max()) * 10 ** (g / 20) for (y, _), g in zip(done, gains))
    down = min(0.0, -1.0 - 20 * math.log10(peak))
    folder = OUT / pack["family"] / pack["id"]
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    zones, rows, size = [], [], 0
    many_layers = "soft" in by_layer
    for f, (y, info), g in zip(picked, done, gains):
        g += down
        y = y * 10 ** (g / 20)
        root = int(round(info["key"]))
        name = key_name(root) + (f"-{f['layer']}" if many_layers else "") + (f"-{f['take_no']}" if pack["takes"] > 1 else "") + ".flac"
        sf.write(str(folder / name), np.clip(y, -1.0, 1.0), pack["rate"], format="FLAC", subtype="PCM_16", compression_level=1.0)
        size += (folder / name).stat().st_size
        zone = dict(file=name, root=root, fine=round((info["key"] - root) * 100, 1))
        if many_layers:
            zone.update(velLow=1, velHigh=SPLIT) if f["layer"] == "soft" else zone.update(velLow=SPLIT + 1, velHigh=127)
        if "loop" in info:
            zone.update(loopStart=info["loop"][0], loopEnd=info["loop"][1])
        zones.append(zone)
        rows.append(dict(info, file=name, layer=f["layer"], take=f["take_no"], gain_db=round(g, 2), named=f["named"], first_how=f["how"], unsure=f["unsure"],
                         level_out=round(info["level"] + g, 2)))
    order = sorted(range(len(zones)), key=lambda i: (zones[i].get("velLow", 1), zones[i]["root"], zones[i]["file"]))
    zones, rows = [zones[i] for i in order], [rows[i] for i in order]
    sources = sorted({k for _, k, _ in files})
    src = [plan.SOURCES[k] for k in sources]
    credit = any(s["licence"].startswith("CC-BY") for s in src)
    info = dict(
        format=1, id=pack["id"], name=dict(es=pack["es"], en=pack["en"]), group=pack["group"], tags=pack["tags"],
        by="; ".join(s["by"] for s in src) + (". Cut, tuned, levelled and looped for VodkaDaw." if credit else ""),
        licence=" and ".join(sorted({s["licence"] for s in src})), source="; ".join(f"{s['title']}, {s['page']}" for s in src),
        params=pack["params"], zones=zones,
    )
    (folder / "pack.json").write_text(json.dumps(info, ensure_ascii=False, indent=1) + "\n", "utf-8")
    report = dict(id=pack["id"], family=pack["family"], kind=pack["kind"], rate=pack["rate"], stereo=pack["stereo"], bytes=size,
                  sources=sources, pack_gain_down=round(down, 2), surveyed=len(files), unreadable=bad, left_out=rejected,
                  name_differs=[dict(file=Path(f["path"]).name, named=f["named"], key=round(f["key"], 2), how=f["how"]) for f in found
                                if f["named"] is not None and abs(f["key"] - f["named"]) > 0.6],
                  zones=rows)
    (OUT / "_report").mkdir(exist_ok=True)
    (OUT / "_report" / f"{pack['id']}.json").write_text(json.dumps(report, indent=1, default=str), "utf-8")
    loops = sum(1 for r in rows if "loop" in r)
    print(f"{pack['id']:28s} {len(zones):3d} zones  {size / 1e6:5.2f} MB  loops {loops}  no-loop {sum(1 for r in rows if r.get('no_loop'))}"
          f"  names-wrong {len(report['name_differs'])}  left-out {len(rejected)}  bad {len(bad)}", flush=True)
    return report


def dsp_name(name):
    return name_parts(name)


def credits(reports):
    """CREDITS.md and the licence texts, beside the packs."""
    used = sorted({k for r in reports for k in r["sources"]})
    lic = OUT / "licences"
    lic.mkdir(exist_ok=True)
    for key in used:
        for name in plan.LICENCE_FILES.get(key, []):
            got = SRC / "_licences" / f"{key}.{name}.txt"
            if got.exists():
                shutil.copyfile(got, lic / f"{key}.{name}.txt")
        for p in (SRC / key).rglob("*"):
            if "archive" in plan.SOURCES[key] and p.is_file() and p.name.lower() in ("cc0.txt", "readme.txt", "license.txt"):
                shutil.copyfile(p, lic / f"{key}.{p.name}")
    lines = [
        "# Credits for the recorded instruments of VodkaDaw", "",
        "Every pack here was made from recordings that their makers gave to the public. This file names each source,",
        "its author, its licence, where it lies, and what was changed. The licence texts are in `licences/`.", "",
        "What was changed, for every recording: turned to one channel (the string sections stay in two), resampled to the",
        "pack's rate, the silence before the note cut, made as loud as its neighbours, cut short after a few seconds,",
        "and for held notes a stretch chosen that repeats (its end is faded into the sound before its beginning).",
        "The true pitch was measured and written into `pack.json`; the sound itself was not retuned. Stored as 16-bit FLAC.", "",
        "## Credit that must be shown", "",
        "The saxophones (soprano, alto, tenor, baritone) come from **MTG Solo Saxophones**, licence **CC BY 4.0**:",
        "recordings by the Music Technology Group of Universitat Pompeu Fabra (Freesound user MTG), trimmed, looped and",
        "mapped by kinwie, then changed for VodkaDaw as said above. This licence asks that the credit is given wherever",
        "the recordings are given on. It stands in each of these packs' `pack.json` (`by`, `licence`, `source`), which the",
        "program shows beside the sound; it must also stand in the program's list of licences (`docs/licences.md`) and",
        "in the notes of any release that carries the packs. Music made with the packs needs no credit.", "",
        "## Sources", "",
        "| Source | Author | Licence | Where | Note |", "|---|---|---|---|---|",
    ]
    for key in used:
        s = plan.SOURCES[key]
        lines.append(f"| {s['title']} | {s['by']} | {s['licence']} | {s['page']} | {s['note']} |")
    lines += ["", "## Packs", "", "| Pack | Folder | Made from | Licence | Recordings | Size |", "|---|---|---|---|---|---|"]
    names = {p["id"]: p for p in plan.PACKS}
    for r in sorted(reports, key=lambda r: (r["family"], r["id"])):
        p = names[r["id"]]
        src = ", ".join(plan.SOURCES[k]["title"] for k in r["sources"])
        lic_ = " and ".join(sorted({plan.SOURCES[k]["licence"] for k in r["sources"]}))
        lines.append(f"| {p['en']} / {p['es']} | `{r['family']}/{r['id']}` | {src} | {lic_} | {len(r['zones'])} | {r['bytes'] / 1e6:.1f} MB |")
    lines += ["", f"All packs together: {sum(r['bytes'] for r in reports) / 1e6:.1f} MB.", ""]
    (OUT / "CREDITS.md").write_text("\n".join(lines), "utf-8")
    presets(reports)
    recordings()


def presets(reports):
    """out/packs/presets.json: more ready-made sounds on the same recordings, as the files in `presets/` list them.
    Each pack already gives one sound of its own (`pack.<id>`); these are that sound played another way."""
    made = {r["id"] for r in reports}
    out = []
    for p in plan.PACKS:
        if p["id"] not in made:
            continue
        for ids, tail, en, es, knobs in plan.VARIANTS:
            if p["id"] in ids:
                out.append(dict(id=f"pack.{p['id']}.{tail}", kind="multi", name=dict(es=es.format(p["es"]), en=en.format(p["en"])),
                                tags=p["tags"] + [tail], group=p["group"], pack=p["id"], params=dict(p["params"], **knobs)))
    text = "[\n" + ",\n".join("  " + json.dumps(x, ensure_ascii=False) for x in out) + "\n]\n"
    (OUT / "presets.json").write_text(text, "utf-8")


def recordings():
    """docs/recordings.md: whose recordings the packs are made of and what their licences ask. Kept in the
    repository (the packs themselves are not); `tools/licences.mjs` puts it at the end of docs/licences.md."""
    used = sorted({k for p in plan.PACKS for k, _, _ in p["src"]})
    lines = [
        "## Recordings", "",
        "The recorded instruments (the packs that `tools/packs/build.py` makes) are cut from these recordings. The packs",
        "are not in the repository; who gives them on gives `CREDITS.md` and the folder `licences/` along, which the",
        "build writes beside them.", "",
        "- **CC0-1.0**: given to the public domain. Nothing is asked, also not when the packs are given on or sold.",
        "- **CC-BY-4.0** (the four saxophones): free to use, change and give on, also for money, if the credit goes",
        "  along: who made them, the licence, where they come from, and that they were changed. The program shows this",
        "  beside each of these sounds (from `pack.json`), and `CREDITS.md` says it in full. Music made with them needs",
        "  no credit.", "",
        "| Recordings | By | Licence | Where |", "|---|---|---|---|",
    ]
    for key in used:
        s = plan.SOURCES[key]
        lines.append(f"| {s['title']} | {s['by']} | {s['licence']} | {s['page']} |")
    lines += ["", "Not used, because their terms do not clearly allow giving the recordings on: the University of Iowa",
              "instrument samples, the Philharmonia samples, Sonatina, Virtual Playing Orchestra and FluidR3.", ""]
    (ROOT / "docs" / "recordings.md").write_text("\n".join(lines), "utf-8", newline="\n")


def main(ids):
    packs = [p for p in plan.PACKS if not ids or p["id"] in ids]
    OUT.mkdir(parents=True, exist_ok=True)
    with ProcessPoolExecutor(WORKERS) as pool:
        for p in packs:
            build(p, pool)
    reports = [json.loads(f.read_text("utf-8")) for f in sorted((OUT / "_report").glob("*.json")) if f.stem in {p["id"] for p in plan.PACKS}]
    credits(reports)
    print(f"all packs: {sum(r['bytes'] for r in reports) / 1e6:.1f} MB in {len(reports)} packs")


if __name__ == "__main__":
    main(set(sys.argv[1:]))
