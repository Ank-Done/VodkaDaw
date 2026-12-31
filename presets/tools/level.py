"""Looks at the numbers of every preset and keeps the sounds of a shelf at one loudness.

Nobody listens while sounds are made here, so they are measured:

    cargo run --release -p vodkadaw-engine --example measure -- out/measure.jsonl
    python presets/tools/level.py out/measure.jsonl            # the table, and the pairs that are too alike
    python presets/tools/level.py out/measure.jsonl --apply    # writes "level" into presets/*.json

Only new sounds are ever moved. The sounds of the first version (first-ids.txt) keep their level for good: people
have songs and habits built on them. The pieces of a drum kit are not moved either: a kit is balanced as a whole,
and levelling its conga against all congas would put the kit out of balance.

A preset without a "level" is new: it is set to the middle loudness of the sounds of its shelf that have one (of the
whole shelf when none has). With --all, every preset further than 3 dB from that middle is moved too. No sound is
made louder than a peak of CEILING: a click is all peak and little loudness, and would otherwise be driven into the
master's guard. The effects shelf is left alone: a riser and an impact have no loudness in common.
Measure again after applying: a level in front of a saturating stage does not move the loudness by the same number.
"""
import glob, json, math, statistics, sys

TOLERANCE = 3.0
# The measured peaks are 12 dB under what a new channel gives: this is 5 dB under full scale.
CEILING = -17.0
FREE = ('fx',)
NEAR = 1.0


def distance(a, b):
    """The same measure as `engine/tests/common/measure.rs`: 1 is a difference anybody hears at once."""
    spec = math.sqrt(sum(((max(x, -36) - max(y, -36)) / 6) ** 2 for x, y in zip(a['bands'], b['bands'])) / len(a['bands']))
    length = abs(math.log2(max(a['seconds'], .005) / max(b['seconds'], .005))) / .58
    bright = abs(math.log2(max(a['centroid'], 20) / max(b['centroid'], 20))) / .25
    if a['pitch'] and b['pitch']:
        note = 12 * abs(math.log2(a['pitch'] / b['pitch'])) / 1.5
    else:
        note = 0 if a['pitch'] == b['pitch'] else 1.5
    shape = sum(abs(x - y) for x, y in zip(a['shape'], b['shape'])) / .3
    attack = abs(math.log2((a['attack'] + 2) / (b['attack'] + 2)))
    width = abs(max(a['width'], -30) - max(b['width'], -30)) / 9
    sweep = abs(a['sweep'] - b['sweep']) / .5
    return math.sqrt(spec ** 2 + length ** 2 + bright ** 2 + note ** 2 + shape ** 2 + attack ** 2 + width ** 2 + sweep ** 2)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith('--')]
    apply, everything, quiet = '--apply' in sys.argv, '--all' in sys.argv, '--quiet' in sys.argv
    looks = [json.loads(line) for line in open(args[0], encoding='utf-8') if line.strip()]
    files = {path: json.load(open(path, encoding='utf-8')) for path in sorted(glob.glob('presets/*.json')) if not path.endswith('groups.json')}
    presets = {p['id']: p for items in files.values() for p in items}
    first = set(open('presets/tools/first-ids.txt', encoding='utf-8').read().split())
    fixed = lambda p: p['id'] in first or any(t.startswith('kit:') for t in p['tags'])
    groups = {}
    for look in looks:
        groups.setdefault(look['group'], []).append(look)
    moves = {}
    for group, members in sorted(groups.items()):
        levelled = [m['loud'] for m in members if 'level' in presets.get(m['id'], {}).get('params', {'level': 0})]
        middle = statistics.median(levelled or [m['loud'] for m in members])
        if not quiet:
            print(f'\n{group}: {len(members)} sounds, middle {middle:.1f} dB')
        for m in sorted(members, key=lambda m: m['id']):
            off = m['loud'] - middle
            preset = presets.get(m['id'])
            new = preset is not None and 'level' not in preset['params']
            if preset is not None and group not in FREE and not fixed(preset) and (new or (everything and abs(off) > TOLERANCE)):
                up = min(-off, CEILING - m['peak'])
                moves[m['id']] = round(max(-24.0, min(12.0, preset['params'].get('level', 0.0) + up)), 2)
            if not quiet:
                pitch = f"{m['pitch']:7.1f} Hz" if m['pitch'] else '    no note'
                flag = ' NEW' if new else (' OFF' if abs(off) > TOLERANCE and group not in FREE else '')
                if flag == ' OFF' and m['peak'] > CEILING - 0.6:
                    flag = ' at the ceiling'
                print(f"  {m['id']:34s} {m['loud']:6.1f} dB ({off:+5.1f})  peak {m['peak']:6.1f}  {m['seconds']:5.2f} s  {pitch}  bright {m['centroid']:7.0f} Hz  width {m['width']:5.1f}{flag}")
    near = []
    for group, members in groups.items():
        for i, a in enumerate(members):
            for b in members[i + 1:]:
                d = distance(a, b)
                if d < NEAR:
                    near.append((d, group, a['id'], b['id']))
    print(f'\n{len(near)} pairs closer than {NEAR}:')
    for d, group, a, b in sorted(near):
        print(f'  {d:.2f}  {group}: {a} ~ {b}')
    if apply:
        for path, items in files.items():
            if any(p['id'] in moves for p in items):
                for p in items:
                    if p['id'] in moves:
                        p['params']['level'] = moves[p['id']]
                with open(path, 'w', encoding='utf-8', newline='\n') as f:
                    f.write('[\n' + ',\n'.join('  ' + json.dumps(p, ensure_ascii=False) for p in items) + '\n]\n')
        print(f'\n{len(moves)} levels written')
    else:
        print(f'\n{len(moves)} levels would be written with --apply')


main()
