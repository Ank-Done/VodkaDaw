"""Measures the finished packs again, from the files as the program will read them, and draws pictures.

    python tools/packs/check.py              every pack in out/packs
    python tools/packs/check.py violin       only these

Nobody listens to the packs while they are made, so this is the listening. It reads only `pack.json` and the
FLAC files (and, for two numbers that cannot be seen in the result, the build's notes):
  pitch     the pitch of every note, found a second way (how long many periods take), against what pack.json
            says. More than 5 cents apart fails.
  loop      the loop is played three times; a click at the seam shows as a burst of high frequencies there, a
            beating level as a change of loudness along the loop.
  loudness  held notes: the step between neighbouring keys in the scale as the player plays it, 0.12 to 0.4 s
            after the note starts (3 dB). Short and plucked notes: their stroke (the loudest 75 ms, as the ear
            weighs them), every key at both strengths and every take, played as the player does with the pack's
            blend: neighbours within 3 dB, the takes of one key within 2 dB.
  holes     a held recording must have no stretch of 30 ms or more that lies over 12 dB under the level around
            it, before or in its loop: a note held through it stumbles once.
  loops     the level of each held note over 8 seconds: a dip over 4 dB where the loop is joined, clearly deeper
            than the note dips elsewhere (a vibrato dips everywhere), fails; so does a swell over 6 dB.
  attack    nothing loud may have been trimmed away before the note, and the note must speak at once.
  player    what the real player's check reads (packcheck.rs), read here the same way from the files: the time
            until a note reaches a third of its top (30 ms, held notes 60), the pitch of its first half second
            (20 cents; the worst of five readings a few ms apart, since a bending start reads differently each
            time), whether the held part drifts from that pitch, and the sharpest corner of the note held for
            eight seconds (a click reads above 4). The first build passed the older checks and failed these in
            the player: they measured the loop, not the first half second.
  noise     how far the hiss lies below the note: between the harmonics of the held part, and in the quietest
            moment of the source recording.
Writes out/packs/_check/<id>.png, out/packs/_check/summary.json and prints one line per pack.
"""
import json
import math
import os
import sys
from pathlib import Path

import numpy as np
import scipy.signal as sg

sys.path.insert(0, str(Path(__file__).parent))
import dsp  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
# The packs to check: the build's own, or another folder of packs named in PACKS_DIR (the one that is shipped).
OUT = Path(os.environ["PACKS_DIR"]) if os.environ.get("PACKS_DIR") else ROOT / "out" / "packs"
CHECK = OUT / "_check"


def looped(m, a, b, times=3):
    return np.concatenate([m[:b]] + [m[a:b]] * (times - 1))


def seam_click(m, sr, a, b, f0):
    """How much louder the highs are at the loop's seam than anywhere else in the loop (1 = no louder)."""
    y = looped(m, a, b, 2)
    cut = min(0.45 * sr, max(4000.0, 12 * f0))
    hp = sg.sosfiltfilt(sg.butter(4, cut, "high", fs=sr, output="sos"), y)
    w = max(16, int(0.002 * sr))
    power = np.convolve(hp * hp, np.ones(w) / w, "same")
    seam = power[b - w: b + w].max()
    inside = power[a + w: b - 2 * w]
    return float(math.sqrt(seam / (np.percentile(inside, 99.5) + 1e-16)))


def loop_level(m, sr, a, b):
    """(largest swing of the level along the loop in dB, the dip or bump where the end was faded into the start)."""
    at, db = dsp.env_db(looped(m, a, b, 2), sr, 0.12, 0.01)
    inside = db[(at > a + 0.06 * sr) & (at < 2 * b - a - 0.06 * sr)]
    if len(inside) < 4:
        return 0.0, 0.0
    near = db[(at > b - 0.25 * sr) & (at < b + 0.05 * sr)]
    return float(inside.max() - inside.min()), float(np.median(near) - np.median(inside)) if len(near) else 0.0


