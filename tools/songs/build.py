"""Builds the songs that are written as code here into demos/*.vodka (and plain JSON for the tools in out/).

    python tools/songs/build.py                 all new songs
    python tools/songs/build.py neon_ink        one
    python tools/songs/build.py --master ...    also find the limiter gain that brings each to -14 LUFS (kept in gains.json)
    python tools/songs/build.py --listen ...    also write listen/<English title>.wav
"""
import importlib, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, 'lib'), os.path.join(HERE, 'look'), os.path.join(HERE, 'new')]
import project as pj

NEW = ['neon_ink', 'night_press', 'tinta_caliente', 'proof_sheet', 'copper_rush', 'iron_parade', 'clay_cumbia', 'loose_type', 'black_plate', 'spot_gloss']
GAINS = os.path.join(HERE, 'gains.json')
WORK = os.path.join(pj.OUT, 'songs')
TARGET = -14.0


def gains():
    return json.load(open(GAINS)) if os.path.exists(GAINS) else {}


def write(song):
    p = song.build()
    pj.write_json(p, os.path.join(WORK, song.file + '.json'))
    pj.write_vodkadaw(p, os.path.join(pj.ROOT, 'demos', song.file + '.vodka'))
    return p


def master(name, make):
    """Plays the song and moves the limiter's gain until the whole song reads -14 LUFS. Three rounds are enough:
    the limiter holds back more the harder it is pushed, so one step does not land."""
    import sound as so
    known = gains()
    g = known.get(name, 6.0)
    for _ in range(4):
        song = make(g)
        write(song)
        wav = os.path.join(WORK, song.file + '.wav')
        pj.render_jobs([{'project': os.path.join(WORK, song.file + '.json'), 'out': wav}], 1)
        x, rate = so.read(wav)
        lufs = so.lufs(x, rate)
        print(f'  {name}: gain {g:.2f} dB gives {lufs:.2f} LUFS, true peak {so.true_peak(x):.2f} dB')
        if abs(lufs - TARGET) < 0.15:
            break
        g = round(min(24.0, max(0.0, g + (TARGET - lufs) * 1.15)), 2)
    known[name] = g
    json.dump(known, open(GAINS, 'w'), indent=1, sort_keys=True)


def listen(song):
    """The song as a wave file for the person, under its English title."""
    import sound as so
    wav = os.path.join(WORK, song.file + '.wav')
    pj.render_jobs([{'project': os.path.join(WORK, song.file + '.json'), 'out': wav}], 1)
    so.for_listening(wav, os.path.join(pj.ROOT, 'listen', song.name + '.wav'))


def main():
    names = [a for a in sys.argv[1:] if not a.startswith('--')] or NEW
    for name in names:
        if not os.path.exists(os.path.join(HERE, 'new', name + '.py')):
            print(f'{name}: not written yet')
            continue
        make = importlib.import_module(name).song
        if '--master' in sys.argv:
            master(name, make)
        song = make(gains().get(name, 6.0))
        p = write(song)
        if '--listen' in sys.argv:
            listen(song)
        notes = sum(len(v) for pat in p['patterns'] for v in pat['parts'].values())
        print(f"{song.file}: {song.bars():.0f} bars, {song.bars() * song.beats * 60 / song.bpm:.0f} s, {len(p['channels'])} channels, {len(p['patterns'])} patterns, {len(p['playlist']['clips'])} clips, {notes} notes")


if __name__ == '__main__':
    main()
