"""Makes the packs of recorded instruments from the source recordings.

    python tools/packs/fetch.py                  once: fetches the sources (about 1.5 GB) into out/packs-src
    python tools/packs/build.py                  every pack of plan.py into out/packs/<family>/<id>/
    python tools/packs/build.py violin cello     only these
    python tools/packs/check.py                  measures the finished packs again and draws pictures

For every recording it finds the true pitch (file names are wrong in places), cuts the silence before the note
and begins slow notes later so that all speak at once, makes neighbouring notes equally loud, finds a stretch
that can repeat for held notes, and writes FLAC files with a `pack.json` that the instrument `multi` plays
(docs/packs.md). `CREDITS.md` names every source. The measures are those of the real player's own check
(`packcheck` in app/desk/examples), read the same way; `trims.py` sets each pack's level from that check.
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
RING = 6.0    # dB a take may ring more or less after its stroke than the pack's notes do before it is left out
BURST = 8.0   # dB the start of a held note may stand above the held part
STEP, TAKES = 3.0, 2.0  # dB: strokes of neighbouring keys, and of the takes of one key, as the player plays them
SHARP = 6.0   # dB a recording's stroke may stand above the usual of its pack before it is left out
ALONE = 1.0   # dB one recording may be turned down alone for its peak, before the whole pack comes down
# How loud the loud recordings of every pack are made, so that changing the instrument does not change the mix.
TARGET = {"long": -22.0, "short": -24.0, "pluck": -24.0}
PEAK = -5.0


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


# How long after the start of its file a note may take to reach a third of its top. A player who presses a key
# wants the note then: a recording that takes its time is begun later, with a short fade in.
LEAD = {"long": 0.035, "short": 0.012, "pluck": 0.012}


def held(y, loop, sr, seconds=8.0):
    """The note as it sounds when the key stays down: the loop played round until `seconds` are full."""
    a, b = loop
    turns = int(math.ceil((seconds * sr - b) / (b - a))) + 1
    return np.concatenate([y[:b]] + [y[a:b]] * max(1, turns))[: int(seconds * sr)]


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
    info = dict(source=str(path.relative_to(SRC)).replace("\\", "/"), kind=kind, noise_db=dsp.noise_floor(m, sr))
    # Where it speaks, and so where the file begins: just before the note, or, when the note takes its time,
    # LEAD before it reaches a third of its top.
    said = on + dsp.speaks(m[on:end])
    start = max(0, on - int(0.003 * sr), said - int(LEAD[kind] * sr))
    late = start > on + int(0.002 * sr)
    f0 = dsp.hz_of(key_guess)
    loop = None
    if kind == "long":
        at, db = dsp.env_db(m, sr, 0.03, 0.005)
        body = db[(at > on + 0.25 * sr) & (at < end)]
        steady = np.median(body) if len(body) else db.max()
        alive = at[(db > steady - 4.0) & (at > on)]
        s1 = int(alive[-1] - 0.08 * sr) if len(alive) else end
        s0 = said + int(0.3 * sr)
        gap = dsp.hole(m, sr, said + int(0.15 * sr), s1)
        if gap is not None:
            # The player's breath failed for a moment there. The note is used up to just before it.
            info["hole_at"], info["hole_db"] = round(gap[0] - start / sr, 3), round(gap[1], 1)
            s1 = int(gap[0] * sr - 0.1 * sr)
        if s1 - s0 > 0.5 * sr:
            # The loop is held at the level of the note's first half second, so a held note neither sinks nor grows.
            x = dsp.flatten(x, sr, s0, s1, ref_db=dsp.body_db(m, sr, said, 0.10, 0.40))
            m = dsp.mono(x)
            loop = dsp.find_loop(m, sr, f0, s0, s1, *pack["loop"])
        if loop is None and end - said > 0.7 * sr:
            # A short note: look closer to its beginning and accept a shorter loop.
            loop = dsp.find_loop(m, sr, f0, said + int(0.12 * sr), max(s1, said + int(0.6 * sr)), 0.3, pack["loop"][1])
    if loop is not None:
        y, fade, r = dsp.bake_loop(x, loop["a"], loop["b"], sr)
        # A loop is also not good enough when the note falls 8 dB or more somewhere inside it: it would do so at
        # every turn.
        poor = lambda d: dsp.dips_at_the_join(d) or d[1] > 8.0
        if poor(dsp.loop_dip(dsp.mono(y), sr, loop["a"], loop["b"])):
            # The best-looking stretch cancels itself where it is joined (airy high notes do). Other stretches of
            # the note are tried: its first half, its second half, its middle; shorter ones are allowed.
            span = s1 - s0
            for lo_, hi_ in ((s0, s0 + span // 2), (s0 + span // 2, s1), (s0 + span // 4, s1 - span // 4), (said + int(0.12 * sr), s0 + span // 3)):
                other = dsp.find_loop(m, sr, f0, lo_, hi_, 0.35, pack["loop"][1]) if hi_ - lo_ > 0.45 * sr else None
                if other is None:
                    continue
                y2, fade2, r2 = dsp.bake_loop(x, other["a"], other["b"], sr)
                if not poor(dsp.loop_dip(dsp.mono(y2), sr, other["a"], other["b"])):
                    loop, y, fade, r = other, y2, fade2, r2
                    info["loop_retried"] = True
                    break
        y = y[start:]
        a, b = loop["a"] - start, loop["b"] - start
        info.update(loop=[a, b], loop_seconds=(b - a) / sr, loop_match=loop["match"], fade_seconds=fade / sr, fade_agree=r)
    else:
        longest = pack["maxlen"] or (1.0 if kind == "short" else 3.5)
        stop = min(end, start + int(longest * sr))
        y = x[start:stop].copy()
        # A crack late in a note that is dying (a chair, a bow lifted) is cut away with what follows it.
        c, when = max(dsp.corner(dsp.mono(y), sr), dsp.corner(dsp.mono(y), sr, 0.6))
        if c > (1.8 if kind == "short" else 3.0) and when > max(0.3, 0.5 * len(y) / sr):
            y = y[: int((when - 0.03) * sr)]
            stop = start + len(y)
            info["tail_cut"] = round(when, 3)
        clipped = stop < end
        if clipped:
            y = dsp.fade_out(y, int(min(0.35 * len(y), 0.9 * sr)), 2.0)
        else:
            # A recording that ends while it still sounds (the source stops, or was cut there) must not stop like
            # a door: the louder its end still is, the longer it is faded.
            my_ = dsp.mono(y)
            last = float(np.sqrt(np.mean(my_[-int(0.03 * sr):] ** 2)) / (np.abs(my_).max() + 1e-12))
            info["end_db"] = round(20 * math.log10(last + 1e-9), 1)
            n = int(0.02 * sr) if last < 0.006 else int(0.06 * sr) if last < 0.1 else int(min(0.35 * len(y), 0.4 * sr))
            y = dsp.fade_out(y, n, 1.0 if last < 0.006 else 2.0)
        if kind == "long":
            info["no_loop"] = True
    # How loud the very first 2 ms are against the loudest moment (a note that begins with a bang cannot be far
    # below), and how loud the loudest thing was that the trim took away before it.
    head = dsp.mono(y)
    _, head_env = dsp.env_db(head, sr, 0.004, 0.001)
    n2 = max(8, int(0.002 * sr))
    info["head_db"] = float(10 * np.log10(np.mean(head[:n2] ** 2) + 1e-14) - head_env.max())
    info["cut_seconds"] = start / sr
    info["swell_cut"] = bool(late)
    if start > n2:
        _, gone = dsp.env_db(m[:start], sr, 0.004, 0.001)
        info["cut_db"] = float(gone.max() - head_env.max()) if len(gone) else None
    if late:
        # Begun inside the note's rise: it comes in from nothing along a smooth curve, so nothing clicks.
        n = int(0.7 * LEAD[kind] * sr)
        y[:n] *= (0.5 - 0.5 * np.cos(np.pi * np.arange(n) / n))[:, None]
    else:
        y = dsp.fade_in(y, int(0.001 * sr))
    return finish(pack, y, info, (a, b) if loop is not None else None, key_guess)


def finish(pack, y, info, loop, key_guess):
    """Measures a cut recording: where it speaks, its pitch, its level, its clicks."""
    kind, sr = pack["kind"], pack["rate"]
    f0 = dsp.hz_of(key_guess)
    a, b = loop if loop is not None else (0, 0)
    my = dsp.mono(y)
    spoke = dsp.speaks(my)
    if loop is not None and pack.get("soften"):
        # A held note that opens far louder than it goes on (a tremolo's first stroke) is turned down for its
        # first 80 ms, back to full over the next 80, so that it opens at most `soften` dB above the held part.
        burst = dsp.stroke_db(my[: spoke + int(0.5 * sr)], sr) - dsp.loudness(my[a:b], sr)
        if burst > pack["soften"]:
            n1, n2 = spoke + int(0.08 * sr), spoke + int(0.16 * sr)
            g = 10 ** (-(burst - pack["soften"]) / 20)
            y = y.copy()
            y[:n1] *= g
            y[n1:n2] *= np.linspace(g, 1.0, n2 - n1)[:, None]
            info["softened_db"] = round(burst - pack["soften"], 1)
            my = dsp.mono(y)
            spoke = dsp.speaks(my)
    info["speaks_ms"] = spoke / sr * 1000
    # The pitch a listener goes by is that of the first half second; the player's check reads it there too.
    lo, hi = spoke + int(0.08 * sr), min(len(my) - int(0.01 * sr), spoke + int(0.45 * sr))
    if hi - lo < 0.1 * sr:
        lo, hi = dsp.pitch_region(my, sr)
    most = 5 if kind == "pluck" else 8
    key = dsp.track_harmonic(my, sr, lo, hi, f0, most)
    if key is not None and abs(key - key_guess) > 0.3:
        key = dsp.track_harmonic(my, sr, lo, hi, dsp.hz_of(key), most) or key
    key2 = dsp.track_period(my, sr, lo, hi, dsp.hz_of(key)) if key is not None else None
    # What is written down is the middle of the two measures: each is then at most 3 cents from it, or the
    # recording is left out.
    stored = None if key is None or key2 is None else (key + key2) / 2
    if stored is not None and loop is None and not info.get("bend_cut"):
        # A note played once that leaves its pitch as it dies (reeds and brass end sharp or flat as the breath
        # stops). 30 dB down nobody hears which pitch it has. At least 10 dB down and a tenth of a second in, the
        # part that is off is faded away and the rest measured again. Louder or earlier than that, it is not used.
        bend = dsp.bends_at(my, sr, spoke + int(0.05 * sr), dsp.hz_of(stored))
        if bend is not None:
            still = np.abs(my[bend: bend + int(0.04 * sr)]).max() / (np.abs(my).max() + 1e-12)
            if still >= 0.32 or (still >= 0.03 and bend < spoke + int(0.10 * sr)):
                info["bends_loud"] = round(bend / sr, 3)
            elif still >= 0.03:
                return finish(pack, dsp.fade_out(y[: bend + int(0.02 * sr)].copy(), int(0.06 * sr)), dict(info, bend_cut=round(bend / sr, 3)), None, key_guess)
    info.update(key=stored, key1=key, key2=key2, frames=len(y), region=[int(lo), int(hi)])
    if stored is not None:
        info["player_cents"] = dsp.player_worst(my, sr, spoke, dsp.hz_of(stored))
        if loop is not None:
            # The loop goes on sounding after that half second: it must be the same note, not one that drifted.
            k = dsp.track_period(my, sr, a, b, dsp.hz_of(stored))
            info["loop_cents"] = None if k is None else (k - stored) * 100
            info["corner"], info["corner_at"] = dsp.corner(held(my, (a, b), sr), sr)
            info["loop_dip"] = list(dsp.loop_dip(my, sr, a, b))
            info["hole"] = dsp.hole(my, sr, spoke + int(0.15 * sr), b)
            # A burst at the start far above the held note: the key is struck, not bowed or blown.
            info["burst_db"] = dsp.stroke_db(my[: spoke + int(0.5 * sr)], sr) - dsp.loudness(my[a:b], sr)
        else:
            info["corner"], info["corner_at"] = max(dsp.corner(my, sr), dsp.corner(my, sr, 0.6))
    info["level_head"] = dsp.body_db(my, sr, spoke, 0.0, 0.12)
    info["level_body"] = dsp.body_db(my, sr, spoke, 0.12, 0.40)
    # Held notes are made equally loud by what follows the start (0.12 to 0.4 s). Short and plucked notes by their
    # stroke, the loudest 75 ms as the ear weighs them: what follows it differs from note to note by nature, and
    # levelling by it made the strokes themselves uneven by up to 7 dB.
    info["level_whole"] = dsp.body_db(my, sr, spoke, 0.0, 0.40)
    info["level_stroke"] = dsp.stroke_db(y, sr)
    info["level"] = info["level_stroke"] if pack["bodyweight"] == "stroke" else info["level_body"]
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
    if info.get("player_cents") is not None and abs(info["player_cents"]) > 15.0:
        return f"its first half second bends: the player reads it {info['player_cents']:+.0f} cents off"
    if info.get("loop_cents") is not None and abs(info["loop_cents"]) > 12.0:
        return f"the held part drifts {info['loop_cents']:+.0f} cents from the start of the note"
    if info.get("bends_loud") is not None:
        return f"leaves its pitch at {info['bends_loud']:.2f} s while still loud"
    if info.get("corner", 0.0) > 3.5:
        return f"a click at {info['corner_at']:.2f} s ({info['corner']:.0f} times its surroundings)"
    if info.get("hole"):
        return f"a hole at {info['hole'][0]:.2f} s ({info['hole'][1]:.0f} dB down)"
    if "loop_dip" in info and dsp.dips_at_the_join(info["loop_dip"]):
        return f"held, its level dips {info['loop_dip'][0]:.0f} dB at every turn of the loop"
    if "loop_dip" in info and info["loop_dip"][2] > (9.0 if "tremolo" in pack["id"] else 6.0):
        return f"held, its level swells {info['loop_dip'][2]:.0f} dB in the loop"
    if info.get("burst_db", 0.0) > BURST + (1.5 if "tremolo" in pack["id"] else 0.0):
        return f"starts with a burst {info['burst_db']:.0f} dB above the held note"
    if pack["kind"] != "long" and info.get("bend_cut") and info["frames"] / pack["rate"] < 0.3:
        return f"only {info['frames'] / pack['rate']:.2f} s are left once its bent end is cut"
    if info.get("speaks_ms", 0.0) > LEAD[pack["kind"]] * 1000 + 15:
        return f"speaks only after {info['speaks_ms']:.0f} ms"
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
    every = sorted({f["rank"] for group in notes.values() for f in group})
    for key, group in notes.items():
        # Where two sources have the same note, the later one in the plan plays it (it is the smaller instrument).
        src = max(f["src"] for f in group)
        group = [f for f in group if f["src"] == src]
        ranks = sorted({f["rank"] for f in group})
        if pack["layers"] == 2 and len(every) > 1 and ranks == [every[0]]:
            # Only the softest playing of this note is left (its louder ones were left out): it stays soft. As the
            # loud strength it would be another colour among its neighbours.
            layers["soft"][key] = sorted(group, key=lambda f: f["take"])[: pack["takes"]]
            continue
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
    if pack["bodyweight"] == "stroke":
        # Of two takes of one note, one that rings much longer or shorter than the pack's notes do is left out:
        # played in turn with the other it would sound like another instrument.
        ring = {f["file"]: cache[f["file"]][1]["level_body"] - cache[f["file"]][1]["level_stroke"] for f in picked}
        for layer in {f["layer"] for f in picked}:
            mid = float(np.median([ring[f["file"]] for f in picked if f["layer"] == layer]))
            odd = [f for f in picked if f["layer"] == layer and abs(ring[f["file"]] - mid) > RING]
            for f in sorted(odd, key=lambda f: -abs(ring[f["file"]] - mid)):
                root = round(cache[f["file"]][1]["key"])
                if any(g is not f and g["layer"] == layer and round(cache[g["file"]][1]["key"]) == root for g in picked):
                    picked = [g for g in picked if g is not f]
                    rejected.append(dict(file=Path(f["file"]).name, why=f"rings {ring[f['file']] - mid:+.0f} dB against the pack's other notes; its other take is used"))
    # One recording whose stroke stands far above the others' (often the highest note, which hardly rings: made
    # as loud as the rest after the stroke, its stroke towers) would hold the whole pack down by as much. Where a
    # recording of the same strength lies within 4 keys, it is left out, and its neighbour is played instead.
    for _ in range(max(1, len(picked) // 6)):
        over = {}
        for layer in {f["layer"] for f in picked}:
            part = [f for f in picked if f["layer"] == layer]
            crest = {f["file"]: 20 * math.log10(float(np.abs(cache[f["file"]][0]).max()) + 1e-12) - cache[f["file"]][1]["level"] for f in part}
            usual = float(np.percentile(list(crest.values()), 75))
            for f in part:
                root = cache[f["file"]][1]["key"]
                near = any(g["layer"] == layer and 0.5 < abs(cache[g["file"]][1]["key"] - root) <= 4.5 for g in part)
                if crest[f["file"]] - usual > SHARP and near:
                    over[f["file"]] = crest[f["file"]] - usual
        if not over:
            break
        worst = max(over, key=over.get)
        picked = [f for f in picked if f["file"] != worst]
        rejected.append(dict(file=Path(worst).name, why=f"its stroke stands {over[worst]:.0f} dB above the others'; it would hold the whole pack down"))
    if not any(f["layer"] == "loud" for f in picked):
        print(f"{pack['id']}: nothing usable ({len(rejected)} recordings left out)", flush=True)
        return None
    done = [cache[f["file"]] for f in picked]
    # Loudness: inside a strength every note as loud as the others; the soft strength a few dB under the loud one.
    by_layer = {}
    for f, (_, info) in zip(picked, done):
        by_layer.setdefault(f["layer"], []).append(info["level"])
    loud_now = float(np.median(by_layer["loud"]))
    target = {"loud": TARGET[pack["kind"]] + pack.get("trim", 0.0)}
    if "soft" in by_layer:
        target["soft"] = target["loud"] - float(np.clip(loud_now - np.median(by_layer["soft"]), 3.0, 7.0))
    gains = [target[f["layer"]] - info["level"] for f, (_, info) in zip(picked, done)]
    # No recording peaks above -5 dBFS: with the fader where a new channel has it, a single note then stays
    # under the room the mixer keeps for it. The whole pack comes down for that, so that neighbours stay equal;
    # one recording with a sharper stroke than the rest may come down 2 dB alone.
    peaks = [20 * math.log10(float(np.abs(y).max()) + 1e-12) + g for (y, _), g in zip(done, gains)]
    down = min(0.0, PEAK + ALONE - max(peaks))
    gains = [g - float(np.clip(pk + down - PEAK, 0.0, ALONE)) for g, pk in zip(gains, peaks)]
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
        # A little noise of the size of the smallest step (dither): without it a note that fades to nothing ends
        # in steps of that size, which read, and can sound, like faint ticks.
        rng = np.random.default_rng(sum(name.encode()) + root)
        y = y + (rng.random(y.shape) - rng.random(y.shape)) / 32768.0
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
    lent = []
    if many_layers:
        # A strength with no recording within 3 keys of a note borrows the other strength's recording of that
        # note, turned down or up by the difference between the two. Without it the player would stretch a
        # recording from far away over the gap: a short note played two octaves up is over at once.
        apart = target["loud"] - target["soft"]
        ranges = dict(soft=(1, SPLIT), loud=(SPLIT + 1, 127))
        have = {layer: sorted({z["root"] for z, r in zip(zones, rows) if r["layer"] == layer}) for layer in ranges}
        for z, r in list(zip(zones, rows)):
            other = "soft" if r["layer"] == "loud" else "loud"
            if min(abs(z["root"] - k) for k in have[other]) > 3:
                lo, hi = ranges[other]
                zones.append(dict(z, velLow=lo, velHigh=hi, gainDb=round(-apart if other == "soft" else min(apart, 4.0), 1)))
                rows.append(dict(r, layer=other, lent_from=r["layer"]))
                lent.append(z["file"])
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
    strokes, shipped = None, True
    if pack["bodyweight"] == "stroke":
        # The strokes as the player plays them, key by key, at a soft and a hard touch, each take: without and
        # with the neighbouring recording mixed in ("blend"). The pack gets the blend that leaves neighbours more
        # equal. If neither brings them within STEP dB, and the takes of one key within TAKES dB, it is not shipped.
        played = dsp.Played(folder)
        tried = {}
        for blend in (0.0, 0.5):
            per = [dsp.stroke_steps(played.strokes(v, blend)) for v in (57, 121)]
            tried[blend] = dict(step=round(max(x[0] for x in per), 2), at=max(per, key=lambda x: x[0])[1],
                                takes=round(max(x[2] for x in per), 2), takes_at=max(per, key=lambda x: x[2])[3])
        ok = lambda t: t["step"] <= STEP and t["takes"] <= TAKES
        if not ok(tried[0.0]) and not ok(tried[0.5]):
            # Recordings equal on their own key can still part where one hands over to the next: played some keys
            # up a stroke is brighter and louder to the ear, played down duller. Each recorded key is then turned
            # down by up to 1.5 dB (in pack.json, the files stay) so that the hand-overs come closer.
            for lo_v, strength in ((1, 57), (SPLIT + 1, 121)) if many_layers else ((None, 121),):
                mine = [z for z in info["zones"] if lo_v is None or z.get("velLow") == lo_v]
                roots = sorted({z["root"] for z in mine})
                st = played.strokes(strength, 0.0)
                off = {roots[0]: 0.0}
                for r1, r2 in zip(roots, roots[1:]):
                    edge = max(k for k in range(r1, r2 + 1) if abs(k - r1) <= abs(k - r2))
                    jump = float(np.mean(st[edge + 1])) - float(np.mean(st[edge])) if edge + 1 in st else 0.0
                    off[r2] = float(np.clip(off[r1] - jump, -1.5, 1.5))
                top = max(off.values())
                for z in mine:
                    if off[z["root"]] - top < -0.05:
                        z["gainDb"] = round(z.get("gainDb", 0.0) + off[z["root"]] - top, 2)
            (folder / "pack.json").write_text(json.dumps(info, ensure_ascii=False, indent=1) + "\n", "utf-8")
            played = dsp.Played(folder)
            for blend in (0.0, 0.5):
                per = [dsp.stroke_steps(played.strokes(v, blend)) for v in (57, 121)]
                tried[blend] = dict(step=round(max(x[0] for x in per), 2), at=max(per, key=lambda x: x[0])[1],
                                    takes=round(max(x[2] for x in per), 2), takes_at=max(per, key=lambda x: x[2])[3], evened=True)
        blend = 0.5 if (ok(tried[0.5]) and not ok(tried[0.0])) or (ok(tried[0.5]) == ok(tried[0.0]) and tried[0.5]["step"] < tried[0.0]["step"] - 0.3) else 0.0
        strokes = dict(blend=blend, **tried[blend], other=tried[0.5 if blend == 0.0 else 0.0])
        info["params"] = dict(info["params"], blend=blend)
        (folder / "pack.json").write_text(json.dumps(info, ensure_ascii=False, indent=1) + "\n", "utf-8")
        shipped = ok(tried[blend])
        if not shipped:
            shutil.rmtree(folder)
    report = dict(id=pack["id"], family=pack["family"], kind=pack["kind"], rate=pack["rate"], stereo=pack["stereo"], bytes=size,
                  sources=sources, pack_gain_down=round(down, 2), lent=lent, strokes=strokes, shipped=shipped, params=info["params"], surveyed=len(files), unreadable=bad, left_out=rejected,
                  name_differs=[dict(file=Path(f["path"]).name, named=f["named"], key=round(f["key"], 2), how=f["how"]) for f in found
                                if f["named"] is not None and abs(f["key"] - f["named"]) > 0.6],
                  zones=rows)
    (OUT / "_report").mkdir(exist_ok=True)
    (OUT / "_report" / f"{pack['id']}.json").write_text(json.dumps(report, indent=1, default=str), "utf-8")
    loops = sum(1 for r in rows if "loop" in r)
    print(f"{pack['id']:28s} {len(zones):3d} zones  {size / 1e6:5.2f} MB  loops {loops}  no-loop {sum(1 for r in rows if r.get('no_loop'))}"
          f"  names-wrong {len(report['name_differs'])}  left-out {len(rejected)}  bad {len(bad)}"
          + (f"  strokes: step {strokes['step']} takes {strokes['takes']} blend {strokes['blend']}" if strokes else "")
          + ("" if shipped else "  NOT SHIPPED: strokes too uneven"), flush=True)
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
        "pack's rate, the silence before the note cut, and a note that takes its time begun later with a short fade in,",
        "so that every note speaks at once. Made as loud as its neighbours, cut short after a few seconds, and for held",
        "notes a stretch chosen that repeats (held at one level, its end faded into the sound before its beginning).",
        "The true pitch was measured and written into `pack.json`; the sound itself was not retuned. Stored as 16-bit",
        "FLAC with dither. Recordings that bend off their pitch, crack or click were left out.", "",
        "## Credit that must be shown", "",
        "The saxophones (soprano, alto, tenor, baritone) come from **MTG Solo Saxophones**, licence **CC BY 4.0**:",
        "recordings by the Music Technology Group of Universitat Pompeu Fabra (Freesound user MTG), trimmed, looped and",
        "mapped by kinwie, then changed for VodkaDaw as said above. This licence asks that the credit is given wherever",
        "the recordings are given on. It stands in each of these packs' `pack.json` (`by`, `licence`, `source`), which the",
        "program shows beside the sound; it must also stand in the program's list of licences (`docs/licences.md`) and",
        "in the notes of any release that carries the packs. Music made with the packs needs no credit.", "",
        "## Thanks", "",
        "The cello packs are the playing of **Kamila Borowiak**, recorded for the Karoryfer x bigcat cello library",
        "and given to the public domain by its makers. Thank you.", "",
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
    made = {r["id"]: r for r in reports}
    out = []
    for p in plan.PACKS:
        if p["id"] not in made:
            continue
        for ids, tail, en, es, knobs in plan.VARIANTS:
            if p["id"] in ids:
                out.append(dict(id=f"pack.{p['id']}.{tail}", kind="multi", name=dict(es=plan.es_variant(tail, p["es"], p["id"]), en=en.format(p["en"])),
                                tags=p["tags"] + [tail], group=p["group"], pack=p["id"],
                                params=dict(made[p["id"]].get("params", p["params"]), **knobs, **plan.VARIANT_EXTRA.get((p["id"], tail), {}))))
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
    for r in reports:
        if not r.get("shipped", True):
            print(f"left out: {r['id']} (strokes: step {r['strokes']['step']} dB, takes {r['strokes']['takes']} dB)")
    reports = [r for r in reports if r.get("shipped", True)]
    credits(reports)
    print(f"all packs: {sum(r['bytes'] for r in reports) / 1e6:.1f} MB in {len(reports)} packs")


if __name__ == "__main__":
    main(set(sys.argv[1:]))