def harmonic_to_noise(m, sr, lo, hi, f0):
    """dB between the power on the harmonics and the power between them, in the held part."""
    n = 8192
    while n < 12 * sr / f0:
        n *= 2
    seg = m[lo: lo + n] if hi - lo >= n else m[lo:hi]
    if len(seg) < 2048:
        return None
    spec = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 2 * n)) ** 2
    hz = sr / (2 * n)
    top = min(0.45 * sr, 20 * f0, 12000)
    k = np.arange(len(spec)) * hz
    part = (k / f0) % 1.0
    on = ((part < 0.12) | (part > 0.88)) & (k > 0.5 * f0) & (k < top)
    off = (part > 0.3) & (part < 0.7) & (k > 0.5 * f0) & (k < top)
    if not on.any() or not off.any():
        return None
    return float(10 * math.log10(spec[on].mean() / (spec[off].mean() + 1e-20)))


def check_pack(folder):
    info = json.loads((folder / "pack.json").read_text("utf-8"))
    notes = {}
    report = OUT / "_report" / f"{info['id']}.json"
    if report.exists():
        notes = {z["file"]: z for z in json.loads(report.read_text("utf-8"))["zones"]}
    rows, sounds = [], {}
    for z in info["zones"]:
        x, sr = dsp.load(folder / z["file"])
        m = dsp.mono(x)
        claimed = z["root"] + z.get("fine", 0.0) / 100.0
        f0 = dsp.hz_of(claimed)
        row = dict(file=z["file"], root=z["root"], fine=z.get("fine", 0.0), layer="soft" if z.get("velHigh", 127) < 127 else "loud",
                   seconds=len(m) / sr, peak_db=float(20 * np.log10(np.abs(x).max() + 1e-12)))
        if "loopStart" in z:
            a, b = z["loopStart"], z["loopEnd"]
            lo, hi = a, b
            row["loop_seconds"] = (b - a) / sr
            row["seam"] = seam_click(m, sr, a, b, f0)
            row["swing_db"], row["fade_db"] = loop_level(m, sr, a, b)
            row["power_db"] = float(10 * np.log10(np.mean(m[a:b] ** 2) + 1e-14))
            row["hnr_db"] = harmonic_to_noise(m, sr, a, b, f0)
        else:
            lo, hi = dsp.pitch_region(m, sr)
            n = int(0.2 * sr)
            sq = np.concatenate([[0.0], np.cumsum(m * m)])
            row["power_db"] = float(10 * np.log10(((sq[n:] - sq[:-n]) / n).max() + 1e-14)) if len(m) > n else float(10 * np.log10(np.mean(m * m) + 1e-14))
            row["hnr_db"] = harmonic_to_noise(m, sr, lo, hi, f0)
            row["tail_db"] = float(10 * np.log10(np.mean(m[-int(0.005 * sr):] ** 2) + 1e-14) - 10 * np.log10(np.mean(m * m) + 1e-14))
        row["rise_s"] = dsp.rise_time(m, sr)
        # What the real player's check (app/desk/examples/packcheck.rs) reads, read here the same way, so that a
        # pack that passes here passes there: when the note speaks, its pitch in the first half second, the
        # level of that stretch, and the sharpest corner of the note held for eight seconds.
        spoke = dsp.speaks(m)
        row["speaks_ms"] = spoke / sr * 1000
        row["player_cents"] = dsp.player_worst(m, sr, spoke, f0)
        row["body_db"] = dsp.body_db(m, sr, spoke) + z.get("gainDb", 0.0)
        row["head_level_db"] = dsp.body_db(m, sr, spoke, 0.0, 0.12) + z.get("gainDb", 0.0)
        if "loopStart" in z:
            turns = int(math.ceil((8.0 * sr - b) / (b - a))) + 1
            row["corner"], row["corner_at"] = dsp.corner(np.concatenate([m[:b]] + [m[a:b]] * turns)[: 8 * sr], sr)
            # The level of the note held for eight seconds: a loop that cancels itself where it is joined dips
            # at every turn, which no look at the seam's highs shows.
            row["loop_dip"] = list(dsp.loop_dip(m, sr, a, b))
            # A hole the note passes through once, before or in the loop.
            row["hole"] = dsp.hole(m, sr, spoke + int(0.15 * sr), b)
            row["burst_db"] = dsp.stroke_db(m[: spoke + int(0.5 * sr)], sr) - dsp.loudness(m[a:b], sr)
            k = dsp.track_period(m, sr, a, b, f0)
            row["loop_cents"] = None if k is None else float((k - claimed) * 100)
            lo, hi = spoke + int(0.08 * sr), spoke + int(0.45 * sr)
        else:
            row["corner"], row["corner_at"] = max(dsp.corner(m, sr), dsp.corner(m, sr, 0.6))
            if min(len(m) - int(0.01 * sr), spoke + int(0.45 * sr)) - (spoke + int(0.08 * sr)) >= 0.1 * sr:
                lo, hi = spoke + int(0.08 * sr), min(len(m) - int(0.01 * sr), spoke + int(0.45 * sr))
        second = dsp.track_period(m, sr, lo, hi, f0)
        row["pitch_cents"] = None if second is None else float((second - claimed) * 100)
        # The build's notes hold what cannot be read off the result: how the note began before the fade, and the
        # hiss of the source.
        note = notes.get(z["file"], {})
        row["head_db"] = note.get("head_db")
        row["cut_db"] = note.get("cut_db")
        row["swell_cut"] = note.get("swell_cut")
        row["source_noise_db"] = note.get("noise_db")
        row["gain_db"] = note.get("gain_db")
        rows.append(row)
        sounds[z["file"]] = (m, sr, z)
    for layer in ("loud", "soft"):
        part = sorted((r for r in rows if r["layer"] == layer), key=lambda r: (r["root"], r["file"]))
        by_root = {}
        for r in part:
            by_root.setdefault(r["root"], []).append(r)
        roots = sorted(by_root)
        for i, root in enumerate(roots):
            for r in by_root[root]:
                if i:
                    prev = by_root[roots[i - 1]]
                    r["step_db"] = float(r["body_db"] - np.mean([p["body_db"] for p in prev]))
                    r["step_power_db"] = float(r["head_level_db"] - np.mean([p["head_level_db"] for p in prev]))
    # The scale as the player plays it, for a soft and a hard touch (the two its own check uses).
    info["_held"] = any("loopStart" in z for z in info["zones"])
    if info["_held"]:
        info["_played"] = {v: dsp.as_played(folder, v) for v in (57, 121)}
    else:
        # Short and plucked notes are judged by their stroke, as the player plays it with the pack's own blend:
        # every key, both strengths, every take.
        played = dsp.Played(folder)
        info["_strokes"] = {v: played.strokes(v, info.get("params", {}).get("blend", 0.5)) for v in (57, 121)}
    return info, rows, sounds


