"""Looks at a song the way a listener would, by measuring: a picture of all its notes, loudness over time, the
spectrum and width of each part, the bass against the chords, and the missing line as a thing to play.

    python tools/songs/look/song.py out/sounds/songs/neon-ink.json [--stems]

Writes <name>.roll.png, <name>.loud.png and <name>.look.json next to the project and prints a summary."""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
sys.path[:0] = [os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lib'), os.path.dirname(os.path.abspath(__file__))]
import project as pj
import sound as so

BANDS = [('low', 20, 120), ('low-mid', 120, 500), ('mid', 500, 2000), ('high', 2000, 8000), ('air', 8000, 20000)]


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


def sections(p, end):
    marks = sorted(p['markers'], key=lambda m: m['at']) or [{'at': 0, 'name': 'Song'}]
    return [(m['name'], m['at'], marks[i + 1]['at'] if i + 1 < len(marks) else end) for i, m in enumerate(marks)]


def roll(p, notes, path, end):
    """All notes as a piano roll, one colour a channel, the missing line in white on top; drums as a strip below."""
    W, H, left, drum_h = 1280, 560, 44, 110
    bar = p['beatsPerBar'] * pj.PPQ
    tonal = [c for c in p['channels'] if c['instrument']['kind'] != 'drum']
    drums = [c for c in p['channels'] if c['instrument']['kind'] == 'drum']
    keys = [n[2] for c in tonal for n in notes.get(c['id'], [])] or [60]
    lo, hi = min(keys) - 2, max(keys) + 2
    im = Image.new('RGB', (W, H), (22, 24, 29))
    d = ImageDraw.Draw(im)
    x_of = lambda t: left + (W - left - 6) * t / end
    top, bottom = 18, H - drum_h - 8
    y_of = lambda k: bottom - (bottom - top) * (k - lo) / (hi - lo)
    for b in range(0, int(end // bar) + 1):
        d.line([(x_of(b * bar), top), (x_of(b * bar), H - 4)], fill=(48, 52, 60) if b % 4 else (78, 84, 96))
    for k in range(lo, hi + 1):
        if k % 12 == 0:
            d.line([(left, y_of(k)), (W - 6, y_of(k))], fill=(56, 60, 70))
            d.text((4, y_of(k) - 6), f'C{k // 12 - 1}', fill=(150, 156, 168))
    for name, at, _ in sections(p, end):
        d.line([(x_of(at), 0), (x_of(at), H)], fill=(200, 170, 90))
        d.text((x_of(at) + 3, 2), name, fill=(230, 200, 120))
    h = max(2, int((bottom - top) / (hi - lo)) - 1)
    for c in sorted(tonal, key=lambda c: c['hole']):
        col = (255, 255, 255) if c['hole'] else rgb(c['color'])
        for t, length, k, v in notes.get(c['id'], []):
            d.rectangle([x_of(t), y_of(k) - h // 2, max(x_of(t) + 1, x_of(t + length) - 1), y_of(k) + h // 2], fill=col)
    for i, c in enumerate(drums):
        y = H - drum_h + i * (drum_h - 8) / max(1, len(drums))
        d.text((2, y - 2), c['name'][:6], fill=(150, 156, 168))
        for t, length, k, v in notes.get(c['id'], []):
            g = int(90 + 165 * v)
            d.rectangle([x_of(t), y, x_of(t) + 2, y + max(3, (drum_h - 8) / max(1, len(drums)) - 3)], fill=(g, g, int(g * 0.7)) if not c['hole'] else (255, 255, 255))
    im.save(path)


def loud_picture(st, secs, seconds, path, lufs):
    W, H = 1280, 260
    im = Image.new('RGB', (W, H), (22, 24, 29))
    d = ImageDraw.Draw(im)
    y_of = lambda v: 20 + (H - 40) * (-6 - v) / 34          # -6 at the top, -40 at the bottom
    for v in range(-36, -5, 6):
        d.line([(40, y_of(v)), (W, y_of(v))], fill=(48, 52, 60)); d.text((4, y_of(v) - 6), str(v), fill=(150, 156, 168))
    d.line([(40, y_of(-14)), (W, y_of(-14))], fill=(90, 160, 110))
    for name, a, b in secs:
        x = 40 + (W - 46) * a / seconds
        d.line([(x, 0), (x, H)], fill=(200, 170, 90)); d.text((x + 3, 2), name, fill=(230, 200, 120))
    pts = [(40 + (W - 46) * i * 0.5 / seconds, y_of(max(-40, v))) for i, v in enumerate(st)]
    d.line(pts, fill=(120, 190, 240), width=2)
    d.text((W - 190, H - 16), f'whole song {lufs:.1f} LUFS', fill=(200, 205, 215))
    im.save(path)


def part_numbers(x, rate):
    t = so.thirds(x, rate)
    total = 10 * np.log10(np.sum(10 ** (t / 10)))
    bands = {name: round(float(10 * np.log10(np.sum(10 ** (t[(so.THIRDS >= lo) & (so.THIRDS < hi)] / 10)) + 1e-14) - total), 1) for name, lo, hi in BANDS}
    side, corr = so.width(x)
    return {'lufs': round(so.lufs(x, rate), 1), 'peak': round(so.true_peak(x), 1), 'side': round(side, 1), 'corr': round(corr, 2), 'bands': bands}


def harmony(p, notes):
    """The bass against the chords: on every beat where both sound, is the bass note one of the chord's notes, and
    does it ever sit a semitone under one for an eighth or longer (the
    minor ninth, the one clash no chord wants; a major seventh above the bass is part of the chord)."""
    kinds = lambda c: (c['instrument'].get('preset') or '').split('.')[0]
    bass = [c['id'] for c in p['channels'] if kinds(c) == 'bass' or 'bass' in c['name'].lower()]
    chords = [c['id'] for c in p['channels'] if kinds(c) in ('pad', 'keys', 'organ', 'strings', 'choir', 'brass', 'stab') and not c['hole'] and c['id'] not in bass]
    spans = [(t, t + d, k % 12) for c in chords for t, d, k, v in notes.get(c, [])]
    agree = seen = 0
    clashes = []
    for c in bass:
        for t, d, k, v in notes.get(c, []):
            now = {pc for a, b, pc in spans if a <= t + 10 < b}
            if not now:
                continue
            seen += 1
            if k % 12 in now:
                agree += 1
            elif d >= 470 and any((pc - k) % 12 == 1 for pc in now):
                clashes.append((t, k))
    return {'bassNotesOverChords': seen, 'chordTones': round(agree / max(1, seen), 2), 'semitoneClashes': len(clashes), 'firstClashes': clashes[:6]}


def playing(p, notes, secs):
    """The missing line as a thing to play: how dense, how much rest, how much of it on the beat."""
    hole = [c['id'] for c in p['channels'] if c['hole']]
    line = sorted(n for c in hole for n in notes.get(c, []))
    tick = 60.0 / p['bpm'] / pj.PPQ
    starts = sorted({t for t, _, _, _ in line})
    out = {'notes': len(starts), 'range': [min(n[2] for n in line), max(n[2] for n in line)] if line else None, 'sections': {}}
    on_beat = sum(1 for t in starts if t % pj.PPQ == 0)
    off_eighth = sum(1 for t in starts if t % pj.PPQ == pj.PPQ // 2)
    out['onBeat'] = round(on_beat / max(1, len(starts)), 2)
    out['onOffEighth'] = round(off_eighth / max(1, len(starts)), 2)
    gaps = [(b - a) * tick for a, b in zip(starts, starts[1:])]
    out['longestRest'] = round(max(gaps), 1) if gaps else 0
    out['restsOverTwoSeconds'] = sum(1 for g in gaps if g >= 2.0)
    out['fastestGap'] = round(min(gaps), 3) if gaps else 0
    bar = p['beatsPerBar'] * pj.PPQ
    for name, a, b in secs:
        inside = [t for t in starts if a <= t < b]
        per_bar = [sum(1 for t in inside if x <= t < x + bar) / (bar * tick) for x in range(a, b, bar)]
        busy = [v for v in per_bar if v > 0]
        out['sections'][name] = {'notes': len(inside), 'busyBarsPerSecond': round(float(np.mean(busy)), 2) if busy else 0, 'peakBar': round(max(per_bar), 2) if per_bar else 0,
                                 'emptyBars': sum(1 for v in per_bar if v == 0)}
    return out


def main():
    path = sys.argv[1]
    base = path[:-5]
    p = json.load(open(path, encoding='utf-8'))
    notes = pj.flatten(p)
    bar = p['beatsPerBar'] * pj.PPQ
    end = max(c['at'] + c['len'] for c in p['playlist']['clips'])
    tick = 60.0 / p['bpm'] / pj.PPQ
    secs = sections(p, end)
    roll(p, notes, base + '.roll.png', end)
    # The wave that the build left is used when it is newer than the project: looking then costs no rendering.
    fresh = os.path.exists(base + '.wav') and os.path.getmtime(base + '.wav') >= os.path.getmtime(path)
    jobs = [] if fresh else [{'project': path, 'out': base + '.wav'}]
    stems = '--stems' in sys.argv
    if stems:
        jobs += [{'project': path, 'out': f"{base}.ch{c['id']}.wav", 'only': [c['id']]} for c in p['channels']]
    if jobs:
        pj.render_jobs(jobs)
    x, rate = so.read(base + '.wav')
    look = {'name': p['name'], 'seconds': round(len(x) / rate, 1), 'lufs': round(so.lufs(x, rate), 2), 'truePeak': round(so.true_peak(x), 2), 'sections': {}}
    st = so.lufs_of(so.blocks(x, rate, 3.0, 0.5))
    loud_picture(st, [(n, a * tick, b * tick) for n, a, b in secs], len(x) / rate, base + '.loud.png', look['lufs'])
    for name, a, b in secs:
        look['sections'][name] = dict(part_numbers(x[int(a * tick * rate):int(b * tick * rate)], rate), bars=[a // bar, b // bar])
        inside = st[int(a * tick * 2):max(int(a * tick * 2) + 1, int(b * tick * 2) - 6)]
        look['sections'][name]['quietest'] = round(float(max(-70, inside.min())), 1) if len(inside) else None
    look['harmony'] = harmony(p, notes)
    look['playing'] = playing(p, notes, secs)
    if stems:
        look['parts'] = {c['name']: part_numbers(so.read(f"{base}.ch{c['id']}.wav")[0], rate) for c in p['channels']}
        for c in p['channels']:
            os.remove(f"{base}.ch{c['id']}.wav")
    json.dump(look, open(base + '.look.json', 'w'), indent=1)
    print(f"{look['name']}: {look['seconds']} s, {look['lufs']} LUFS, true peak {look['truePeak']} dB")
    for name, v in look['sections'].items():
        print(f"  {name:10} bars {v['bars'][0]:3}-{v['bars'][1]:3}  {v['lufs']:6.1f} LUFS (quietest 3 s {v['quietest']:5.1f})  side {v['side']:6.1f} dB  corr {v['corr']:5.2f}  " + ' '.join(f"{k} {val:5.1f}" for k, val in v['bands'].items()))
    print('  harmony', look['harmony'])
    pl = look['playing']
    print(f"  missing line: {pl['notes']} notes, on the beat {pl['onBeat']}, on the off-eighth {pl['onOffEighth']}, longest rest {pl['longestRest']} s, rests over 2 s: {pl['restsOverTwoSeconds']}, fastest {pl['fastestGap']} s")
    for name, v in pl['sections'].items():
        print(f"    {name:10} {v['notes']:4} notes  {v['busyBarsPerSecond']:4.2f}/s in busy bars  peak bar {v['peakBar']:4.2f}/s  empty bars {v['emptyBars']}")
    if stems:
        for name, v in look['parts'].items():
            print(f"  part {name[:22]:22} {v['lufs']:6.1f} LUFS  side {v['side']:6.1f}  " + ' '.join(f"{k} {val:5.1f}" for k, val in v['bands'].items()))


if __name__ == '__main__':
    main()
