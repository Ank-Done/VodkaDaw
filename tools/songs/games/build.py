"""Turns one game song (as games/dump.mjs wrote it) into a VodkaDaw project: a channel and a mixer strip for each
track, patterns cut along the song's parts (a part that repeats becomes one short pattern that the clip repeats),
markers, the moving filters and volumes as automation, the band's stops, and the missing line marked as the hole."""
import math
from collections import Counter
import project as pj
from music import Song, along
from games.mapping import nearest

DELAY_TIMES = [0.125, 1 / 6, 0.25, 1 / 3, 0.375, 0.5, 0.75, 2 / 3, 1.0, 1.5, 2.0, 4.0]


def unwarp(beat, swing, grid=0.25):
    """Where a swung position was written on the grid (the reverse of the games' Score.warp)."""
    if not swing:
        return beat
    pair = grid * 2
    base = math.floor(beat / pair + 1e-9) * pair
    p, mid = beat - base, grid * (1 + swing)
    return base + (p * grid / mid if p < mid - 1e-9 else grid + (p - mid) * grid / (pair - mid))


def notes_of(track, swing, stops, bpb):
    """The track's hits as notes on the grid. Hits inside a stop are left out and what rings into one is cut, as
    the games do it; the missing line plays on."""
    out = []
    hole = bool(track.get('perform'))
    for h in track['hits']:
        if not hole and any(a <= h['beat'] < b for a, b in stops):
            continue
        end = h['beat'] + h['len']
        if not hole:
            for a, b in stops:
                if h['beat'] < a < end:
                    end = a
        t = round(unwarp(h['beat'], swing) * pj.PPQ)
        d = max(20, round(unwarp(end, swing) * pj.PPQ) - t)
        for n in h['notes']:
            out.append({'t': t, 'd': d, 'n': n, 'v': round(h['vel'], 3), 'p': round(h['pan'], 3)})
    return out


