"""Brings an imported song to the sound of the original by measuring, and says how near it came.

1. Colour: each track alone, here and in the games' own render, as thirds of an octave; the difference becomes
   the five bands of the equaliser on the track's strip (two rounds).
2. Level: the games give each track a loudness in LUFS before the master. Each channel is played alone with only
   its equaliser and its fader is set to reach that number.
3. Loudness of the whole: all faders together (the balance stays), until the song reads what the original reads.
4. The comparison by part of the song: loudness, thirds of an octave, and every note against every hit."""
import copy, json, os
import numpy as np
import project as pj
import sound as so
from games.build import build, unwarp

WORK = os.path.join(pj.OUT, 'games')


def variant(p, how):
    """'stem': the whole chain but a master that does nothing. 'dry': only each strip's equaliser, no sends, no
    automation, nothing on the buses: the voice as the games measure it."""
    q = copy.deepcopy(p)
    q['mixer'][0]['slots'] = []
    if how == 'dry':
        for s in q['mixer']:
            s['slots'] = [x for x in s['slots'][:1] if x['kind'] == 'eq' and s['id'] > 3]
            s['sends'] = []
            s['volumeDb'] = 0.0
        q['automations'] = []
        q['playlist']['clips'] = [c for c in q['playlist']['clips'] if c['what']['kind'] == 'pattern']
        for c in q['channels']:
            c['volumeDb'] = 0.0
    return q


