"""Building a VodkaDaw project as plain data, the way engine/src/model.rs describes it, and running the render tool.
Songs and checks are written against these few functions, so that a song reads as music and not as JSON."""
import json, os, subprocess, zipfile

PPQ = 960
STEP = 240
HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.normpath(os.path.join(HERE, '..', '..', '..'))
OUT = os.path.join(ROOT, 'out', 'sounds')
RR = os.path.join(ROOT, 'out', 'sounds-target', 'debug', 'rr.exe')
PALETTE = ['#e5736b', '#e59a52', '#d9c24e', '#9fca5a', '#5cc48d', '#4fc3c0', '#58a9e6', '#7b8ff0', '#a882ec', '#d47fd8', '#e77aa8', '#aab2c0']

_presets = None


def presets():
    """All presets of presets/*.json by id."""
    global _presets
    if _presets is None:
        _presets = {}
        folder = os.path.join(ROOT, 'presets')
        for name in sorted(os.listdir(folder)):
            if name.endswith('.json'):
                for p in json.load(open(os.path.join(folder, name), encoding='utf-8')):
                    _presets[p['id']] = p
    return _presets


_before = None


def levels_before():
    """The `level` each preset had when the songs were balanced."""
    global _before
    if _before is None:
        path = os.path.join(HERE, '..', 'levels-before-round-2.json')
        _before = json.load(open(path)) if os.path.exists(path) else {}
    return _before


def strip(id, name, color=None, volume=0.0, pan=0.0, width=1.0, slots=None, sends=None, out=0):
    return {'id': id, 'name': name, 'color': color or PALETTE[id % 12], 'volumeDb': volume, 'pan': pan, 'width': width,
            'mute': False, 'solo': False, 'slots': slots or [], 'sends': sends or [], 'out': out}


def slot(kind, mix=1.0, listens=None, **params):
    s = {'kind': kind, 'params': {k: float(v) for k, v in params.items()}, 'on': True, 'mix': mix}
    if listens is not None:
        s['listens'] = listens
    return s


def channel(id, name, preset=None, kind=None, params=None, volume=0.0, pan=0.0, strip=0, root=60, choke=0, hole=False, color=None):
    """A channel from a preset of the program (its knobs are copied, as the browser does) or from a bare instrument."""
    knobs = {}
    if preset:
        p = presets()[preset]
        kind, knobs = p['kind'], dict(p['params'])
        # The songs were balanced with the presets' levels of before round 2 (27 December), when the quiet families
        # were brought up. A song keeps its balance: its channel takes back what its preset gained.
        was = levels_before().get(preset)
        if was is not None and 'level' not in (params or {}):
            volume = round(volume + was - p['params'].get('level', 0.0), 2)
    knobs.update(params or {})
    ins = {'kind': kind, 'params': {k: float(v) for k, v in knobs.items()}}
    if preset:
        ins['preset'] = preset
    return {'id': id, 'name': name, 'color': color or PALETTE[(id - 1) % 12], 'instrument': ins, 'volumeDb': volume, 'pan': pan,
            'mute': False, 'solo': False, 'strip': strip, 'root': root, 'choke': choke, 'hole': hole}


def note(t, d, n, v=0.8, p=0.0, glide=False):
    out = {'t': int(round(t)), 'd': max(1, int(round(d))), 'n': int(n), 'v': round(float(min(1.0, max(0.01, v))), 3)}
    if p:
        out['p'] = round(float(p), 3)
    if glide:
        out['glide'] = True
    return out


def project(name, bpm, channels, patterns, clips, mixer=None, lanes=None, automations=None, markers=None, beats=4, swing=0.0, key=None, preview=0):
    mixer = mixer or [strip(0, 'Master', '#aab2c0')]
    lane_count = max([c['lane'] for c in clips] + [7]) + 1
    names = lanes or []
    return {'format': 1, 'name': name, 'by': '', 'bpm': bpm, 'beatsPerBar': beats, 'swing': swing, 'key': key, 'channels': channels,
            'patterns': patterns, 'playlist': {'lanes': [{'name': names[i] if i < len(names) else '', 'mute': False} for i in range(lane_count)], 'clips': clips},
            'automations': automations or [], 'mixer': mixer, 'markers': markers or [], 'samples': [], 'game': {'previewBar': preview}}


def pattern(id, name, length, parts, color=None):
    return {'id': id, 'name': name, 'color': color or PALETTE[(id + 5) % 12], 'len': int(length),
            'parts': {str(k): sorted(v, key=lambda n: (n['t'], n['n'])) for k, v in parts.items() if v}}


def clip(id, lane, at, length, what, start=0):
    return {'id': id, 'lane': lane, 'at': int(at), 'len': int(length), 'from': int(start), 'mute': False, 'what': what}


def write_json(p, path):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'w', encoding='utf-8', newline='\n') as f:
        json.dump(p, f, ensure_ascii=False, separators=(',', ':'))


def write_vodkadaw(p, path):
    """The project file of the program: a zip without compression that holds project.json."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with zipfile.ZipFile(path, 'w', zipfile.ZIP_STORED) as z:
        info = zipfile.ZipInfo('project.json', date_time=(2026, 12, 27, 0, 0, 0))
        z.writestr(info, json.dumps(p, ensure_ascii=False, indent=1))


def run(*args):
    done = subprocess.run([RR, *args], capture_output=True, text=True)
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip() or done.stdout.strip())
    return done.stdout.strip()


def render_jobs(jobs, threads=3):
    """jobs: list of dicts {project: path, out: path, only?, range?, rate?}. Plays them all into wave files."""
    os.makedirs(OUT, exist_ok=True)
    path = os.path.join(OUT, f'jobs-{os.getpid()}.json')
    json.dump(jobs, open(path, 'w'))
    try:
        return run('batch', path, str(threads))
    finally:
        os.remove(path)


def flatten(p):
    """Every note of the song at its place in time: {channel id: [(tick, length, key, velocity)]}, as the engine
    reads clips (a pattern shorter than its clip repeats, a clip may start inside its pattern)."""
    pats = {x['id']: x for x in p['patterns']}
    out = {}
    for c in p['playlist']['clips']:
        if c['what']['kind'] != 'pattern' or c['mute']:
            continue
        pat = pats[c['what']['pattern']]
        first = (c['from'] // pat['len']) * pat['len']
        for ch, notes in pat['parts'].items():
            rounds = range(first, c['from'] + c['len'], pat['len'])
            for base in rounds:
                for n in notes:
                    local = base + n['t'] - c['from']
                    if 0 <= local < c['len']:
                        out.setdefault(int(ch), []).append((c['at'] + local, min(n['d'], c['len'] - local), n['n'], n['v']))
    return {k: sorted(v) for k, v in out.items()}