def cut(notes, sections, bar, tol):
    """[(section name, start, bars, pattern notes, pattern bars)]: neighbours are joined where a note rings across
    their border, and a stretch that repeats every 1, 2, 4 or 8 bars is written once."""
    segs = [[name, a, b] for name, a, b in sections]
    i = 0
    while i < len(segs) - 1:
        _, a, b = segs[i]
        if any(a <= n['t'] < b and n['t'] + n['d'] > b + 2 for n in notes):
            segs[i] = [segs[i][0], a, segs[i + 1][2]]
            del segs[i + 1]
        else:
            i += 1
    out = []
    for name, a, b in segs:
        inside = sorted(({**n, 't': n['t'] - a} for n in notes if a <= n['t'] < b), key=lambda n: (n['t'], n['n']))
        if not inside:
            continue
        bars = (b - a) // bar
        length = bars
        for period in (1, 2, 4, 8):
            if period >= bars or bars % period:
                continue
            first = [n for n in inside if n['t'] < period * bar]
            same = len(inside) == len(first) * (bars // period)
            for r in range(1, bars // period):
                again = [n for n in inside if r * period * bar <= n['t'] < (r + 1) * period * bar]
                same = same and len(again) == len(first) and all(
                    x['t'] == y['t'] - r * period * bar and x['d'] == y['d'] and x['n'] == y['n'] and abs(x['v'] - y['v']) <= tol and abs(x['p'] - y['p']) < 0.02
                    for x, y in zip(first, again))
                if not same:
                    break
            if same:
                inside, length = first, period
                break
        out.append((name, a, bars, inside, length))
    return out


def build(d, tune=None):
    """The project of one song. `tune` holds what match.py found: {'volume': {track: dB}, 'eq': {track: {...}}, 'offset': dB on every fader}."""
    tune = tune or {}
    bpb, bar = d['beatsPerBar'], d['beatsPerBar'] * pj.PPQ
    swing = next((s for s in (0.14, 0.1, 0.07, 0.05) if d['id'] in SWING.get(s, ())), 0.0)
    s = Song(d['id'], d['title'], d['bpm'], beats=bpb, swing=round(min(1.0, swing * 3), 3), preview=d['previewBar'])
    stops = [((b + 1) * bpb - beats, (b + 1) * bpb) for b, beats in (d.get('stops') or [])]
    rv, dl = d['reverb'], d['delay']
    room = s.strip('Reverb', [pj.slot('reverb', size=min(1.0, rv['size'] * 0.6), decay=rv['decay'], damp=min(1.0, max(0.0, 1 - (rv['damp'] - 2000) / 8000)),
                                      predelay=rv['pre'] / 1000, lowCut=220)], volume=tune.get('reverb', -6.0))
    time = min(range(12), key=lambda i: abs(DELAY_TIMES[i] - dl['beats']))
    echo = s.strip('Delay', [pj.slot('delay', time=time, feedback=dl['feedback'], mode=1, tone=min(1.0, max(0.0, (dl['tone'] - 1000) / 6000)))], sends=[(room, -12)],
                   volume=tune.get('delay', -6.0))
    band = s.strip('Band')
    kick_strip = None
    end = round((d['bars'] + 1) * bar)
    sections = [(x['name'], x['bar'] * bar, (x['bar'] + x['bars']) * bar) for x in d['sections']]
    hole_names = []
    for track in d['tracks']:
        if not track['hits']:
            continue
        name = track['name']
        preset, knobs = nearest(track)
        drum = pj.presets()[preset]['kind'] == 'drum'
        if pj.presets()[preset]['kind'] == 'synth' and (track.get('lpAuto') or track.get('lp')):
            # The song moves a filter of its own over this track: the preset's filter stands open, or there would be two.
            knobs = dict(knobs, cutoff=9000, filterType=0, filterEnv=0)
        notes = notes_of(track, swing, stops, bpb)
        root = Counter(n['n'] for n in notes).most_common(1)[0][0] if drum else 60
        hole = bool(track.get('perform'))
        slots = [pj.slot('eq', **dict({'lowCut': track.get('hp') or 10}, **{k: v for k, v in tune.get('eq', {}).get(name, {}).items() if k != 'placed'}))]
        lp = track.get('lpAuto')
        if lp or track.get('lp'):
            slots.append(pj.slot('filter', type=0, cutoff=(lp[0][1] if lp else track['lp']), reso=0.25 if lp else 0.1))
        if track.get('drive'):
            slots.append(pj.slot('drive', type=0, amount=min(1.0, track['drive'] * 0.5), tone=0.8))
        if track.get('chorus'):
            slots.append(pj.slot('chorus', mix=0.4 * track['chorus'], rate=0.5, depth=0.5))
        if track.get('duck') and kick_strip is not None:
            slots.append(pj.slot('duck', listens=kick_strip, depth=min(1.0, track['duck']), hold=0.0, release=max(0.03, 0.42 * 60 / d['bpm'])))
        sends = [(to, round(20 * math.log10(amount), 1)) for to, amount in ((room, track.get('reverb')), (echo, track.get('delay'))) if amount]
        strip = s.strip(name.capitalize(), slots, sends, out=0 if hole else band)
        if name == d.get('duckFrom'):
            kick_strip = strip
        ch = s.ch(name.capitalize() + (' (the missing line)' if hole else ''), preset, strip, volume=max(-60.0, min(12.0, tune.get('volume', {}).get(name, 0.0) + tune.get('offset', 0.0))), hole=hole, root=root,
                 velocity=0.5 if drum else 1.0, **knobs)
        hole_names += [name] if hole else []
        seen = {}
        tol = 2 * track.get('human', 0) + 0.011
        for sec, at, bars, part, length in cut(notes, sections, bar, tol):
            key = (length, tuple((n['t'], n['d'], n['n'], round(n['v'], 1)) for n in part))
            if key not in seen:
                seen[key] = s.pat(f'{name.capitalize()} · {sec}', length, {ch: [pj.note(n['t'], n['d'], n['n'], n['v'], n['p']) for n in part]})
            s.put(name.capitalize(), seen[key], at // bar, bars)
        if lp:
            pts = ([(0, lp[0][1], 0)] if lp[0][0] > 0 else []) + [(b, hz, 0) for b, hz in lp]
            s.auto(f'{name.capitalize()}: filter', ('slot', strip, 1, 'cutoff'), 0, pts, lane='Moving filters')
        if track.get('gainAuto'):
            ga = track['gainAuto']
            pts = ([(0, ga[0][1], 0)] if ga[0][0] > 0 else []) + [(b, db, 0) for b, db in ga]
            s.auto(f'{name.capitalize()}: volume', ('strip', strip, 'volumeDb'), 0, pts, lane='Moving volumes')
    if stops:
        pts, fade = [(0, 0.0, 0)], 0.015 * d['bpm'] / 60 / bpb
        for a, b in stops:
            pts += [(a / bpb, 0.0, 0), (a / bpb + fade, -60.0, 0), (b / bpb - 0.002, -60.0, 0), (b / bpb, 0.0, 0)]
        s.auto('The band stops', ('strip', band, 'volumeDb'), 0, pts, lane='Stops')
    for x in d['sections']:
        s.mark(x['bar'], x['name'])
    s.master(pj.slot('eq', lowCut=25), pj.slot('limiter', ceiling=-1.0, gain=tune.get('gain', 3.0), release=0.15))
    return s


# The swing each song was written with (the notation keeps it in code, not in the data).
SWING = {0.14: ('paper-cut',), 0.1: ('copper-wire',), 0.07: ('rooftop-press',), 0.05: ('kiln-song',)}
