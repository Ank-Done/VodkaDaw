"""The measuring and cutting the converter does: where a note begins and ends, what pitch it has, how loud it is,
and where it can repeat without a click. Plain numpy and scipy; no file is written here."""
import math
import re

import numpy as np
import scipy.signal as sg
import soundfile as sf

NOTE = {"c": 0, "d": 2, "e": 4, "f": 5, "g": 7, "a": 9, "b": 11}


def load(path):
    """The file as float frames [n, channels] and its rate."""
    x, sr = sf.read(str(path), dtype="float64", always_2d=True)
    return x, sr


def resample(x, sr, to):
    if sr == to:
        return x
    g = math.gcd(int(sr), int(to))
    return sg.resample_poly(x, to // g, sr // g, axis=0)


def mono(x):
    return x.mean(axis=1) if x.ndim == 2 else x


def midi_of(f):
    return 69.0 + 12.0 * math.log2(f / 440.0)


def hz_of(m):
    return 440.0 * 2.0 ** ((m - 69.0) / 12.0)


def note_in_name(name):
    """The note a file name claims, as (pitch class, key) or None. Names lie about the octave now and then, so
    this is only used to cross-check the measured pitch."""
    stem = re.sub(r"\.(wav|flac|aif+)$", "", name, flags=re.I)
    for m in re.finditer(r"(?<![A-Za-z])([A-Ga-g])([#b]?)(-?\d)(?![0-9A-Za-z])", stem):
        letter, acc, octave = m.group(1).lower(), m.group(2), int(m.group(3))
        pc = NOTE[letter] + (1 if acc == "#" else -1 if acc == "b" else 0)
        return pc % 12, 12 * (octave + 1) + pc
    return None


def env_db(x, sr, win=0.02, hop=0.005):
    """Level over time in dB: the root mean square of `win` seconds, every `hop` seconds."""
    w, h = max(8, int(win * sr)), max(1, int(hop * sr))
    if len(x) < w:  # a stretch shorter than one window is read as one window, the rest silence
        x = np.pad(x, (0, w - len(x)))
    sq = np.concatenate([[0.0], np.cumsum(x * x)])
    starts = np.arange(0, max(1, len(x) - w), h)
    ms = (sq[starts + w] - sq[starts]) / w
    return starts + w // 2, 10.0 * np.log10(ms + 1e-14)


def _k_filter(sr):
    """The two filters of the loudness standard (ITU-R BS.1770) for any rate: how loud a sound seems, not how
    much power it has. Low notes are not pushed up as they would be by a plain level."""
    f0, g, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
    k = math.tan(math.pi * f0 / sr)
    vh, vb = 10 ** (g / 20), (10 ** (g / 20)) ** 0.4996667741545416
    a0 = 1 + k / q + k * k
    b1 = [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0]
    a1 = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    f0, q = 38.13547087602444, 0.5003270373238773
    k = math.tan(math.pi * f0 / sr)
    a0 = 1 + k / q + k * k
    b2 = [1, -2, 1]
    a2 = [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    return (b1, a1), (b2, a2)


def k_weight(x, sr):
    (b1, a1), (b2, a2) = _k_filter(sr)
    return sg.lfilter(b2, a2, sg.lfilter(b1, a1, x, axis=0), axis=0)


def loudness(x, sr, window=None):
    """Loudness in dB of a stretch (the mean of its channels). With `window` seconds: of its loudest stretch that long."""
    k = k_weight(x if x.ndim == 2 else x[:, None], sr)
    p = (k * k).mean(axis=1)
    if window is None or len(p) <= int(window * sr):
        return 10 * math.log10(p.mean() + 1e-14)
    w = int(window * sr)
    sq = np.concatenate([[0.0], np.cumsum(p)])
    return 10 * math.log10(((sq[w:] - sq[:-w]) / w).max() + 1e-14)


def onset(m, sr, below=-46.0):
    """The frame where the note begins: the last quiet moment before the level first comes near its top."""
    at, db = env_db(m, sr, 0.004, 0.001)
    top = db.max()
    loud = int(np.argmax(db > top - 20.0))
    quiet = np.nonzero(db[: loud + 1] < top + below)[0]
    return int(at[quiet[-1]]) if len(quiet) else 0


def tail(m, sr, start, below=-58.0):
    """The frame after which nothing but the room and the hiss is left."""
    at, db = env_db(m, sr, 0.03, 0.005)
    top = db.max()
    floor = max(top + below, np.percentile(db, 2) + 6.0)
    alive = np.nonzero(db > floor)[0]
    return int(min(len(m), at[alive[-1]] + int(0.03 * sr))) if len(alive) else len(m)


def noise_floor(m, sr):
    """How far the hiss of a recording lies under its loudest moment, in dB, read where nothing plays: a stretch
    of 80 ms or more that is quiet and even. None when the recording holds no such stretch (cut close at both
    ends), for then the hiss cannot be told from the note."""
    at, db = env_db(m, sr, 0.02, 0.01)
    if len(db) < 10:
        return None
    top, best = db.max(), None
    for i in range(0, len(db) - 8):
        part = db[i: i + 8]
        if part.max() < top - 35.0 and part.max() - part.min() < 3.0 and part.min() > -110.0:
            level = float(np.median(part))
            best = level if best is None else min(best, level)
    return None if best is None else float(top - best)


def flatten(x, sr, lo, hi, limit=6.0, ref_db=None):
    """Holds the slow level of [lo, hi) steady: a swell or a fading bow inside a loop would be heard as pumping
    each time it comes round. Steady at `ref_db` (the level of a 0.3 s stretch) or, without it, at the median.
    Only the slow level is touched (0.3 s and slower), so vibrato and tremolo stay as played; at most `limit` dB
    either way, eased in over the 0.2 s before `lo`."""
    m = mono(x)
    at, db = env_db(m, sr, 0.3, 0.01)
    inside = (at >= lo) & (at <= hi)
    if inside.sum() < 4:
        return x
    ref = np.median(db[inside]) if ref_db is None else ref_db
    gain = np.clip(ref - db, -limit, limit)
    t = np.arange(len(m))
    g = np.interp(t, at, gain)
    ease = int(0.2 * sr)
    g *= np.clip((t - (lo - ease)) / ease, 0.0, 1.0)
    return x * (10 ** (g / 20))[:, None]


def speaks(m):
    """The frame at which a recording first reaches a third of its top: where the player's check says it speaks."""
    a = np.abs(m)
    return int(np.argmax(a >= a.max() / 3.0)) if len(a) else 0


def body_db(m, sr, at, a=0.12, b=0.40):
    """Plain level in dB of the stretch from `a` to `b` seconds after the note speaks: what the player's check
    compares between neighbouring notes. Where the note is over before `b`, the rest counts as silence, as it
    does in the player: a short note reads lower than a long one that is as loud."""
    lo, hi = at + int(a * sr), at + int(b * sr)
    seg = m[lo:hi]
    return float(10 * np.log10(np.sum(seg * seg) / max(1, hi - lo) + 1e-14))


def as_played(folder, strength, a=0.12, b=0.40):
    """The player's scale test, done on the files: for every second key from the lowest to the highest root, the
    recording the player would take (nearest root of that strength, takes in turn), at the speed it would be played,
    and the level of `a`..`b` seconds of it. Returns [(key, file, dB)]. It shows what no look at single files can:
    a key far from any recording, and a recording turned down alone."""
    import json
    from pathlib import Path
    folder = Path(folder)
    pack = json.loads((folder / "pack.json").read_text("utf-8"))
    zones = [z for z in pack["zones"] if z.get("velLow", 1) <= strength <= z.get("velHigh", 127)]
    roots = sorted({z["root"] for z in zones})
    keys = [z["root"] for z in pack["zones"]]
    out, turn, loaded = [], 0, {}
    for key in range(min(keys), max(keys) + 1, 2):
        r = min(roots, key=lambda x: (abs(x - key), x))
        takes = [z for z in zones if z["root"] == r]
        z = takes[turn % len(takes)]
        turn += 1
        if z["file"] not in loaded:
            x, sr = load(folder / z["file"])
            loaded[z["file"]] = (mono(x), sr)
        m, sr = loaded[z["file"]]
        speed = 2 ** ((key - z["root"] - z.get("fine", 0.0) / 100) / 12)
        lo, hi = int(a * sr * speed), int(b * sr * speed)
        seg = m[lo:hi]
        db = 10 * np.log10(np.sum(seg * seg) / max(1, hi - lo) + 1e-14) + z.get("gainDb", 0.0)
        out.append((key, z["file"], float(db)))
    return out


def stroke_db(x, sr, window=0.075):
    """How loud the stroke of a note is: its loudest 75 ms, wherever they fall, as the ear weighs them. Short and
    plucked notes are made equal by this: what follows the stroke differs from note to note by nature."""
    return float(loudness(x, sr, window))


def loop_dip(m, sr, a, b, seconds=8.0):
    """A note held for `seconds` with its loop going round: how far its level falls under its usual level where
    the loop is joined (from 0.15 s before the join to 0.05 s after it), how far it falls elsewhere in the loop,
    and how far it rises above the usual level, in dB (30 ms at a time). A loop whose end and beginning cancel
    each other where they are joined dips at every turn; a vibrato dips everywhere, which is the playing."""
    turns = int(math.ceil((seconds * sr - b) / (b - a))) + 1
    h = np.concatenate([m[:b]] + [m[a:b]] * max(1, turns))[: int(seconds * sr)]
    at, db = env_db(h, sr, 0.03, 0.01)
    keep = at > a
    at, db = at[keep], db[keep]
    if len(db) < 8:
        return 0.0, 0.0, 0.0
    mid = float(np.median(db))
    phase = (at - a) % (b - a)
    seam = (phase > (b - a) - 0.15 * sr) | (phase < 0.05 * sr)
    at_seam = mid - float(db[seam].min()) if seam.any() else 0.0
    elsewhere = mid - float(db[~seam].min()) if (~seam).any() else 0.0
    return at_seam, elsewhere, float(db.max()) - mid


def hole(m, sr, lo, hi):
    """A hole in a held note between frames `lo` and `hi`: a stretch of 30 ms or more that lies over 12 dB under
    the level around it (the middle level of the 0.8 s around). Returns (seconds, dB down) of the deepest, or None.
    A player's breath that fails for a moment makes one; a note held through it stumbles once."""
    lo, hi = max(0, lo), min(len(m), hi)
    if hi - lo < 0.3 * sr:
        return None
    hop = int(0.005 * sr)
    at, db = env_db(m[lo:hi], sr, 0.01, 0.005)
    around = sg.medfilt(db, 2 * int(0.4 * sr / hop) + 1) if len(db) > 2 * int(0.4 * sr / hop) + 1 else np.full(len(db), np.median(db))
    down = around - db
    deep = down > 12.0
    best, run = None, 0
    for i in range(len(deep) + 1):
        if i < len(deep) and deep[i]:
            run += 1
            continue
        # A window of 10 ms every 5 ms: five in a row are 30 ms.
        if run >= 5:
            j = i - run + int(np.argmax(down[i - run: i]))
            if best is None or down[j] > best[1]:
                best = ((lo + at[j]) / sr, float(down[j]))
        run = 0
    return best


def dips_at_the_join(dip):
    """Whether what `loop_dip` found is a fault of the loop: over 4 dB down where it is joined, and clearly more
    than the note dips anywhere else."""
    return dip[0] > 4.0 and dip[0] > dip[1] + 1.5


class Played:
    """The pack as the player plays it (engine/src/units/instr/multi.rs, `pick`, `neighbour`, `start`), on the
    files: which recording a key takes at a strength and a turn, at which speed, and with `blend` how much of the
    neighbouring recording is mixed in. Only the first `seconds` are made: enough for the stroke."""

    def __init__(self, folder, seconds=0.9):
        import json
        from pathlib import Path
        self.folder = Path(folder)
        self.pack = json.loads((self.folder / "pack.json").read_text("utf-8"))
        self.seconds = seconds
        self.sounds = {}
        self.zones = self.pack["zones"]
        keys = [z["root"] for z in self.zones]
        self.lo, self.hi = min(keys), max(keys)

    def _sound(self, z):
        if z["file"] not in self.sounds:
            x, sr = load(self.folder / z["file"])
            self.sounds[z["file"]] = (mono(x), sr)
        return self.sounds[z["file"]]

    def _layer(self, strength):
        return [z for z in self.zones if z.get("velLow", 1) <= strength <= z.get("velHigh", 127)]

    def _takes(self, zones, root):
        return [z for z in zones if z["root"] == root]

    def turns(self, strength):
        zones = self._layer(strength)
        return max(len(self._takes(zones, r)) for r in {z["root"] for z in zones})

    def note(self, key, strength, turn=0, blend=0.0):
        zones = self._layer(strength)
        roots = sorted({z["root"] for z in zones})
        ra = min(roots, key=lambda r: (abs(r + self._fine(zones, r) - key), r))
        ta = self._takes(zones, ra)
        a = ta[turn % len(ta)]
        parts = [(a, 1.0)]
        off = key - (a["root"] + a.get("fine", 0.0) / 100)
        if blend > 0 and abs(off) >= 0.5:
            beyond = [r for r in roots if (r > ra if off > 0 else r < ra)]
            if beyond:
                rb = min(beyond, key=lambda r: abs(r - ra))
                tb = self._takes(zones, rb)
                b = tb[turn % len(tb)]
                t = off / ((b["root"] + b.get("fine", 0.0) / 100) - (a["root"] + a.get("fine", 0.0) / 100))
                share = float(np.clip((t - (0.5 - 0.5 * blend)) / blend, 0.0, 1.0))
                if share > 0.01:
                    parts = [(a, math.cos(share * math.pi / 2)), (b, math.sin(share * math.pi / 2))]
        out, rate = None, None
        for z, share in parts:
            m, sr = self._sound(z)
            speed = 2 ** ((key - z["root"] - z.get("fine", 0.0) / 100) / 12)
            pos = np.arange(int(self.seconds * sr)) * speed
            y = np.interp(pos, np.arange(len(m)), m, right=0.0) * share * 10 ** (z.get("gainDb", 0.0) / 20)
            out, rate = (y if out is None else out + y), sr
        return out, rate

    @staticmethod
    def _fine(zones, root):
        return next(z.get("fine", 0.0) for z in zones if z["root"] == root) / 100

    def strokes(self, strength, blend=0.0):
        """{key: [stroke in dB for each turn]} for every key from the lowest to the highest recording."""
        n = self.turns(strength)
        return {key: [stroke_db(*self.note(key, strength, t, blend)) for t in range(n)] for key in range(self.lo, self.hi + 1)}


def stroke_steps(strokes):
    """From `Played.strokes`: the largest step between two neighbouring keys (same turn), where, and the largest
    difference between the takes of one key, where."""
    keys = sorted(strokes)
    step, at = 0.0, None
    for k1, k2 in zip(keys, keys[1:]):
        for t, (x, y) in enumerate(zip(strokes[k1], strokes[k2])):
            if abs(y - x) > step:
                step, at = abs(y - x), (k1, k2, t)
    spread, where = 0.0, None
    for k in keys:
        d = max(strokes[k]) - min(strokes[k])
        if d > spread:
            spread, where = d, k
    return step, at, spread, where


def worst_step(played):
    """The largest difference in dB between two neighbouring notes of `as_played`, and the two notes."""
    if len(played) < 2:
        return 0.0, None
    i = max(range(len(played) - 1), key=lambda i: abs(played[i + 1][2] - played[i][2]))
    return abs(played[i + 1][2] - played[i][2]), (played[i], played[i + 1])


def cents_player(x, rate, should_hz):
    """The player's own check of pitch (app/desk/examples/packcheck.rs, `cents_off`), line for line: the stretch
    is laid over itself a few waves later, then many waves later; the shift that fits best says how long a wave
    is. Cents off `should_hz`, or None when the stretch does not repeat."""
    x = np.asarray(x, dtype=np.float64)
    wave = rate / should_hz

    def best(middle, spread):
        a, b = int(math.floor(middle * (1 - spread))), int(math.ceil(middle * (1 + spread))) + 1
        n = min(len(x) - (b + 2), 8192)
        if n < 256:
            return None
        first = max(a, 2) - 1
        lags = np.arange(first, b + 2)
        head = x[:n]
        aa = float(np.dot(head, head)) + 1e-12
        fits = np.array([np.dot(head, x[lag: lag + n]) / math.sqrt(aa * (float(np.dot(x[lag: lag + n], x[lag: lag + n])) + 1e-12)) for lag in lags])
        if len(fits) < 3:
            return None
        k = 1 + int(np.argmax(fits[1:-1]))
        l, mid, r = fits[k - 1], fits[k], fits[k + 1]
        den = l - 2 * mid + r
        fine = 0.5 * (l - r) / den if abs(den) > 1e-9 else 0.0
        return first + k + max(-1.0, min(1.0, fine)), mid

    few = max(1.0, math.ceil(48.0 / wave))
    got = best(few * wave, 0.06)
    if got is None:
        return None
    found = got[0] / few
    many = max(few, math.ceil(700.0 / found))
    got = best(many * found, min(0.45 / many, 0.06))
    if got is None or got[1] <= 0.5:
        return None
    return float(-1200.0 * math.log2(got[0] / many / wave))


def player_worst(m, sr, spoke, hz):
    """The player's pitch reading taken from five moments around where its check takes it. On a note that bends
    or cracks as it starts, the reading jumps with a few milliseconds; the worst of them (cents) is what counts."""
    worst = None
    for off in (0.06, 0.08, 0.10, 0.12, 0.14):
        c = cents_player(m[spoke + int(off * sr): spoke + int((off + 0.35) * sr)], sr, hz)
        if c is not None and (worst is None or abs(c) > abs(worst)):
            worst = c
    return worst


def bends_at(m, sr, start, hz, limit=20.0):
    """The frame from which a note that is played once is no longer on its pitch (two readings of 40 ms in a
    row more than `limit` cents off), or None. Short notes of reeds and brass often end sharp or flat as the
    breath stops; that end is better faded away than kept."""
    w, hop = int(0.04 * sr), int(0.02 * sr)
    off = 0
    for p in range(start, len(m) - w, hop):
        k = track_period(m, sr, p, p + w, hz)
        if k is not None and abs(k - midi_of(hz)) * 100 > limit:
            off += 1
            if off == 2:
                return p - hop
        else:
            off = 0
    return None


def corner(x, sr, skip=0.3):
    """The player's check for clicks (`corner_at`): how many times harder the sharpest 10 ms bends than the 10 ms
    stretches around it, and when (seconds). A click reads above 4; what lies 50 dB under the loudest is not heard."""
    x = np.asarray(x[int(skip * sr):], dtype=np.float64)
    if len(x) < sr // 10:
        return 0.0, 0.0
    bend = np.abs(x[2:] - 2 * x[1:-1] + x[:-2])
    n = max(8, sr // 100)
    tops = np.array([bend[i: i + n].max() for i in range(0, len(bend), n)])
    if len(tops) < 5:
        return 0.0, 0.0
    loudest = tops.max()
    around = np.maximum.reduce([tops[:-4], tops[1:-3], tops[3:-1], tops[4:], np.full(len(tops) - 4, max(loudest * 0.003, 1e-7))])
    ratio = tops[2:-2] / around
    k = int(np.argmax(ratio))
    return float(ratio[k]), skip + (k + 2) * n / sr


def rise_time(m, sr, drop=6.0):
    """Seconds from the start until the level first comes within `drop` dB of its top."""
    at, db = env_db(m, sr, 0.02, 0.005)
    return float(at[int(np.argmax(db > db.max() - drop))] / sr) if len(db) else 0.0


# ---------------------------------------------------------------- pitch

def _cmndf(frame, w, tmax):
    """YIN's difference function, normalised: near 0 at the lag of one period."""
    x = frame[: w + tmax]
    n = 1 << int(math.ceil(math.log2(len(x) + w)))
    acf = np.fft.irfft(np.fft.rfft(x, n) * np.conj(np.fft.rfft(x[:w], n)), n)[: tmax + 1]
    sq = np.concatenate([[0.0], np.cumsum(x * x)])
    d = sq[w] + (sq[np.arange(tmax + 1) + w] - sq[np.arange(tmax + 1)]) - 2.0 * acf
    c = np.ones(tmax + 1)
    run = np.cumsum(d[1:])
    c[1:] = d[1:] * np.arange(1, tmax + 1) / np.maximum(run, 1e-12)
    return c


def _dip(c, lo, hi, thresh=0.12):
    """The lag of the first clear dip between `lo` and `hi`, between the samples."""
    seg = c[lo:hi]
    under = np.nonzero(seg < thresh)[0]
    if len(under):
        t = lo + int(under[0])
        while t + 1 < hi and c[t + 1] < c[t]:
            t += 1
    else:
        t = lo + int(np.argmin(seg))
    if 1 <= t < len(c) - 1:
        a, b, d = c[t - 1], c[t], c[t + 1]
        den = a - 2 * b + d
        if den > 1e-12:
            return t + 0.5 * (a - d) / den, float(b)
    return float(t), float(c[t])


def yin(m, sr, at, fmin=24.0, fmax=4400.0):
    """(Hz, how unsure: 0 is a clean period) at frame `at`."""
    tmax = int(sr / fmin)
    w = max(tmax, 1024)
    frame = m[at: at + w + tmax]
    if len(frame) < w + tmax:
        tmax = max(8, (len(frame) - 64) // 2)
        w = tmax
        if tmax < 16:
            return 0.0, 1.0
        frame = m[at: at + w + tmax]
    c = _cmndf(frame, w, tmax)
    lag, depth = _dip(c, max(2, int(sr / fmax)), tmax)
    return (sr / lag if lag > 0 else 0.0), depth


def harmonic_hz(m, sr, at, f0, most=8):
    """A finer pitch near `f0` from the spectrum: each of the first harmonics says where the fundamental is, and
    the strong ones count more."""
    n = 4096
    while n < 10 * sr / f0 and n < 65536:
        n *= 2
    seg = m[at: at + n]
    if len(seg) < n // 2:
        return f0
    win = np.hanning(len(seg))
    pad = 4 * n
    mag = np.abs(np.fft.rfft(seg * win, pad)) + 1e-12
    hz_bin = sr / pad
    got, weight = [], []
    for h in range(1, most + 1):
        target = h * f0
        if target > min(0.45 * sr, 6000.0):
            break
        lo, hi = int(target * 0.965 / hz_bin), int(target * 1.035 / hz_bin) + 2
        if hi >= len(mag) - 1 or hi - lo < 3:
            break
        k = lo + int(np.argmax(mag[lo:hi]))
        if k <= lo or k >= hi - 1:
            continue  # no peak of its own in the stretch
        a, b, d = np.log(mag[k - 1]), np.log(mag[k]), np.log(mag[k + 1])
        den = a - 2 * b + d
        peak = k + (0.5 * (a - d) / den if abs(den) > 1e-12 else 0.0)
        got.append(peak * hz_bin / h)
        weight.append(mag[k])
    if not got:
        return f0
    got, weight = np.array(got), np.array(weight)
    order = np.argsort(got)
    cum = np.cumsum(weight[order])
    return float(got[order][np.searchsorted(cum, cum[-1] / 2)])


def pitch(m, sr, lo, hi, name=None, most=8):
    """The pitch of the stretch [lo, hi) as (key with fraction, how unsure, how it was found).
    `name`: what the file name claims (pitch class, key); used only when the measurement finds another note."""
    span = hi - lo
    points = [lo + int(span * t) for t in np.linspace(0.0, 0.85, 9)] if span > 2048 else [lo]
    found = [yin(m, sr, p) for p in points]
    good = [(f, d) for f, d in found if f > 0]
    if not good:
        return None, 1.0, "none"
    best = sorted(good, key=lambda fd: fd[1])[: max(3, len(good) * 2 // 3)]
    f0 = float(np.median([f for f, _ in best]))
    unsure = float(np.median([d for _, d in best]))
    how = "measured"
    if name is not None:
        pc = name[0]
        off = (midi_of(f0) - pc + 6) % 12 - 6
        if abs(off) > 0.7:
            # The measurement landed on another note than the name says. Look for the named note in every
            # octave and keep the measurement only if no octave of the name fits better.
            # A wave that repeats every period also repeats every two periods, so every octave below the true
            # one fits as well: among the octaves that fit, the highest is the note.
            octaves = []
            for key in range(pc + 12, 109, 12):
                target = hz_of(key)
                fits = []
                for p in points:
                    tmax = int(sr / (target * 0.94)) + 2
                    w = max(1024, 4 * tmax)
                    frame = m[p: p + w + tmax]
                    if len(frame) < w + tmax:
                        continue
                    c = _cmndf(frame, w, tmax)
                    lag, depth = _dip(c, max(2, int(sr / (target * 1.06))), tmax, thresh=-1.0)
                    fits.append((sr / lag, depth))
                if fits:
                    octaves.append((float(np.median([f for f, _ in fits])), float(np.median([d for _, d in fits]))))
            best_fit = None
            if octaves:
                least = min(d for _, d in octaves)
                best_fit = [o for o in octaves if o[1] <= least + 0.08][-1]
            if best_fit and best_fit[1] < min(0.35, unsure + 0.15):
                f0, unsure, how = best_fit[0], best_fit[1], "by-name"
            else:
                how = "name-differs"
    fine = [harmonic_hz(m, sr, p, f0, most) for p in points]
    fine = [f for f in fine if abs(1200 * math.log2(f / f0)) < 60]
    if fine:
        f0 = float(np.median(fine))
    return midi_of(f0), unsure, how


def pitch_region(m, sr, loop=None):
    """The stretch whose pitch is the note's pitch: the loop of a held note (it is what goes on sounding), else
    from just after the start until the note has fallen 20 dB."""
    if loop is not None:
        return int(loop[0]), int(loop[1])
    at, db = env_db(m, sr, 0.02, 0.005)
    top = int(np.argmax(db))
    lo = int(at[top]) if at[top] < 0.05 * sr else int(onset(m, sr) + 0.02 * sr)
    under = np.nonzero(db[top:] < db[top] - 20.0)[0]
    hi = int(at[top + under[0]]) if len(under) else len(m) - int(0.02 * sr)
    hi = max(hi, lo + int(0.08 * sr))
    return lo, min(hi, len(m))


def _mean_key(keys, weights):
    """The mean pitch of a track, the loud moments counting more; stray points are left out."""
    keys, weights = np.array(keys), np.array(weights)
    ok = np.abs(keys - np.median(keys)) < 0.8
    if ok.sum() < max(1, len(keys) // 3):
        return None
    return float(np.sum(keys[ok] * weights[ok]) / np.sum(weights[ok]))


def _centres(lo, hi, sr):
    """The moments at which a track is read, the same for both ways of measuring: every 12 ms, 160 at most."""
    if hi - lo < 0.02 * sr:
        return [(lo + hi) // 2]
    return list(np.linspace(lo, hi, int(min(160, max(3, (hi - lo) / (0.012 * sr))))).astype(int))


def _weight(m, sr, c):
    """How much a moment counts: the power of the 30 ms around it."""
    h = int(0.015 * sr)
    seg = m[max(0, c - h): c + h]
    return float(np.mean(seg * seg)) + 1e-12 if len(seg) else 1e-12


def track_harmonic(m, sr, lo, hi, guess_hz, most=8):
    """The note's pitch as a key with fraction: the positions of the harmonics, followed along the stretch and
    averaged. Vibrato and a pitch that settles make single readings differ by tens of cents; the average does not."""
    n = 4096
    while n < 10 * sr / guess_hz and n < 65536:
        n *= 2
    keys, weights = [], []
    for c in _centres(lo, hi, sr):
        p = min(max(0, c - n // 2), max(0, len(m) - n))
        f = harmonic_hz(m, sr, p, guess_hz, most)
        if abs(1200 * math.log2(f / guess_hz)) < 90 and f != guess_hz:
            keys.append(midi_of(f))
            weights.append(_weight(m, sr, c))
    return _mean_key(keys, weights) if keys else None


def _best_lag(m, p, w, lags):
    """The shift among `lags` at which the w frames from p lie best on themselves, between the samples."""
    a = m[p: p + w]
    lags = lags[p + lags + w <= len(m)]
    if len(lags) < 3 or len(a) < w:
        return None
    na = np.linalg.norm(a) + 1e-12
    score = np.array([np.dot(a, m[p + lag: p + lag + w]) / (na * (np.linalg.norm(m[p + lag: p + lag + w]) + 1e-12)) for lag in lags])
    k = int(np.argmax(score))
    if not 0 < k < len(lags) - 1:
        return None
    y0, y1, y2 = score[k - 1], score[k], score[k + 1]
    den = y0 - 2 * y1 + y2
    return lags[k] + (0.5 * (y0 - y2) / den if abs(den) > 1e-12 else 0.0)


def track_period(m, sr, lo, hi, guess_hz):
    """The same pitch found another way, for the checks: how far the wave must be shifted to lie on itself again.
    First by one period (roughly), then by as many periods as fill 20 ms (finely). Knows nothing of spectra."""
    t = sr / guess_hz
    many = max(1, int(math.ceil(0.02 * sr / t)))
    w = int(max(4 * t, 0.03 * sr))
    need = w + int(many * t * 1.07) + 4
    keys, weights = [], []
    for c in _centres(lo, hi, sr):
        p = min(max(0, c - need // 2), len(m) - need)
        if p < 0:
            return None
        spread = max(2, int(math.ceil(0.06 * t)))
        one = _best_lag(m, p, w, np.arange(max(2, int(t) - spread), int(t) + spread + 2))
        if one is None:
            continue
        lag = one
        if many > 1:
            # Less than half a period to either side, or the wave would be matched one period too early or late.
            half = max(2, int(0.45 * one))
            lag = _best_lag(m, p, w, np.arange(int(round(many * one)) - half, int(round(many * one)) + half + 1))
            if lag is None:
                continue
        keys.append(midi_of(sr * many / lag))
        weights.append(_weight(m, sr, c))
    return _mean_key(keys, weights) if keys else None


# ---------------------------------------------------------------- loops

def _features(m, sr, f0, lo, hi, hop):
    """Per moment: level, the shape of the spectrum, and how far the pitch is from its mean (the vibrato)."""
    n = 2048 if f0 > 150 else 4096
    while n < 6 * sr / f0:
        n *= 2
    frames = np.arange(lo, hi - n, hop)
    if len(frames) < 8:
        return None
    win = np.hanning(n)
    spec = np.abs(np.fft.rfft(np.stack([m[f: f + n] for f in frames]) * win, axis=1)) + 1e-9
    level = 10 * np.log10((spec ** 2).sum(axis=1))
    edges = np.unique(np.geomspace(max(2, f0 * 0.7 * n / sr), len(spec[0]) - 1, 25).astype(int))
    bands = np.stack([spec[:, a:b].mean(axis=1) for a, b in zip(edges[:-1], edges[1:])], axis=1)
    shape = 20 * np.log10(bands) - level[:, None] / 1.0
    shape -= shape.mean(axis=1, keepdims=True)
    # The strongest of the first harmonics carries the vibrato well.
    hz_bin = sr / n
    total = [spec[:, max(1, int(h * f0 * 0.94 / hz_bin)): int(h * f0 * 1.06 / hz_bin) + 2].max(axis=1).mean() for h in range(1, 5) if h * f0 * 1.06 < 0.45 * sr]
    h = 1 + int(np.argmax(total)) if total else 1
    a, b = max(1, int(h * f0 * 0.94 / hz_bin)), int(h * f0 * 1.06 / hz_bin) + 2
    k = a + np.argmax(spec[:, a:b], axis=1)
    k = np.clip(k, 1, spec.shape[1] - 2)
    rows = np.arange(len(frames))
    la, lb, lc = np.log(spec[rows, k - 1]), np.log(spec[rows, k]), np.log(spec[rows, k + 1])
    den = la - 2 * lb + lc
    peak = k + np.where(np.abs(den) > 1e-9, 0.5 * (la - lc) / den, 0.0)
    cents = 1200 * np.log2(np.maximum(peak * hz_bin / (h * f0), 1e-6))
    cents -= np.median(cents)
    return frames + n // 2, level, shape, cents


def _ncc(a, b):
    return float(np.dot(a, b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-12))


def find_loop(m, sr, f0, start, end, shortest, longest):
    """The stretch [a, b) of `m` that can repeat: level, colour, pitch and the direction of the vibrato agree at
    both ends, and the wave itself lines up. Returns None when the note is too short or never settles."""
    hop = int(0.01 * sr)
    got = _features(m, sr, f0, start, end, hop)
    if got is None:
        return None
    at, level, shape, cents = got
    n = len(at)
    d_cents = np.gradient(cents)
    d_level = np.gradient(level)
    lmin, lmax = int(shortest * sr / hop), int(longest * sr / hop)
    if n < lmin + 2:
        lmin = max(int(0.45 * sr / hop), n * 2 // 3)
        if n < lmin + 2:
            return None
    best = []
    for i in range(0, n - lmin):
        j = np.arange(i + lmin, min(n, i + lmax + 1))
        if not len(j):
            break
        cost = (1.2 * np.abs(level[j] - level[i]) + 0.6 * np.abs(shape[j] - shape[i]).mean(axis=1) + 0.12 * np.abs(cents[j] - cents[i])
                + 0.5 * np.abs(d_cents[j] - d_cents[i]) + 2.0 * np.abs(d_level[j] - d_level[i]))
        seconds = (j - i) * hop / sr
        cost = cost - 0.9 * np.minimum(seconds, longest) + 0.5 * (at[j] - start) / sr
        k = int(np.argmin(cost))
        best.append((float(cost[k]), i, int(j[k])))
    best.sort()
    picked = []
    for c, i, j in best:
        if all(abs(i - pi) > 4 or abs(j - pj) > 4 for _, pi, pj in picked):
            picked.append((c, i, j))
        if len(picked) == 8:
            break
    period = sr / f0
    w = int(min(max(4 * period, 0.02 * sr), 0.08 * sr))
    reach = int(1.2 * period) + 2
    out = None
    for c, i, j in picked:
        a, b0 = int(at[i]), int(at[j])
        if a - w < 0 or b0 + reach + w >= len(m):
            continue
        ref = m[a - w: a + w]
        scores = [(_ncc(ref, m[b0 + d - w: b0 + d + w]), d) for d in range(-reach, reach + 1)]
        r, d = max(scores)
        total = c - 3.0 * r
        if out is None or total < out[0]:
            out = (total, a, b0 + d, r, c)
    if out is None:
        return None
    _, a, b, r, c = out
    return dict(a=a, b=b, match=r, cost=c, level_step=float(level[min(n - 1, np.searchsorted(at, b))] - level[np.searchsorted(at, a)]))


def bake_loop(x, a, b, sr):
    """Makes [a, b) repeat without a seam: the last stretch before `b` turns into the stretch before `a`, so that
    after `b` the wave goes on exactly as it does after `a`. Returns the sound cut after the loop."""
    fade = int(np.clip(0.12 * (b - a), 0.03 * sr, 0.2 * sr))
    fade = max(16, min(fade, a - 8, (b - a) // 2))
    m = mono(x)
    r = max(0.0, min(1.0, _ncc(m[b - fade: b], m[a - fade: a])))
    t = (np.arange(fade) + 1.0) / fade
    # Two stretches that agree add like one (straight fade); two that do not need more of each to keep the level.
    norm = np.sqrt(t * t + (1 - t) * (1 - t) + 2 * r * t * (1 - t))
    gin, gout = t / norm, (1 - t) / norm
    y = x[: b + 32].copy()
    y[b - fade: b] = x[b - fade: b] * gout[:, None] + x[a - fade: a] * gin[:, None]
    y[b: b + 32] = x[a: a + 32]  # what a reader that looks past the end finds: the loop's own beginning
    return y, fade, r


def fade_out(x, frames, power=2.0):
    frames = min(frames, len(x))
    if frames > 1:
        t = np.linspace(1.0, 0.0, frames) ** power
        x[-frames:] *= t[:, None]
    return x


def fade_in(x, frames):
    frames = min(frames, len(x))
    if frames > 1:
        x[:frames] *= np.linspace(0.0, 1.0, frames)[:, None]
    return x
