"""Checks every preset by playing it into a file and measuring: loudness against its group, clipping, hum, clicks,
the length of its tail, and what its kind promises (a bass has its fundamental, a pad opens slowly, a pluck stops).

    python tools/songs/look/presets.py            check and print what is wrong
    python tools/songs/look/presets.py --level    set each preset's `level` so that its group is even, then check

Nothing is played aloud. The report is out/sounds/presets/report.json."""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'lib'))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import project as pj
import sound as so
from presetfile import load_all, save

WORK = os.path.join(pj.OUT, 'presets')
# Loudest tenth of a second of one note at velocity 0.8, in LUFS: the ear adds up about that long, so a short pluck
# and a held string of the same number sound alike. Chords add about 6 dB, a full mix more.
TARGET = {'bass': -16.0, 'lead': -18.0, 'pad': -20.0, 'pluck': -19.0, 'keys': -19.0, 'bell': -19.0, 'organ': -19.0, 'choir': -20.0,
          'brass': -18.0, 'strings': -19.0, 'fx': -17.0}
# Drums are heard by their role in the kit, so each role is one group. Their hits are over in a few hundredths of a
# second: the loudest 0.03 s is measured, or a closed hat would have to peak far above an open one to read the same.
ROLE = {0: 'low', 1: 'low', 2: 'mid', 3: 'mid', 9: 'mid', 12: 'mid', 4: 'click', 13: 'click', 11: 'click', 5: 'high', 6: 'high', 7: 'high',
        10: 'high', 14: 'high', 17: 'high', 8: 'crash', 15: 'boom', 16: 'boom'}
DRUM_TARGET = {'low': -10.0, 'mid': -11.0, 'click': -18.0, 'high': -20.0, 'crash': -16.0}
HOLD = {'bass': 1.0, 'lead': 2.0, 'pad': 4.0, 'pluck': 2.0, 'keys': 2.0, 'bell': 2.0, 'organ': 2.0, 'choir': 3.0, 'brass': 2.0, 'strings': 3.0, 'fx': 4.0}
TAIL = {'bass': 1.5, 'lead': 1.5, 'pad': 6.0, 'pluck': 2.5, 'keys': 3.0, 'bell': 7.0, 'organ': 1.5, 'choir': 5.0, 'brass': 2.0, 'strings': 4.0, 'fx': 6.0, 'kits': 4.5}


def group_of(group, p):
    if p['kind'] == 'drum' and group == 'kits':
        return 'drum-' + ROLE[int(p['params'].get('model', 0))]
    return group


def target_of(g):
    return DRUM_TARGET[g[5:]] if g.startswith('drum-') else TARGET[g]


def one_note(p, key, seconds):
    ch = pj.channel(1, p['name']['en'], kind=p['kind'], params=p['params'])
    ticks = int(seconds * 2 * pj.PPQ)   # 120 bpm: a beat is half a second
    pat = pj.pattern(1, 'one', ticks, {1: [pj.note(0, ticks, key, 0.8)]})
    return pj.project(p['id'], 120, [ch], [pat], [pj.clip(1, 0, 0, ticks, {'kind': 'pattern', 'pattern': 1})])


def play(items):
    os.makedirs(WORK, exist_ok=True)
    jobs = []
    for group, _, p in items:
        drum = p['kind'] == 'drum'
        key = 36 if group == 'bass' and not drum else 60
        for tag, seconds in (('long', 0.25 if drum and group == 'kits' else HOLD.get(group, 2.0)), ('short', 0.2)):
            base = os.path.join(WORK, f"{p['id']}.{tag}")
            pj.write_json(one_note(p, key, seconds), base + '.json')
            jobs.append({'project': base + '.json', 'out': base + '.wav'})
    pj.render_jobs(jobs)


def window_loudness(x, rate, seconds):
    return so.loudest(x, rate, seconds)


def fall_time(env, from_frame, floor):
    """Seconds (5 ms frames) from a frame until the sound stays under the floor."""
    over = np.nonzero(env[from_frame:] > floor)[0]
    return 0.0 if len(over) == 0 else (over[-1] + 1) * 0.005


def partial_db(mono, rate, hz):
    n = len(mono)
    spec = np.abs(np.fft.rfft(mono * np.hanning(n)))
    f = np.fft.rfftfreq(n, 1 / rate)
    m = (f > hz * 0.94) & (f < hz * 1.06)
    return 20 * np.log10(max(spec[m].max() if m.any() else 0, 1e-12))


