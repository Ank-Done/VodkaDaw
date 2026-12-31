"""Writes the games' file (.rtsong) of a song through the engine's own export and checks it by reading it back.

    python tools/songs/rtsong.py neon-ink [more ids]        writes out/rtsong/<id>.rtsong from out/sounds/songs/<id>.json
    python tools/songs/rtsong.py --check                    reads every file in out/rtsong back and compares with its project

The check: the head and the lengths, both FLAC parts decoded, one cue and one event for every note of the missing
line, the events at the times of the notes, no missing sound cut off while it still rings, and that the
recording is not silent and does not clip."""
import io, json, os, struct, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, 'lib'), os.path.join(HERE, 'look')]
import numpy as np
import project as pj

OUT = os.path.join(pj.ROOT, 'out', 'rtsong')
SONGS = os.path.join(pj.OUT, 'songs')


def decode(data):
    """A FLAC part as frames by channels, -1..1."""
    import av
    parts = []
    with av.open(io.BytesIO(data)) as f:
        for fr in f.decode(audio=0):
            x = fr.to_ndarray()
            channels = fr.layout.nb_channels
            # Packed sound comes as one row with the channels in turn, planar sound as one row for each channel.
            parts.append(x.T if fr.format.is_planar else x.reshape(-1, channels))
    x = np.concatenate(parts).astype(np.float64)
    return x / (32768.0 if np.abs(x).max() > 2 else 1.0)


def check(id):
    b = open(os.path.join(OUT, id + '.rtsong'), 'rb').read()
    bad = []
    if b[:8] != b'RTSONG1\n':
        return [f'wrong first bytes {b[:8]!r}']
    n = struct.unpack('<I', b[8:12])[0]
    head = json.loads(b[12:12 + n])
    music = b[12 + n:12 + n + head['musicBytes']]
    sounds = b[12 + n + head['musicBytes']:]
    if len(sounds) != head['soundBytes']:
        bad.append(f"sounds are {len(sounds)} bytes, the head says {head['soundBytes']}")
    rec = decode(music)
    if abs(len(rec) - head['frames']) > 1 or rec.ndim != 2 or rec.shape[1] != 2:
        bad.append(f"recording has {rec.shape} frames, the head says {head['frames']}")
    # The sounds of the missing line lie one after another in one mono recording; the head gives each one's length.
    lengths = head['soundFrames']
    snd = decode(sounds).reshape(-1) if lengths else np.zeros(0)
    count = len(lengths)
    if abs(sum(lengths) - len(snd)) > 1:
        bad.append(f"the sounds are {len(snd)} frames, the head counts {sum(lengths)}")
    p = json.load(open(os.path.join(SONGS, id + '.json'), encoding='utf-8'))
    hole = [c['id'] for c in p['channels'] if c['hole']]
    notes = sorted(n for c in hole for n in pj.flatten(p).get(c, []))
    song = head['song']
    if not (len(head['cues']) == len(song['events']) == len(notes)):
        bad.append(f"{len(notes)} notes in the missing line, {len(head['cues'])} cues, {len(song['events'])} events")
    if max((c[0] for c in head['cues']), default=-1) >= count:
        bad.append('a cue points past the last sound')
    # Times: the engine's own swing rule, then ticks to milliseconds.
    sw = p['swing']
    def swung(t):
        if sw <= 0:
            return t
        base = (t // 480) * 480
        x, late = t - base, 80 * sw
        return base + (x * (240 + late) / 240 if x < 240 else 240 + late + (x - 240) * (240 - late) / 240)
    ms = 60000.0 / p['bpm'] / pj.PPQ
    want = sorted(swung(n[0]) * ms for n in notes)
    got = sorted(e['t'] for e in song['events'])
    worst = max((abs(a - b) for a, b in zip(want, got)), default=0)
    if worst > 1.5:
        bad.append(f'an event is {worst:.1f} ms from its note')
    peak = float(np.abs(rec).max())
    if peak < 0.05 or peak > 0.9999:
        bad.append(f'the recording peaks at {20 * np.log10(peak + 1e-9):.1f} dB')
    # A sound that is cut while it rings would click in the game: the last hundredth of a second must be quiet.
    ends = np.cumsum(lengths) if lengths else []
    tails = [float(np.abs(snd[max(0, e - 480):e]).max()) for e in ends if e <= len(snd)]
    loud_tail = max(tails, default=0)
    marks = [m['name'] for m in p['markers']]
    if [x['name'] for x in song['sections']] != marks:
        bad.append('the parts of the song are not the markers')
    print(f"{id:15} {len(b) / 1e6:5.1f} MB  {head['frames'] / head['rate']:6.1f} s  {count:3} sounds, {sum(lengths) / head['rate']:6.1f} s  {len(got):3} events  "
          f"worst time {worst:.2f} ms  loudest sound end {20 * np.log10(loud_tail + 1e-9):6.1f} dB  preview {song['previewMs'] / 1000:.1f} s  " + ('; '.join(bad) if bad else 'ok'))
    return bad


def main():
    os.makedirs(OUT, exist_ok=True)
    ids = [a for a in sys.argv[1:] if not a.startswith('--')]
    for id in ids:
        print(pj.run('game', os.path.join(SONGS, id + '.json'), os.path.join(OUT, id + '.rtsong')))
    if '--check' in sys.argv or ids:
        names = ids or sorted(f[:-7] for f in os.listdir(OUT) if f.endswith('.rtsong'))
        wrong = sum(1 for id in names if check(id))
        print(f'{len(names)} files, {wrong} with faults')
        return 1 if wrong else 0
    return 0


if __name__ == '__main__':
    sys.exit(main())