def judge(info, rows):
    """What fails and what is only weak, as text lines."""
    fails, weak = [], []
    tremolo = "tremolo" in info["id"]
    for strength, strokes in info.get("_strokes", {}).items():
        step, at, spread, where = dsp.stroke_steps(strokes)
        if step > 3.0:
            fails.append(f"{info['id']}: the stroke of key {at[1]} is {step:.1f} dB from that of key {at[0]} (take {at[2] + 1}, touch {strength})")
        if spread > 2.0:
            fails.append(f"{info['id']}: the takes of key {where} are {spread:.1f} dB apart in their stroke (touch {strength})")
    for strength, played in info.get("_played", {}).items():
        for (k1, f1, d1), (k2, f2, d2) in zip(played, played[1:]):
            if abs(d2 - d1) > 3.0:
                fails.append(f"{info['id']}: as played, key {k2} ({f2}) is {d2 - d1:+.1f} dB after the stroke against key {k1} ({f1}), touch {strength}")
    for r in rows:
        name = f"{info['id']}/{r['file']}"
        c = r["pitch_cents"]
        if c is None:
            weak.append(f"{name}: too short for the second pitch measure")
        elif abs(c) > 5.0:
            fails.append(f"{name}: pitch {c:+.1f} cents from pack.json")
        if "seam" in r:
            if r["seam"] > 2.0:
                fails.append(f"{name}: loop seam {r['seam']:.1f}x louder in the highs")
            if r["swing_db"] > (9.0 if tremolo else 5.0):
                weak.append(f"{name}: level moves {r['swing_db']:.1f} dB along the loop")
            if abs(r["fade_db"]) > 2.0:
                weak.append(f"{name}: level {r['fade_db']:+.1f} dB where the loop closes")
            if r["loop_seconds"] < 0.6:
                weak.append(f"{name}: short loop, {r['loop_seconds']:.2f} s")
        if abs(r.get("step_db", 0.0)) > 3.0:
            weak.append(f"{name}: after the stroke {r['step_db']:+.1f} dB from the recording below")
        if abs(r.get("step_power_db", 0.0)) > 6.0:
            weak.append(f"{name}: the stroke itself {r['step_power_db']:+.1f} dB from the note below")
        if r["speaks_ms"] > (60.0 if "seam" in r else 30.0):
            fails.append(f"{name}: speaks only after {r['speaks_ms']:.0f} ms")
        if r["player_cents"] is not None and abs(r["player_cents"]) > 20.0:
            fails.append(f"{name}: its first half second reads {r['player_cents']:+.0f} cents off in the player's measure")
        if r.get("loop_cents") is not None and abs(r["loop_cents"]) > 15.0:
            fails.append(f"{name}: the held part is {r['loop_cents']:+.0f} cents from the start of the note")
        if r.get("hole"):
            fails.append(f"{name}: a hole at {r['hole'][0]:.2f} s, {r['hole'][1]:.0f} dB down for 30 ms or more")
        if "loop_dip" in r and dsp.dips_at_the_join(r["loop_dip"]):
            fails.append(f"{name}: held for 8 s its level dips {r['loop_dip'][0]:.0f} dB at every turn of the loop (elsewhere {r['loop_dip'][1]:.0f} dB)")
        if "loop_dip" in r and r["loop_dip"][2] > (9.0 if tremolo else 6.0):
            fails.append(f"{name}: held for 8 s its level swells {r['loop_dip'][2]:.0f} dB in the loop")
        if r.get("burst_db", 0.0) > (10.5 if tremolo else 9.0):
            fails.append(f"{name}: starts with a burst {r['burst_db']:.0f} dB above the held note")
        if r["corner"] > 4.0:
            fails.append(f"{name}: a click at {r['corner_at']:.2f} s ({r['corner']:.0f} times its surroundings)")
        if r.get("swell_cut"):
            weak.append(f"{name}: the slow swell at the start was shortened on purpose (it began {-(r.get('cut_db') or 0):.0f} dB under the loudest moment)")
        elif r.get("cut_db") is not None and r["cut_db"] > -30.0:
            fails.append(f"{name}: the trim took away sound only {-r['cut_db']:.0f} dB under the loudest moment")
        if r["head_db"] is not None and r["head_db"] > -12.0:
            weak.append(f"{name}: the source itself begins at full level ({r['head_db']:.0f} dB)")
        if r["peak_db"] > -4.5:
            fails.append(f"{name}: peak {r['peak_db']:.1f} dBFS")
        if r["source_noise_db"] is not None and r["source_noise_db"] < 50.0:
            weak.append(f"{name}: source hiss only {r['source_noise_db']:.0f} dB under the note")
        if r["gain_db"] is not None and r["gain_db"] > 20.0:
            weak.append(f"{name}: raised by {r['gain_db']:.0f} dB, the hiss with it")
    return fails, weak


