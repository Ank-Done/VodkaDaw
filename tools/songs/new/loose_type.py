"""Loose Type / Tipos sueltos. UK garage, two-step, 134 bpm, F minor, swung sixteenths, 76 bars (2:16).

A case of metal letters dropped on the floor of the print shop: nothing lands on the beat. The kick leaves out the
second and the fourth beat, the hats shuffle, the bass answers late. The line a player gets is a sung syllable cut
short, a voice used as a pluck. Form: intro 8, verse 16, bassline 16 (other chords, the rubber bass), break 8 (ends
in half a bar of nothing), drop 24 (the hook twice, then the verse tune over everything), end 4.

The tune in one line: (rest) c (rest) e-flat | f e-flat c: two off-beat calls, then three notes in 3+3+2. In the
bassline part it turns round: two pushed notes on the beat, a rest, an answer. It stays between f4 and c6."""
from music import Song, bars_of, hits, arp, held, moved, alive, tune, finish
import project as pj

VERSE = [['ab3', 'c4', 'eb4', 'g4'], ['ab3', 'c4', 'db4', 'f4'], ['g3', 'bb3', 'c4', 'eb4'], ['g3', 'bb3', 'd4', 'eb4']]      # Fm9 Dbmaj7 Eb6 Cm9
OTHER = [['ab3', 'c4', 'db4', 'f4'], ['ab3', 'c4', 'db4', 'f4'], ['ab3', 'c4', 'eb4', 'g4'], ['ab3', 'c4', 'eb4', 'g4'],
         ['ab3', 'c4', 'db4', 'f4'], ['g3', 'bb3', 'c4', 'eb4'], ['g3', 'bb3', 'c4', 'e4'], ['g3', 'bb3', 'c4', 'e4']]        # Bbm9 Bbm9 Fm9 Fm9 Dbmaj7 Eb6 C7 C7
SUB = [('f1', 'f2', 'c2'), ('db2', 'db3', 'db2'), ('eb2', 'eb3', 'd2'), ('c2', 'c3', 'e1')]
RUBBER = [('bb1', 'bb2', 'f2', 'ab2'), ('bb1', 'bb2', 'f2', 'ab2'), ('f1', 'f2', 'c2', 'eb2'), ('f1', 'f2', 'c2', 'eb2'),
          ('db2', 'db3', 'ab2', 'c3'), ('eb2', 'eb3', 'bb2', 'db3'), ('c2', 'c3', 'g2', 'bb2'), ('c2', 'c3', 'g2', 'e2')]

TUNE = ('r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab4:6 r:2 f4:2 ab4:2 c5:4 | r:2 bb4:2 r:2 c5:2 eb5:3 c5:3 bb4:2 | g4:8 r:8 | '
        'r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab5:6 r:2 g5:2 f5:2 eb5:4 | r:2 bb4:2 r:2 c5:2 eb5:3 f5:3 g5:2 | f5:8 r:8')
TUNE2 = ('r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab4:6 r:2 f4:2 ab4:2 c5:4 | r:2 bb4:2 r:2 c5:2 eb5:3 c5:3 bb4:2 | g4:4 r:2 bb4:2 c5:4 r:4 | '
         'r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab5:6 r:2 g5:2 f5:2 c5:4 | r:2 eb5:2 r:2 f5:2 g5:3 f5:3 eb5:2 | c5:10 r:6')
TURNED = ('f5:3 f5:3 db5:2 r:4 bb4:4 | r:4 db5:2 f5:2 r:2 ab5:6 | g5:3 g5:3 eb5:2 r:4 c5:4 | r:4 c5:2 eb5:2 r:2 f5:6 | '
          'ab5:3 ab5:3 f5:2 r:4 db5:4 | r:4 eb5:2 g5:2 r:2 bb5:6 | c6:4 bb5:2 g5:2 e5:4 g5:4 | r:2 e5:2 g5:2 bb5:2 c6:6 r:2')