def busiest(p, bars=8):
    """For each channel the stretch of so many bars in which it plays most: enough to hear its colour and its
    level, and a twentieth of the work of playing the whole song for every channel."""
    bar = p['beatsPerBar'] * pj.PPQ
    flat = pj.flatten(p)
    end = max(c['at'] + c['len'] for c in p['playlist']['clips'])
    out = {}
    for c in p['channels']:
        starts = [n[0] for n in flat.get(c['id'], [])]
        best = max(range(0, max(1, int(end // bar) - bars + 1), 2), key=lambda b: sum(1 for t in starts if b * bar <= t < (b + bars) * bar))
        out[c['id']] = [best * bar, (best + bars) * bar]
    return out


def alone(p, tag, how):
    """Plays every channel alone over its busiest eight bars; gives {channel id: sound}."""
    path = os.path.join(WORK, f'{p["name"]}.{tag}.json'.replace(' ', '-'))
    pj.write_json(variant(p, how), path)
    where = busiest(p)
    jobs = [{'project': path, 'out': f'{path[:-5]}.{c["id"]}.wav', 'only': [c['id']], 'range': where[c['id']]} for c in p['channels']]
    pj.render_jobs(jobs)
    out = {}
    for c, j in zip(p['channels'], jobs):
        out[c['id']] = so.read(j['out'])[0]
        os.remove(j['out'])
    os.remove(path)
    return out


def shape(x, rate=48000):
    t = so.thirds(x, rate)
    return t - 10 * np.log10(np.sum(10 ** (t / 10)) + 1e-14)


def fit_eq(d, tune, rounds=2):
    tracks = [t for t in d['tracks'] if t['hits']]
    want = {t['name']: shape(so.read(os.path.join(WORK, f"{d['id']}.{t['index']}.wav"))[0]) for t in tracks}
    eq = tune.setdefault('eq', {})
    for _ in range(rounds):
        p = build(d, tune).build()
        got = alone(p, 'stem', 'stem')
        for t, c in zip(tracks, p['channels']):
            w, g = want[t['name']], shape(got[c['id']])
            counts = w > w.max() - 35
            diff = np.clip(w - g, -18, 18)
            now = eq.setdefault(t['name'], {})
            # Five bands spread evenly over where this track sounds at all: a hat gets all five above 3 kHz.
            heard = so.THIRDS[counts]
            lo, hi = max(40.0, heard.min()), min(14000.0, max(heard.max(), heard.min() * 4))
            reach = (hi / lo) ** 0.125
            for i in range(5):
                hz = float(now.get(f'freq{i + 1}') or lo * (hi / lo) ** ((i + 0.5) / 5)) if now.get('placed') else lo * (hi / lo) ** ((i + 0.5) / 5)
                near = counts & (so.THIRDS > hz / reach / 1.13) & (so.THIRDS < hz * reach * 1.13)
                step = float(np.average(diff[near], weights=10 ** (w[near] / 20))) * 0.75 if near.any() else 0.0
                now[f'gain{i + 1}'] = round(float(np.clip(now.get(f'gain{i + 1}', 0.0) + step, -14, 14)), 1)
                now[f'freq{i + 1}'], now[f'q{i + 1}'] = round(hz, 1), round(float(np.clip(1.6 / np.log2(reach ** 2 + 1e-9), 0.5, 3.0)), 2)
            now['placed'] = 1
            now['highCut'] = round(float(min(22000, max(1000, heard.max() * 1.6))))
    return tune


def fit_levels(d, tune):
    p = build(d, tune).build()
    got = alone(p, 'dry', 'dry')
    tracks = [t for t in d['tracks'] if t['hits']]
    vol = tune.setdefault('volume', {})
    for t, c in zip(tracks, p['channels']):
        measured = so.lufs(got[c['id']])
        vol[t['name']] = round(float(np.clip(vol.get(t['name'], 0.0) + t['level'] - measured, -40, 12)), 1)
    return tune


def fit_master(d, tune, target):
    for _ in range(3):
        song = build(d, tune)
        path = os.path.join(WORK, d['id'] + '.vodkadaw.json')
        pj.write_json(song.build(), path)
        pj.render_jobs([{'project': path, 'out': path[:-5] + '.wav'}], 1)
        x, rate = so.read(path[:-5] + '.wav')
        lufs = so.lufs(x, rate)
        if abs(lufs - target) < 0.15:
            break
        tune['offset'] = round(float(np.clip(tune.get('offset', 0.0) + (target - lufs) * 1.1, -30, 12)), 2)
    return tune


def compare(d, tune):
    """By part of the song: loudness and colour of the two renders, and every note against every hit."""
    song = build(d, tune)
    p = song.build()
    mine, rate = so.read(os.path.join(WORK, d['id'] + '.vodkadaw.wav'))
    theirs, _ = so.read(os.path.join(WORK, d['id'] + '.wav'))
    sec_per_bar = d['beatsPerBar'] * 60 / d['bpm']
    rows = []
    for s in d['sections']:
        a, b = int(s['bar'] * sec_per_bar * rate), int(min((s['bar'] + s['bars']) * sec_per_bar * rate, len(mine), len(theirs)))
        if b - a < rate // 2:
            continue
        m, t = mine[a:b], theirs[a:b]
        tm, tt = so.thirds(m, rate), so.thirds(t, rate)
        counts = (tt > tt.max() - 30) & (so.THIRDS >= 40) & (so.THIRDS <= 12500)
        diff = (tm - tt)[counts]
        worst = int(np.argmax(np.abs(diff)))
        rows.append({'part': s['name'], 'lufs': round(so.lufs(m, rate), 1), 'theirs': round(so.lufs(t, rate), 1), 'bandsOver3': int(np.sum(np.abs(diff) > 3)), 'bands': int(counts.sum()),
                     'meanAbs': round(float(np.mean(np.abs(diff))), 1), 'worst': round(float(diff[worst]), 1), 'worstHz': round(float(so.THIRDS[counts][worst]))})
    # Notes: where the engine will sound each note (its swing rule) against where the games sounded the hit.
    flat = pj.flatten(p)
    swing = p['swing']
    def swung(tick):
        if swing <= 0:
            return tick
        base = (tick // 480) * 480
        x, late = tick - base, 80 * swing
        return base + (x * (240 + late) / 240 if x < 240 else 240 + late + (x - 240) * (240 - late) / 240)
    stops = [((b + 1) * d['beatsPerBar'] - beats, (b + 1) * d['beatsPerBar']) for b, beats in (d.get('stops') or [])]
    hits = missing = 0
    worst_ms = 0.0
    for t, c in zip([t for t in d['tracks'] if t['hits']], p['channels']):
        have = sorted((swung(n[0]) / 960, n[2]) for n in flat.get(c['id'], []))
        want = sorted((h['beat'], n) for h in t['hits'] for n in h['notes'] if t.get('perform') or not any(a <= h['beat'] < b for a, b in stops))
        hits += len(want)
        if len(have) != len(want):
            missing += abs(len(have) - len(want))
            continue
        for (hb, hn), (wb, wn) in zip(have, want):
            worst_ms = max(worst_ms, abs(hb - wb) * 60000 / d['bpm'])
            missing += hn != wn
    return {'id': d['id'], 'parts': rows, 'hits': hits, 'notesWrong': missing, 'worstMs': round(worst_ms, 3), 'patterns': len(p['patterns']), 'clips': len(p['playlist']['clips']),
            'channels': len(p['channels']), 'lufs': round(so.lufs(mine, rate), 2), 'theirLufs': round(so.lufs(theirs, rate), 2), 'truePeak': round(so.true_peak(mine), 2)}
