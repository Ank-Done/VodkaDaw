"""Writing a song as music: channels with presets, patterns from short note texts, clips on named lanes, markers,
automation. `Song.build()` gives the project as model.rs describes it.

Note texts. `tune("e5:2 r:2 c5+e5:4@.9 a4:8")` reads tokens of `pitch:length` in sixteenths (`r` is a rest, `+`
stacks a chord, `@` sets the velocity, `~` after the length ties the note over without the usual small gap).
`hits("X.x.o.g.")` reads one sixteenth a sign: X loud, x normal, o soft, g ghost, anything else silence."""
import json, math, os
import project as pj

STEP = pj.STEP
NAMES = {'c': 0, 'd': 2, 'e': 4, 'f': 5, 'g': 7, 'a': 9, 'b': 11}
HIT = {'X': 1.0, 'x': 0.8, 'o': 0.6, 'g': 0.3}


def midi(name):
    """"c4" is 60, "f#3" 54, "bb2" 46."""
    name = name.strip().lower()
    n = NAMES[name[0]]
    rest = name[1:]
    while rest and rest[0] in '#b':
        n += 1 if rest[0] == '#' else -1
        rest = rest[1:]
    return 12 * (int(rest) + 1) + n


def tune(text, at=0, vel=0.8, gate=0.9, step=STEP, up=0):
    """Notes in a row from a text; see the head of this file."""
    out, t = [], at
    for token in text.replace('|', ' ').split():
        v = vel
        if '@' in token:
            token, v = token.split('@')
            v = float(v)
        what, _, length = token.partition(':')
        tie = length.endswith('~')
        ticks = float(length.rstrip('~') or 4) * step
        if what != 'r':
            for name in what.split('+'):
                out.append(pj.note(t, ticks if tie else max(step * 0.4, ticks * gate), midi(name) + up, v))
        t += ticks
    return out


def hits(text, key=60, at=0, step=STEP, length=None, vel=1.0):
    """Drum hits from a text, one sign a step. The loudness signs scale with `vel`."""
    out, t = [], at
    for sign in text.replace('|', '').replace(' ', ''):
        if sign in HIT:
            out.append(pj.note(t, length or step * 0.9, key, HIT[sign] * vel))
        t += step
    return out


def length_of(text, step=STEP):
    """How many ticks a tune text takes."""
    return sum(float((tok.split('@')[0].partition(':')[2].rstrip('~')) or 4) for tok in text.replace('|', ' ').split()) * step


def moved(notes, ticks=0, up=0, vel=1.0):
    return [pj.note(n['t'] + ticks, n['d'], n['n'] + up, n['v'] * vel, n.get('p', 0), n.get('glide', False)) for n in notes]


def alive(notes, seed, depth=0.07):
    """Small, repeatable differences in loudness, as a hand has them. Time stays on the grid, so that the notes
    remain easy to read and to move in the piano roll."""
    out, x = [], (seed * 2654435761) & 0xffffffff
    for n in notes:
        x = (x * 1664525 + 1013904223) & 0xffffffff
        out.append(dict(n, v=round(min(1.0, max(0.05, n['v'] * (1 + depth * (x / 0x7fffffff - 1)))), 3)))
    return out


_catalog = None


def knob(kind, param):
    """(min, max, log?) of a knob of an instrument or effect, from the engine's own catalog."""
    global _catalog
    if _catalog is None:
        path = os.path.join(pj.OUT, 'catalog.json')
        pj.run('catalog', path)
        _catalog = {u['kind']: {p['id']: p for p in u['params']} for u in json.load(open(path, encoding='utf-8'))['units']}
    p = _catalog[kind][param]
    return p['min'], p['max'], p.get('curve') == 'log'


FIXED = {'volumeDb': (-60.0, 12.0, False), 'pan': (-1.0, 1.0, False), 'width': (0.0, 2.0, False), 'mix': (0.0, 1.0, False)}


def along(value, lo, hi, log):
    """Where a real value lies between the ends of its knob, 0 to 1, as automation points are written."""
    x = math.log(value / lo) / math.log(hi / lo) if log else (value - lo) / (hi - lo)
    return round(min(1.0, max(0.0, x)), 4)