TURNED2 = ('f5:3 f5:3 db5:2 r:4 bb4:4 | r:4 db5:2 f5:2 r:2 ab5:6 | g5:3 g5:3 eb5:2 r:4 c5:4 | r:4 c5:2 eb5:2 r:2 f5:6 | '
           'ab5:3 ab5:3 f5:2 r:4 ab5:4 | r:4 bb5:2 g5:2 r:2 eb5:6 | e5:4 g5:2 bb5:2 c6:4 bb5:4 | g5:3 e5:3 c5:2 r:8')
HOOK = ('f5:3 f5:3 db5:2 r:2 bb4:2 db5:4 | r:4 db5:2 f5:2 r:2 ab5:6 | g5:3 g5:3 eb5:2 r:2 c5:2 eb5:4 | r:4 c5:2 eb5:2 r:2 f5:6 | '
        'ab5:3 ab5:3 f5:2 r:2 db5:2 f5:4 | r:4 eb5:2 g5:2 r:2 bb5:6 | c6:4 bb5:2 g5:2 e5:4 g5:4 | r:2 e5:2 g5:2 bb5:2 c6:6 r:2')
HOOK2 = ('f5:3 f5:3 db5:2 r:2 bb4:2 db5:4 | r:4 db5:2 f5:2 r:2 ab5:6 | g5:3 g5:3 eb5:2 r:2 c5:2 eb5:4 | r:4 c5:2 eb5:2 r:2 f5:6 | '
         'ab5:3 ab5:3 f5:2 r:2 f5:2 ab5:4 | r:4 bb5:2 g5:2 r:2 eb5:6 | e5:4 g5:2 bb5:2 c6:4 bb5:4 | c6:3 bb5:3 g5:2 c6:6 r:2')
TUNE3 = ('r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab5:6 r:2 f5:2 ab5:2 c6:4 | r:2 bb5:2 r:2 c6:2 bb5:3 g5:3 eb5:2 | g5:8 r:8 | '
         'r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab5:6 r:2 g5:2 f5:2 c5:4 | r:2 eb5:2 r:2 f5:2 g5:3 f5:3 eb5:2 | f5:12 r:4')
CALL = 'r:16 | r:16 | r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | ab4:8 r:8 | r:2 bb4:2 r:2 c5:2 eb5:3 c5:3 bb4:2 | g4:8 r:8 | c5:4 eb5:4 f5:4 g5:4 | ab5:6 r:10'
ENDING = 'r:2 c5:2 r:2 eb5:2 f5:3 eb5:3 c5:2 | f4:16 | r:16 | r:16'


def stabs(chords, vel=0.66):
    """The keys: three short chords a bar, none of them on a beat."""
    out = []
    for b, c in enumerate(chords):
        x = '+'.join(c)
        out += moved(tune(f'r:3 {x}:2 r:3 {x}:3 r:2 {x}:2 r:1', vel=vel, gate=0.7), b * 3840)
    return alive(out, 17, 0.1)


def sub(roots):
    """The low bass: the root, late again, an octave jump, and a step into the next chord."""
    return bars_of(' | '.join(f'{r}:3 r:3 {r}:2 r:2 {o}:1 r:1 {r}:2 {l}:2' for r, o, l in roots), len(roots), vel=0.85, gate=0.85)


def rubber(roots):
    """The bassline of the second part: busy, with octave, fifth and seventh."""
    return alive(bars_of(' | '.join(f'{r}:2 r:1 {r}:1 {o}:2 r:2 {r}:1 r:1 {f}:2 {o}:1 r:1 {s}:2' for r, o, f, s in roots), len(roots), vel=0.85, gate=0.75), 23)


