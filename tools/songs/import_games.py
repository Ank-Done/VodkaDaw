"""The eight songs of the games as VodkaDaw projects.

    node tools/songs/games/dump.mjs --games <dir>     once: reads the games' notation (their source, named by you), writes data and reference sound
    python tools/songs/import_games.py --eq <id>      one round of setting the equalisers from eight bars of each track
    python tools/songs/import_games.py --levels <id>  sets the faders from the same eight bars
    python tools/songs/import_games.py                sets the master, builds demos/<id>.vodka, compares (--listen: a wave file too)

What the matching found is kept in games/tune.json, so that building is quick and gives the same file again."""
import json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, 'lib'), os.path.join(HERE, 'look'), HERE]
import project as pj
from games import match
from games.build import build

IDS = ['first-light', 'halftone-rain', 'paper-cut', 'rooftop-press', 'copper-wire', 'foundry-dance', 'glaze', 'kiln-song']
TUNE = os.path.join(HERE, 'games', 'tune.json')


def main():
    ids = [a for a in sys.argv[1:] if not a.startswith('--')] or IDS
    tunes = json.load(open(TUNE)) if os.path.exists(TUNE) else {}
    for id in ids:
        d = json.load(open(os.path.join(match.WORK, id + '.json'), encoding='utf-8'))
        tune = tunes.get(id, {})
        # One step for each run, so that no run is long; each keeps its result.
        if '--eq' in sys.argv:
            match.fit_eq(d, tune, rounds=1)
        if '--levels' in sys.argv:
            match.fit_levels(d, tune)
        if '--eq' in sys.argv or '--levels' in sys.argv:
            tunes[id] = tune
            json.dump(tunes, open(TUNE, 'w'), indent=1, sort_keys=True)
            print(id, 'kept')
            continue
        match.fit_master(d, tune, -14.0)
        tunes[id] = tune
        json.dump(tunes, open(TUNE, 'w'), indent=1, sort_keys=True)
        song = build(d, tune)
        p = song.build()
        pj.write_json(p, os.path.join(pj.OUT, 'songs', id + '.json'))
        pj.write_vodkadaw(p, os.path.join(pj.ROOT, 'demos', id + '.vodka'))
        r = match.compare(d, tune)
        if '--listen' in sys.argv:
            import sound as so
            so.for_listening(os.path.join(match.WORK, id + '.vodkadaw.wav'), os.path.join(pj.ROOT, 'listen', d['title'] + '.wav'))
        json.dump(r, open(os.path.join(match.WORK, id + '.compare.json'), 'w'), indent=1)
        print(f"{id}: {r['channels']} channels, {r['patterns']} patterns, {r['clips']} clips; {r['lufs']} LUFS (theirs {r['theirLufs']}), true peak {r['truePeak']}; "
              f"{r['hits']} notes, {r['notesWrong']} wrong, worst {r['worstMs']} ms")
        for x in r['parts']:
            print(f"   {x['part'][:20]:20} {x['lufs']:6.1f} vs {x['theirs']:6.1f} LUFS   bands off by more than 3 dB: {x['bandsOver3']:2} of {x['bands']:2}  mean {x['meanAbs']:4.1f}  worst {x['worst']:+5.1f} at {x['worstHz']} Hz")


if __name__ == '__main__':
    main()