class Song:
    def __init__(self, file, name, bpm, key=None, beats=4, swing=0.0, preview=0):
        self.file, self.name, self.bpm, self.key, self.beats, self.swing, self.preview = file, name, bpm, key, beats, swing, preview
        self.bar = beats * pj.PPQ
        self.channels, self.patterns, self.clips, self.autos, self.markers, self.lanes = [], [], [], [], [], []
        self.strips = [pj.strip(0, 'Master', '#aab2c0')]

    # ---- mixer
    def strip(self, name, slots=(), sends=(), volume=0.0, pan=0.0, width=1.0, out=0):
        id = len(self.strips)
        self.strips.append(pj.strip(id, name, None, volume, pan, width, list(slots), [{'to': to, 'db': db} for to, db in sends], out))
        return id

    def master(self, *slots, volume=0.0):
        self.strips[0]['slots'] = list(slots)
        self.strips[0]['volumeDb'] = volume

    # ---- channels and patterns
    def ch(self, name, preset=None, strip=0, volume=0.0, pan=0.0, hole=False, root=60, choke=0, kind=None, **params):
        id = len(self.channels) + 1
        self.channels.append(pj.channel(id, name, preset, kind, params, volume, pan, strip, root, choke, hole))
        return id

    def pat(self, name, bars, parts):
        id = len(self.patterns) + 1
        self.patterns.append(pj.pattern(id, name, bars * self.bar, parts))
        return id

    def lane(self, name):
        if name not in self.lanes:
            self.lanes.append(name)
        return self.lanes.index(name)

    def put(self, lane, pattern, bar, bars=None):
        """Lays a pattern on a lane from a bar on. Longer than the pattern, it repeats."""
        length = bars * self.bar if bars else next(p['len'] for p in self.patterns if p['id'] == pattern)
        self.clips.append(pj.clip(len(self.clips) + 1, self.lane(lane), bar * self.bar, length, {'kind': 'pattern', 'pattern': pattern}))

    def mark(self, bar, name):
        self.markers.append({'at': bar * self.bar, 'name': name})

    # ---- automation
    def auto(self, name, target, bar, points, lane='Automation'):
        """A curve from `bar` on. points: (bars from there, real value, bend). `target` is ('channel', id, param),
        ('strip', id, param) or ('slot', strip, slot, param). The clip is as long as the curve."""
        if target[0] == 'channel':
            ch = self.channels[target[1] - 1]
            lo, hi, log = FIXED[target[2]] if target[2] in FIXED else knob(ch['instrument']['kind'], target[2])
            t = {'of': 'channel', 'id': target[1], 'param': target[2]}
        elif target[0] == 'strip':
            lo, hi, log = FIXED[target[2]]
            t = {'of': 'strip', 'id': target[1], 'param': target[2]}
        else:
            kind = self.strips[target[1]]['slots'][target[2]]['kind']
            lo, hi, log = FIXED[target[3]] if target[3] == 'mix' else knob(kind, target[3])
            t = {'of': 'slot', 'strip': target[1], 'slot': target[2], 'param': target[3]}
        id = len(self.autos) + 1
        pts = [{'t': int(b * self.bar), 'v': along(v, lo, hi, log), 'bend': bend} for b, v, bend in points]
        self.autos.append({'id': id, 'name': name, 'target': t, 'points': pts})
        self.clips.append(pj.clip(len(self.clips) + 1, self.lane(lane), bar * self.bar, max(1, pts[-1]['t']), {'kind': 'automation', 'automation': id}))

    def hush(self, strip, bar, bars=0.5, lane='Silence'):
        """A moment in which nothing sounds: the bus that everything runs through closes for so long, with ramps
        short enough to hear nothing of them and long enough not to click."""
        edge = 0.012 * self.bpm / 60 / self.beats
        self.auto(f'Silence at bar {bar + 1:g}', ('strip', strip, 'volumeDb'), bar, [(0, 0, 0), (edge, -60, 0), (bars - edge, -60, 0), (bars, 0, 0)], lane)

    def build(self):
        return pj.project(self.name, self.bpm, self.channels, self.patterns, self.clips, self.strips, self.lanes, self.autos,
                          sorted(self.markers, key=lambda m: m['at']), self.beats, self.swing, self.key, self.preview)

    def bars(self):
        return max((c['at'] + c['len'] for c in self.clips), default=0) / self.bar


def bars_of(text, bars, **kw):
    """A tune text that must fill exactly so many bars of four quarters: a miscounted bar is caught here."""
    got = length_of(text) / (16 * STEP)
    if abs(got - bars) > 1e-6:
        raise ValueError(f'{got} bars written, {bars} meant: {text[:50]}')
    return tune(text, **kw)


def arp(chords, order=(0, 1, 2, 3, 2, 1, 2, 3), step=STEP, vel=0.7, up=0, accent=4, gate=0.8, steps=16):
    """One bar of broken chord for each chord (a list of pitch names from low to high)."""
    out = []
    for b, chord in enumerate(chords):
        keys = [midi(n) for n in chord]
        for i in range(steps):
            k = keys[order[i % len(order)] % len(keys)]
            out.append(pj.note((b * steps + i) * step, step * gate, k + up, vel * (1.0 if i % accent == 0 else 0.72)))
    return out


def held(chords, bars_each=1, vel=0.7, up=0, gap=40, beats=4):
    """Long chords, one after the other."""
    out, t = [], 0
    for chord in chords:
        length = bars_each * beats * pj.PPQ
        out += [pj.note(t, length - gap, midi(n) + up, vel) for n in chord]
        t += length
    return out


def finish(song, gain, glue=True, ceiling=-1.0):
    """What stands on every master here: the rumble cut away, a light glue, and the limiter that brings the song
    to its loudness. `gain` is found by tools/songs/build.py --master and kept in gains.json."""
    slots = [pj.slot('eq', lowCut=28)]
    if glue:
        slots.append(pj.slot('comp', threshold=-14, ratio=2, attack=0.03, release=0.25, knee=8, makeup=0))
    slots.append(pj.slot('limiter', ceiling=ceiling, gain=gain, release=0.15))
    song.master(*slots)