def song(gain=0.0):
    s = Song('loose-type', 'Loose Type', 134, key={'root': 5, 'scale': 'minor'}, swing=0.5, preview=48)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.55, decay=1.8, damp=0.5, predelay=0.015, lowCut=300)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-16, ratio=3, attack=0.012, release=0.1, makeup=1.5)], sends=[(room, -15)], out=band)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.4, release=0.1), pj.slot('width', width=0.5, bassMono=180)], out=band)
    keys_s = s.strip('Keys', [pj.slot('filter', type=1, cutoff=7000, reso=0.1), pj.slot('chorus', mix=0.3, rate=0.5, depth=0.4)], sends=[(room, -10)], out=band)
    pad_s = s.strip('Pad', [pj.slot('filter', type=1, cutoff=5000, reso=0.15), pj.slot('duck', listens=kick_s, depth=0.45, release=0.2)], sends=[(room, -8)], out=band)
    arp_s = s.strip('Plucks', [pj.slot('delay', mix=0.28, time=5, feedback=0.4, tone=0.5)], sends=[(room, -12)], out=band)
    hole_s = s.strip('Voice', [pj.slot('eq', lowCut=200, freq4=3000, gain4=3, q4=0.8), pj.slot('delay', mix=0.16, time=5, feedback=0.28, tone=0.55)], sends=[(room, -10)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -6)], out=band)

    kick = s.ch('Kick', 'kit.breaks.kick', kick_s, volume=-5)
    snare = s.ch('Snare', 'kit.house.snare', drum_s, volume=-3)
    clap = s.ch('Clap', 'kit.house.clap', drum_s, volume=-5)
    hat = s.ch('Hat', 'kit.house.hat', drum_s, volume=-3, pan=0.2, choke=1)
    ohat = s.ch('Open hat', 'kit.house.open-hat', drum_s, volume=-7, pan=0.2, choke=1)
    rim = s.ch('Rim', 'kit.lofi.rim', drum_s, volume=-7, pan=-0.3)
    shaker = s.ch('Shaker', 'kit.house.shaker', drum_s, volume=-2, pan=-0.2)
    crash = s.ch('Crash', 'drum.crash', drum_s, volume=-7, pan=-0.2)
    low = s.ch('Sub bass', 'bass.sub', bass_s, volume=-5)
    rub = s.ch('Rubber bass', 'bass.goma', bass_s, volume=-4)
    keys = s.ch('Keys', 'keys.piano-electrico', keys_s, volume=-3, pan=-0.15)
    pad = s.ch('Pad', 'pad.calido', pad_s, volume=-6)
    air = s.ch('Voices behind', 'choir.aire', pad_s, volume=-18)
    arpc = s.ch('Plucks', 'pluck.seco', arp_s, volume=-9, pan=0.3)
    vox = s.ch('Voice (the missing line)', 'choir.sola', hole_s, volume=-4, hole=True, attack=0.008, release=0.14, vibDepth=12, bright=0.7)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-12, decay=0.85)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-9)

    # ---- drums: the two-step, a kick on 1 and a late one, snare and clap on 2 and 4, everything between shuffles
    beat = {kick: hits('x.........x.....|x......x..x.....'), snare: hits('....x..g....x...|....x..g.g..x...'), clap: hits('....x.......x...|....x.......x...'),
            hat: alive(hits('g.xgg.xgg.xgg.xg|g.xgg.xgg.xgg.xg'), 3), ohat: hits('..........o.....|..............o.'), rim: hits('...o.....x......|...o..o..x......'),
            shaker: alive(hits('o.goo.goo.goo.go|o.goo.goo.goo.go', vel=0.7), 4)}
    turn = {kick: hits('x.........x.....|x......x..x..x..'), snare: hits('....x..g....x...|....x..g.g..x.xx'), clap: hits('....x.......x...|....x.......x...'),
            hat: alive(hits('g.xgg.xgg.xgg.xg|g.xgg.xgg.xg....'), 5), ohat: hits('..........o.....|................'), rim: hits('...o.....x......|...o..o..x......'),
            shaker: alive(hits('o.goo.goo.goo.go|o.goo.goo.go....', vel=0.7), 6)}
    fill = {kick: hits('x.........x.....|x......x........'), snare: hits('....x..g....x...|....x..x..x.x.xx'), clap: hits('....x.......x...|....x...........'),
            hat: alive(hits('g.xgg.xgg.xgg.xg|g.xgg.xg........'), 7), rim: hits('...o.....x......|...o..o.........'), shaker: alive(hits('o.goo.goo.goo.go|o.goo.go........', vel=0.7), 8)}
    thin = {hat: alive(hits('g.xgg.xgg.xgg.xg|g.xgg.xgg.xgg.xg', vel=0.85), 9), rim: hits('...o.....x......|...o..o..x......'), shaker: alive(hits('o.goo.goo.goo.go|o.goo.goo.goo.go', vel=0.6), 10)}
    build = {clap: hits('....x.......x...|x...x...x.x.x...', vel=0.85), kick: hits('x.........x.....|x...x...x.......'), rim: hits('...o.....x......|...o..o..x......')}
    d_beat, d_turn, d_fill = s.pat('Two-step', 2, beat), s.pat('Two-step, turn', 2, turn), s.pat('Two-step, snare fill', 2, fill)
    d_thin, d_build = s.pat('Hats and rim', 2, thin), s.pat('Claps build', 2, build)
    d_crash = s.pat('Crash', 1, {crash: hits('x')})

    b_verse = s.pat('Sub bass, verse', 4, {low: sub(SUB)})
    b_other = s.pat('Rubber bass', 8, {rub: rubber(RUBBER)})
    b_under = s.pat('Sub bass under the rubber bass', 8, {low: bars_of(' | '.join(f'{r}:8 r:2 {r}:6' for r, *_ in RUBBER), 8, vel=0.8, gate=0.9)})
    k_verse, k_other = s.pat('Keys, verse', 4, {keys: stabs(VERSE)}), s.pat('Keys, other chords', 8, {keys: stabs(OTHER, 0.7)})
    p_verse, p_other = s.pat('Pad, verse', 4, {pad: held(VERSE, vel=0.6)}), s.pat('Pad, other chords', 8, {pad: held(OTHER, vel=0.62)})
    v_verse, v_other = s.pat('Voices behind, verse', 4, {air: held(VERSE, vel=0.55, up=12)}), s.pat('Voices behind, other chords', 8, {air: held(OTHER, vel=0.6, up=12)})
    a_other = s.pat('Plucks', 8, {arpc: alive(arp(OTHER, order=(0, 2, 3, 1, 3, 2), up=12, vel=0.6, accent=3), 12)})
    a_verse = s.pat('Plucks, verse', 4, {arpc: alive(arp(VERSE, order=(0, 2, 3, 1, 3, 2), up=12, vel=0.6, accent=3), 13)})
    m_a, m_a2 = s.pat('Voice, tune', 8, {vox: bars_of(TUNE, 8, vel=0.85)}), s.pat('Voice, tune closes', 8, {vox: bars_of(TUNE2, 8, vel=0.85)})
    m_b, m_b2 = s.pat('Voice, turned round', 8, {vox: bars_of(TURNED, 8, vel=0.88)}), s.pat('Voice, turned round, closes', 8, {vox: bars_of(TURNED2, 8, vel=0.88)})
    m_h, m_h2 = s.pat('Voice, hook', 8, {vox: bars_of(HOOK, 8, vel=0.92)}), s.pat('Voice, hook closes', 8, {vox: bars_of(HOOK2, 8, vel=0.94)})
    m_a3 = s.pat('Voice, tune over everything', 8, {vox: bars_of(TUNE3, 8, vel=0.92)})
    m_call, m_end = s.pat('Voice, call in the break', 8, {vox: bars_of(CALL, 8, vel=0.78)}), s.pat('Voice, last word', 4, {vox: bars_of(ENDING, 4, vel=0.82)})
    f_rise, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 1.5 * s.bar, 60, 0.8)]}), s.pat('Impact', 2, {boom: hits('X')})
    last = s.pat('Last chord', 4, {keys: tune('f3+ab3+c4+eb4+g4:32', vel=0.65, gate=1), pad: held([VERSE[0]], 3, vel=0.55), low: tune('f1:32', vel=0.75)})

    def drums(start, bars, last=None):
        for b in range(0, bars, 2):
            s.put('Drums', last if last and b == bars - 2 else d_fill if b % 8 == 6 else d_turn if b % 4 == 2 else d_beat, start + b)

    # intro 0-8: the pad opens, hats and rim from bar 4
    s.mark(0, 'Intro'); s.put('Pad', p_verse, 0, 8); s.put('Keys', k_verse, 4, 4); s.put('Drums', d_thin, 4, 2); s.put('Drums', d_build, 6); s.put('Effects', f_rise, 6)
    # verse 8-24
    s.mark(8, 'Verse'); s.put('Crash', d_crash, 8); s.put('Effects', f_boom, 8); drums(8, 16); s.put('Bass', b_verse, 8, 16); s.put('Keys', k_verse, 8, 16); s.put('Pad', p_verse, 8, 16)
    s.put('Voice', m_a, 8); s.put('Voice', m_a2, 16); s.put('Plucks', a_verse, 16, 8); s.put('Effects', f_rise, 22)
    # bassline 24-40: other chords, the rubber bass takes over
    s.mark(24, 'Bassline'); s.put('Crash', d_crash, 24); drums(24, 16); s.put('Bass', b_other, 24, 16); s.put('Keys', k_other, 24, 16); s.put('Voices behind', v_other, 32)
    s.put('Voice', m_b, 24); s.put('Voice', m_b2, 32)
    # break 40-48: pad and voices only, hats come back, half a bar of nothing
    s.mark(40, 'Break'); s.put('Effects', f_boom, 40); s.put('Pad', p_verse, 40, 7.5); s.put('Voices behind', v_verse, 40, 7.5); s.put('Drums', d_thin, 44, 2); s.put('Drums', d_build, 46, 1.5)
    s.put('Voice', m_call, 40, 7.5); s.put('Effects', f_rise, 46, 1.5); s.hush(band, 47.5)
    # drop 48-72: everything, the hook twice, then the verse tune high
    s.mark(48, 'Drop'); s.put('Crash', d_crash, 48); s.put('Effects', f_boom, 48); drums(48, 24); s.put('Bass', b_other, 48, 16); s.put('Sub', b_under, 48, 16)
    s.put('Keys', k_other, 48, 16); s.put('Pad', p_other, 48, 16); s.put('Voices behind', v_other, 48, 16); s.put('Plucks', a_other, 48, 16)
    s.put('Voice', m_h, 48); s.put('Voice', m_h2, 56); s.put('Crash', d_crash, 56)
    s.put('Crash', d_crash, 64); s.put('Effects', f_boom, 64); s.put('Bass', b_verse, 64, 8); s.put('Keys', k_verse, 64, 8); s.put('Pad', p_verse, 64, 8)
    s.put('Voices behind', v_verse, 64, 8); s.put('Plucks', a_verse, 64, 8); s.put('Voice', m_a3, 64)
    # end 72-76
    s.mark(72, 'End'); s.put('Crash', d_crash, 72); s.put('Effects', f_boom, 72); s.put('Keys', last, 72); s.put('Voice', m_end, 72); s.put('Drums', d_thin, 72, 2)

    s.auto('Pad opens', ('slot', pad_s, 0, 'cutoff'), 0, [(0, 300, 0.4), (8, 5000, 0)])
    s.auto('Pad comes up', ('strip', pad_s, 'volumeDb'), 0, [(0, -10, 0), (8, 0, 0)])
    s.auto('Keys open', ('slot', keys_s, 0, 'cutoff'), 4, [(0, 600, 0.3), (4, 7000, 0)])
    s.auto('Pad in the break', ('slot', pad_s, 0, 'cutoff'), 40, [(0, 5000, -0.3), (2, 800, 0), (6, 1200, 0.5), (8, 6000, 0)])
    s.auto('Pad louder in the break', ('strip', pad_s, 'volumeDb'), 40, [(0, 2, 0), (7.5, 3, 0), (8, 0, 0)])
    s.auto('Hats fade at the end', ('strip', drum_s, 'volumeDb'), 72, [(0, 0, 0), (2, -24, 0)])
    finish(s, gain, glue=False, ceiling=-1.2)
    return s