def measure(group, p):
    drum = p['kind'] == 'drum'
    g = group_of(group, p)
    kit = g.startswith('drum-')
    hold = 0.25 if kit else HOLD.get(group, 2.0)
    x, rate = so.read(os.path.join(WORK, p['id'] + '.long.wav'))
    s, _ = so.read(os.path.join(WORK, p['id'] + '.short.wav'))
    mono = x.mean(axis=1)
    env = so.envelope(x, rate)
    peak = float(np.abs(x).max())
    r = {'id': p['id'], 'group': g, 'lufs': window_loudness(x, rate, 0.03 if kit else 0.1), 'peakDb': float(so.db(peak)),
         'truePeakDb': so.true_peak(x), 'seconds': len(x) / rate}
    bad = []
    if r['truePeakDb'] > -3.0:
        bad.append(f"peak {r['truePeakDb']:.1f} dB leaves no room")
    off = int(hold / 0.005)
    r['tail'] = fall_time(env, min(off, len(env) - 1), peak * 0.001)
    r['shortTail'] = fall_time(so.envelope(s, rate), int(0.2 / 0.005), float(np.abs(s).max()) * 0.001)
    if max(r['tail'], r['shortTail']) > (6.5 if g == 'drum-crash' else TAIL.get(group, 4.0)):
        bad.append(f"tail {max(r['tail'], r['shortTail']):.1f} s")
    if len(x) / rate > hold + 19.0:
        bad.append('never ends')
    # Hum: something left standing still, or a steady push below what can be heard.
    late = mono[len(mono) * 3 // 4:]
    # Weighted towards its middle, so that a low note cut in the middle of a wave does not read as an offset.
    r['dcDb'] = float(so.db(abs((late * np.hanning(len(late))).mean() * 2) / (peak + 1e-12)))
    r['endDb'] = float(so.db(np.abs(x[-48:]).max()))
    if r['dcDb'] > -45:
        bad.append(f"standing offset {r['dcDb']:.0f} dB")
    if r['endDb'] > -45:
        bad.append(f"ends at {r['endDb']:.0f} dB, not in silence")
    # Clicks: a jump at the first sample, and a burst of high sound where the key is let go.
    r['firstDb'] = float(so.db(np.abs(x[0]).max() / (peak + 1e-12)))
    if r['firstDb'] > -20 and not drum and p['kind'] != 'pluck':
        bad.append(f"starts with a jump ({r['firstDb']:.0f} dB)")
    if not drum:
        from scipy import signal
        high = signal.sosfilt(signal.butter(4, 7000, 'hp', fs=rate, output='sos'), mono)
        frames = np.abs(high[:len(high) // 96 * 96]).reshape(-1, 96).max(axis=1)   # 2 ms
        at = int(hold / 0.002)
        if at + 12 < len(frames) and at > 60:
            before = np.median(frames[at - 50:at - 2]) + 1e-7
            burst = frames[at - 1:at + 10].max()
            r['offClickDb'] = float(so.db(burst / before))
            if burst > before * 5 and burst > peak * 0.02:
                bad.append(f"click when the key is let go (+{r['offClickDb']:.0f} dB)")
    if group == 'bass':
        base = 65.406
        body = mono[int(0.15 * rate):int(min(hold, 0.9) * rate)]
        parts = [partial_db(body, rate, base * k) for k in range(1, 12)]
        low = max(parts[0], partial_db(body, rate, base / 2))
        r['fundamentalDb'] = low - max(parts)
        if r['fundamentalDb'] < -9:
            bad.append(f"fundamental {r['fundamentalDb']:.0f} dB under its loudest overtone")
    if group == 'pad':
        top = env[:off].max()
        r['opens'] = float(np.argmax(env >= top * 0.5) * 0.005)
        if r['opens'] < 0.1:
            bad.append(f"opens in {r['opens'] * 1000:.0f} ms, too fast for a pad")
    if group == 'pluck':
        late = env[int(1.5 / 0.005):off].max() if off > 300 else 0
        r['heldDb'] = float(so.db(late / (peak + 1e-12)))
        if r['heldDb'] > -20:
            bad.append(f"still {r['heldDb']:.0f} dB after 1.5 s held")
    # How it sounds, in three numbers, for reading the whole list by eye: where its weight lies, how fast it speaks.
    spec = np.abs(np.fft.rfft(mono[:min(len(mono), rate * 2)])) ** 2
    freq = np.fft.rfftfreq(min(len(mono), rate * 2), 1 / rate)
    r['centreHz'] = float((spec * freq).sum() / (spec.sum() + 1e-20))
    r['speaksMs'] = float(np.argmax(env >= env.max() * 0.5) * 5)
    r['widthDb'] = so.width(x)[0]
    r['bad'] = bad
    return r


def main():
    items = load_all(os.path.join(pj.ROOT, 'presets'))
    if '--level' in sys.argv:
        for _ in range(2):
            play(items)
            files = {}
            for group, path, p in items:
                r = measure(group, p)
                now = p['params'].get('level', 0.0)
                p['params']['level'] = round(float(np.clip(now + target_of(r['group']) - r['lufs'], -24, 12)), 2)
                files.setdefault(path, []).append(p)
            for path, plist in files.items():
                save(path, plist)
    play(items)
    rows = [measure(group, p) for group, _, p in items]
    json.dump(rows, open(os.path.join(WORK, 'report.json'), 'w'), indent=1)
    groups = {}
    for r in rows:
        groups.setdefault(r['group'], []).append(r['lufs'])
    for g, v in sorted(groups.items()):
        peaks = [r['truePeakDb'] for r in rows if r['group'] == g]
        print(f"{g:12} {len(v):3} presets  {min(v):6.1f} .. {max(v):6.1f} LUFS  spread {max(v) - min(v):4.1f} dB  target {target_of(g)}  peaks {min(peaks):5.1f} .. {max(peaks):5.1f}")
    if '--list' in sys.argv:
        for r in rows:
            print(f"{r['id']:26} centre {r['centreHz']:6.0f} Hz  speaks {r['speaksMs']:5.0f} ms  tail {max(r['tail'], r['shortTail']):4.1f} s  side {r['widthDb']:6.1f} dB  peak {r['truePeakDb']:6.1f}")
    wrong = [r for r in rows if r['bad']]
    for r in wrong:
        print(f"  {r['id']:28} " + '; '.join(r['bad']))
    spread = max(max(v) - min(v) for v in groups.values())
    print(f"{len(rows)} presets, {len(wrong)} with faults, widest group {spread:.1f} dB")
    return 1 if wrong or spread > 2.0 else 0


if __name__ == '__main__':
    sys.exit(main())