def picture(info, rows, sounds, path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt

    loud = sorted((r for r in rows if r["layer"] == "loud"), key=lambda r: r["root"])
    seen, keep = set(), []
    for r in loud:
        if r["root"] not in seen:
            seen.add(r["root"])
            keep.append(r)
    fig = plt.figure(figsize=(15, 9.5), dpi=80)
    grid = fig.add_gridspec(3, 3, height_ratios=[1.25, 1, 0.8])
    # The long-term spectrum of every note, shifted so that all sit on their own harmonic numbers: a note of
    # another colour, or with hum or hiss, stands out as a row that differs from its neighbours.
    ax = fig.add_subplot(grid[0, :2])
    img = []
    for r in keep:
        m, sr, z = sounds[r["file"]]
        f0 = dsp.hz_of(r["root"] + r["fine"] / 100)
        lo, hi = (z["loopStart"], z["loopEnd"]) if "loopStart" in z else (int(0.02 * sr), min(len(m), int(0.6 * sr)))
        seg = m[lo:hi]
        f, p = sg.welch(seg, sr, nperseg=min(len(seg), 8192))
        img.append(np.interp(np.linspace(0.25, 24, 480) * f0, f, 10 * np.log10(p + 1e-16), right=-160))
    img = np.array(img)
    ax.imshow(img, aspect="auto", origin="lower", extent=[0.25, 24, -0.5, len(keep) - 0.5], vmin=img.max() - 90, vmax=img.max(), cmap="magma")
    ax.set_yticks(range(len(keep)))
    ax.set_yticklabels([r["file"].split(".")[0] for r in keep], fontsize=7)
    ax.set_xlabel("harmonic number")
    ax.set_title(f"{info['id']}: spectrum of each loud note (dB, 90 dB range)")
    ax = fig.add_subplot(grid[0, 2])
    for layer, mark in (("loud", "o-"), ("soft", "s--")):
        part = sorted((r for r in rows if r["layer"] == layer), key=lambda r: r["root"])
        if part:
            ax.plot([r["root"] for r in part], [r["pitch_cents"] if r["pitch_cents"] is not None else np.nan for r in part], mark, label=f"pitch error, {layer} (cents)")
            ax.plot([r["root"] for r in part], [r["power_db"] - np.mean([q["power_db"] for q in part]) for r in part], mark, alpha=0.5, label=f"plain power, {layer} (dB)")
    ax.axhline(5, color="r", lw=0.5)
    ax.axhline(-5, color="r", lw=0.5)
    ax.set_ylim(-12, 12)
    ax.set_xlabel("key")
    ax.legend(fontsize=7)
    ax.grid(alpha=0.3)
    picks = [keep[0], keep[len(keep) // 2], keep[-1]] if len(keep) >= 3 else keep
    for i, r in enumerate(picks):
        m, sr, z = sounds[r["file"]]
        y = looped(m, z["loopStart"], z["loopEnd"], 3) if "loopStart" in z else m
        ax = fig.add_subplot(grid[1, i])
        ax.specgram(y, NFFT=2048, Fs=sr, noverlap=1536, cmap="magma", vmin=-140, vmax=-40)
        ax.set_ylim(0, min(sr / 2, 12000))
        ax.set_title(r["file"] + (" played with the loop three times" if "loopStart" in z else ""), fontsize=9)
        ax2 = fig.add_subplot(grid[2, i])
        at, db = dsp.env_db(y, sr, 0.02, 0.005)
        ax2.plot(at / sr, db, lw=0.8)
        if "loopStart" in z:
            a, b = z["loopStart"], z["loopEnd"]
            for k in range(3):
                ax2.axvline((b + k * (b - a)) / sr, color="r", lw=0.6)
            ax2.axvline(a / sr, color="g", lw=0.6)
        ax2.set_ylim(db.max() - 50, db.max() + 3)
        ax2.set_xlabel("seconds (level in dB; red: loop end, green: loop start)", fontsize=8)
        ax2.grid(alpha=0.3)
    fig.tight_layout()
    fig.savefig(path)
    plt.close(fig)


def main(ids):
    CHECK.mkdir(parents=True, exist_ok=True)
    folders = sorted(p.parent for p in OUT.glob("*/*/pack.json") if not ids or p.parent.name in ids)
    summary, total = {}, 0
    for folder in folders:
        info, rows, sounds = check_pack(folder)
        fails, weak = judge(info, rows)
        picture(info, rows, sounds, CHECK / f"{info['id']}.png")
        size = sum(f.stat().st_size for f in folder.iterdir())
        total += size
        cents = [abs(r["pitch_cents"]) for r in rows if r["pitch_cents"] is not None]
        seams = [r["seam"] for r in rows if "seam" in r]
        steps = [abs(r["step_db"]) for r in rows if "step_db" in r]
        psteps = [abs(r["step_power_db"]) for r in rows if "step_power_db" in r]
        heads = [r["cut_db"] for r in rows if r.get("cut_db") is not None]
        hnr = [r["hnr_db"] for r in rows if r["hnr_db"] is not None]
        noise = [r["source_noise_db"] for r in rows if r["source_noise_db"] is not None]
        line = dict(family=folder.parent.name, zones=len(rows), mb=round(size / 1e6, 2), pitch_max_cents=round(max(cents), 2) if cents else None,
                    pitch_unmeasured=sum(1 for r in rows if r["pitch_cents"] is None), loops=len(seams), seam_max=round(max(seams), 2) if seams else None,
                    swing_max_db=round(max((r["swing_db"] for r in rows if "seam" in r), default=0.0), 1),
                    step_max_db=round(max(steps), 2) if steps else 0.0,
                    played_step_max_db=round(max(dsp.worst_step(p)[0] for p in info["_played"].values()), 1) if info["_held"] else None,
                    stroke_step_db=None if info["_held"] else round(max(dsp.stroke_steps(x)[0] for x in info["_strokes"].values()), 2),
                    stroke_takes_db=None if info["_held"] else round(max(dsp.stroke_steps(x)[2] for x in info["_strokes"].values()), 2),
                    loop_dip_max_db=round(max((r["loop_dip"][0] for r in rows if "loop_dip" in r and dsp.dips_at_the_join(r["loop_dip"])), default=0.0), 1), step_power_max_db=round(max(psteps), 1) if psteps else 0.0,
                    speaks_max_ms=round(max(r["speaks_ms"] for r in rows), 0), speaks_median_ms=round(float(np.median([r["speaks_ms"] for r in rows])), 0),
                    player_cents_max=round(max((abs(r["player_cents"]) for r in rows if r["player_cents"] is not None), default=0.0), 1),
                    corner_max=round(max(r["corner"] for r in rows), 1), peak_max_db=round(max(r["peak_db"] for r in rows), 1),
                    head_worst_db=round(max(heads), 1) if heads else None, hnr_median_db=round(float(np.median(hnr)), 1) if hnr else None,
                    source_noise_worst_db=round(min(noise), 0) if noise else None, source_noise_unknown=len(rows) - len(noise),
                    rise_max_s=round(max(r["rise_s"] for r in rows), 2), fails=fails, weak=weak)
        summary[info["id"]] = dict(line, rows=rows)
        print(f"{info['id']:28s} {line['zones']:3d} z {line['mb']:5.2f} MB  pitch≤{line['pitch_max_cents']} ct  seam≤{line['seam_max']}  swing≤{line['swing_max_db']} dB  "
              f"as-played step≤{line['played_step_max_db']} dB  stroke step≤{line['stroke_step_db']} takes≤{line['stroke_takes_db']} dB  loop dip≤{line['loop_dip_max_db']} dB  trimmed-away≤{line['head_worst_db']} dB  hnr {line['hnr_median_db']}  "
              f"hiss≥{line['source_noise_worst_db']} dB ({line['source_noise_unknown']} unknown)  speaks≤{line['speaks_max_ms']:.0f} ms  "
              f"player-cents≤{line['player_cents_max']}  corner≤{line['corner_max']}  peak≤{line['peak_max_db']}  "
              f"FAIL {len(fails)} weak {len(weak)}", flush=True)
        for f in fails:
            print("    FAIL", f)
    (CHECK / "summary.json").write_text(json.dumps(summary, indent=1), "utf-8")
    print(f"{len(folders)} packs, {total / 1e6:.1f} MB in all; {sum(len(s['fails']) for s in summary.values())} fails, "
          f"{sum(len(s['weak']) for s in summary.values())} weak points")


if __name__ == "__main__":
    main(set(sys.argv[1:]))
