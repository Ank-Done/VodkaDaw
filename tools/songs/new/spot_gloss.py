"""Spot Gloss / Barniz brillante. Bright fast house with a chip lead, 154 bpm, A major, 88 bars (2:17).

The last pass through the press: clear varnish on the parts of the sheet that must shine. Everything here is major
and quick: four on the floor, the bass between the beats, a piano that pushes in 3+3+2, wide chords that breathe
with the kick. The line a player gets is a small square-wave lead, as from an old game machine. Form: intro 8,
verse 16, lift 8 (chords that climb, long notes), chorus 16, break 8 (ends in half a bar of nothing), last chorus
24 (the chorus twice, then once more with the top notes), end 8.

The tune in one line: e a c-sharp (long) b | a: up the chord in quarters, a long third, one step back, home. The
chorus answers from above in 3+3+2: f-sharp e d | e d b. It stays between e5 and a6, and never runs: its quickest
move is one pair of eighths."""
from music import Song, bars_of, hits, arp, held, moved, alive, tune, finish
import project as pj

VERSE = [['a3', 'c#4', 'e4'], ['g#3', 'b3', 'e4'], ['f#3', 'a3', 'c#4'], ['f#3', 'a3', 'd4']]                                  # A E/G# F#m D
LIFT = [['f#3', 'b3', 'd4'], ['g#3', 'c#4', 'e4'], ['a3', 'd4', 'f#4'], ['g#3', 'b3', 'e4']] * 2                                # Bm C#m D E, twice
CHORUS = [['a3', 'd4', 'f#4'], ['g#3', 'b3', 'e4'], ['g#3', 'c#4', 'e4'], ['a3', 'c#4', 'f#4'],
          ['a3', 'd4', 'f#4'], ['g#3', 'b3', 'e4'], ['a3', 'c#4', 'e4'], ['a3', 'c#4', 'e4']]                                    # D E C#m F#m D E A A
V_ROOTS, L_ROOTS = ['a1', 'g#1', 'f#1', 'd2'], ['b1', 'c#2', 'd2', 'e2'] * 2
C_ROOTS = ['d2', 'e2', 'c#2', 'f#1', 'd2', 'e2', 'a1', 'a1']

TUNE = ('e5:4 a5:4 c#6:6 b5:2 | a5:8 r:8 | f#5:4 a5:4 b5:6 a5:2 | e5:8 r:8 | '
        'e5:4 a5:4 c#6:6 e6:2 | d6:4 c#6:4 b5:8 | a5:6 b5:6 c#6:4 | a5:8 r:8')
TUNE2 = ('e5:4 a5:4 c#6:6 b5:2 | a5:8 r:4 e6:4 | f#5:4 a5:4 b5:6 a5:2 | e5:8 r:8 | '
         'e5:4 a5:4 c#6:6 e6:2 | f#6:4 e6:4 c#6:8 | b5:6 c#6:6 d6:4 | e6:10 r:6')
CLIMB = ('b5:8 d6:8 | c#6:12 r:4 | d6:8 f#6:8 | e6:12 r:4 | '
         'b5:4 d6:4 f#6:8 | e6:6 c#6:6 e6:4 | d6:4 e6:4 f#6:4 a6:4 | g#6:12 r:4')
HOOK = ('f#6:6 e6:6 d6:4 | e6:6 d6:6 b5:4 | c#6:4 r:2 c#6:2 e6:4 c#6:4 | a5:8 r:8 | '
        'f#6:6 e6:6 d6:4 | e6:6 d6:6 e6:4 | a6:8 e6:4 c#6:4 | a5:10 r:6')
HOOK2 = ('f#6:6 e6:6 d6:4 | e6:6 d6:6 b5:4 | c#6:4 r:2 c#6:2 e6:4 c#6:4 | a5:4 r:4 c#6:4 e6:4 | '
         'f#6:6 e6:6 d6:4 | e6:6 f#6:6 g#6:4 | a6:10 r:2 e6:4 | a6:8 r:8')
HOOK3 = ('f#6:6 e6:6 d6:4 | e6:4 e6:4 d6:4 b5:4 | c#6:4 r:2 c#6:2 e6:4 a6:4 | f#6:8 r:8 | '
         'f#6:6 e6:6 d6:4 | e6:6 g#6:6 e6:4 | a6:4 a6:4 e6:4 c#6:4 | a6:12 r:4')
CALL = 'r:16 | r:16 | e5:4 a5:4 c#6:6 b5:2 | a5:8 r:8 | r:16 | f#5:4 a5:4 b5:6 a5:2 | e5:4 a5:4 c#6:4 e6:4 | a6:8 r:8'
ENDING = 'e5:4 a5:4 c#6:6 b5:2 | a5:8 r:8 | f#5:4 a5:4 b5:6 c#6:2 | a5:16 | r:16 | r:16 | r:16 | r:16'


def up(name):
    return name[:-1] + str(int(name[-1]) + 1)


def bass(shape, roots):
    """One bar of bass for each root: `shape` with R for the root and O for its octave."""
    return bars_of(' | '.join(shape.replace('R', r).replace('O', up(r)) for r in roots), len(roots), vel=0.85, gate=0.7)


def push(chords, vel=0.7):
    """The piano: three chords a bar in 3+3+2, and one more on the last eighth."""
    out = []
    for b, c in enumerate(chords):
        x = '+'.join(c)
        out += moved(tune(x + ':3 ' + x + ':3 ' + x + ':2 r:2 ' + x + ':2 r:2 ' + x + ':2', vel=vel, gate=0.65), b * 3840)
    return alive(out, 31, 0.1)


def song(gain=0.0):
    s = Song('spot-gloss', 'Spot Gloss', 154, key={'root': 9, 'scale': 'major'}, preview=56)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.6, decay=1.6, damp=0.35, predelay=0.012, lowCut=350)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-16, ratio=3, attack=0.01, release=0.08, makeup=1.5)], sends=[(room, -16)], out=band)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.5, release=0.09), pj.slot('width', width=0.4, bassMono=180)], out=band)
    piano_s = s.strip('Piano', [pj.slot('eq', lowCut=180, freq4=4000, gain4=2, q4=0.7)], sends=[(room, -11)], pan=-0.15, out=band)
    wide_s = s.strip('Wide chords', [pj.slot('filter', type=1, cutoff=9000, reso=0.1), pj.slot('duck', listens=kick_s, depth=0.7, release=0.16), pj.slot('chorus', mix=0.3, rate=0.4, depth=0.4)],
                     sends=[(room, -9)], out=band)
    arp_s = s.strip('Harp', [pj.slot('delay', mix=0.25, time=5, feedback=0.35, tone=0.6)], sends=[(room, -10)], pan=0.25, out=band)
    hole_s = s.strip('Chip lead', [pj.slot('eq', lowCut=300, highCut=11000), pj.slot('delay', mix=0.15, time=5, feedback=0.25, tone=0.6)], sends=[(room, -12)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -6)], out=band)

    kick = s.ch('Kick', 'kit.house.kick', kick_s, volume=-4)
    clap = s.ch('Clap', 'kit.house.clap', drum_s, volume=-4)
    snare = s.ch('Snare', 'kit.house.snare', drum_s, volume=-5)
    hat = s.ch('Hat', 'kit.house.hat', drum_s, volume=-7, pan=0.2, choke=1)
    ohat = s.ch('Open hat', 'kit.house.open-hat', drum_s, volume=-6, pan=0.2, choke=1)
    shaker = s.ch('Shaker', 'kit.house.shaker', drum_s, volume=-8, pan=-0.25)
    crash = s.ch('Crash', 'drum.crash', drum_s, volume=-7, pan=-0.2)
    low = s.ch('Bass', 'bass.fm', bass_s, volume=-4)
    piano = s.ch('Piano', 'keys.piano-house', piano_s, volume=-4)
    wide = s.ch('Wide chords', 'lead.super', wide_s, volume=-9)
    harp = s.ch('Harp', 'pluck.arpa', arp_s, volume=-8)
    bells = s.ch('Bells', 'bell.glockenspiel', arp_s, volume=-12, pan=-0.3)
    chip = s.ch('Chip lead (the missing line)', 'lead.chip', hole_s, volume=-2, hole=True)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-12, decay=0.85)
    sweep = s.ch('Sweep', 'fx.barrido-arriba', fx_s, volume=-12)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-9)

    # ---- drums: four on the floor, clap on 2 and 4, the open hat between the beats
    beat = {kick: hits('x...x...x...x...|x...x...x...x...'), clap: hits('....x.......x...|....x.......x...'), ohat: hits('..o...o...o...o.|..o...o...o...o.'),
            hat: alive(hits('x.gxx.gxx.gxx.gx|x.gxx.gxx.gxx.gx', vel=0.8), 3), shaker: alive(hits('ogogogogogogogog|ogogogogogogogog', vel=0.7), 4)}
    turn = {kick: hits('x...x...x...x...|x...x...x...x.x.'), clap: hits('....x.......x...|....x.......x..x'), ohat: hits('..o...o...o...o.|..o...o...o.....'),
            hat: alive(hits('x.gxx.gxx.gxx.gx|x.gxx.gxx.gxx...', vel=0.8), 5), shaker: alive(hits('ogogogogogogogog|ogogogogogogog..', vel=0.7), 6)}
    fill = {kick: hits('x...x...x...x...|x...x...........'), clap: hits('....x.......x...|....x...........'), snare: hits('................|........x.x.xxxx', vel=0.85),
            ohat: hits('..o...o...o...o.|..o...o.........'), hat: alive(hits('x.gxx.gxx.gxx.gx|x.gxx.gx........', vel=0.8), 7), shaker: alive(hits('ogogogogogogogog|ogogogog........', vel=0.7), 8)}
    light = {kick: hits('x...x...x...x...|x...x...x...x...'), hat: alive(hits('x.gxx.gxx.gxx.gx|x.gxx.gxx.gxx.gx', vel=0.75), 9), shaker: alive(hits('ogogogogogogogog|ogogogogogogogog', vel=0.6), 10)}
    build = {snare: hits('x...x...x...x...|x.x.x.x.xxxxxxxx', vel=0.75), kick: hits('x...x...x...x...|x...x...x...x...')}
    tops = {hat: alive(hits('x.gxx.gxx.gxx.gx|x.gxx.gxx.gxx.gx', vel=0.7), 11), clap: hits('....x.......x...|....x.......x...', vel=0.7)}
    d_beat, d_turn, d_fill = s.pat('Four on the floor', 2, beat), s.pat('Four on the floor, turn', 2, turn), s.pat('Four on the floor, fill', 2, fill)
    d_light, d_build, d_tops = s.pat('Kick and hats', 2, light), s.pat('Snare build', 2, build), s.pat('Hats and clap', 2, tops)
    d_crash = s.pat('Crash', 1, {crash: hits('x')})

    b_verse = s.pat('Bass, between the beats', 4, {low: bass('r:2 R:2 r:2 O:2 r:2 R:2 r:2 O:2', V_ROOTS)})
    b_lift = s.pat('Bass, climbing', 8, {low: bass('R:2 R:2 R:2 R:2 R:2 R:2 R:2 O:2', L_ROOTS)})
    b_chorus = s.pat('Bass, chorus', 8, {low: bass('R:2 r:1 R:1 O:2 R:2 r:2 R:2 O:2 R:2', C_ROOTS)})
    b_break = s.pat('Bass, long', 4, {low: bars_of('a1:16 | g#1:16 | f#1:16 | d2:16', 4, vel=0.7, gate=0.95)})
    k_verse, k_lift, k_chorus = s.pat('Piano, verse', 4, {piano: push(VERSE)}), s.pat('Piano, lift', 8, {piano: push(LIFT, 0.74)}), s.pat('Piano, chorus', 8, {piano: push(CHORUS, 0.78)})
    k_break = s.pat('Piano, held', 4, {piano: held(VERSE, vel=0.6)})
    w_lift, w_chorus = s.pat('Wide chords, lift', 8, {wide: held(LIFT, vel=0.6, up=12)}), s.pat('Wide chords, chorus', 8, {wide: held(CHORUS, vel=0.7, up=12)})
    w_break = s.pat('Wide chords, break', 4, {wide: held(VERSE, vel=0.55, up=12)})
    h_verse = s.pat('Harp, verse', 4, {harp: alive(arp(VERSE, order=(0, 1, 2, 1, 0, 2, 1, 2), up=12, vel=0.6, accent=4), 12)})
    h_chorus = s.pat('Harp, chorus', 8, {harp: alive(arp(CHORUS, order=(0, 2, 1, 2, 0, 2, 1, 2), up=24, vel=0.6, accent=4), 13)})
    g_chorus = s.pat('Bells, chorus', 8, {bells: bars_of('f#6:8 a6:8 | e6:8 b6:8 | e6:8 g#6:8 | c#6:8 a6:8 | f#6:8 a6:8 | e6:8 b6:8 | e6:4 a6:4 c#7:8 | r:16', 8, vel=0.6)})
    m_a, m_a2 = s.pat('Chip, tune', 8, {chip: bars_of(TUNE, 8, vel=0.85)}), s.pat('Chip, tune goes up', 8, {chip: bars_of(TUNE2, 8, vel=0.85)})
    m_l = s.pat('Chip, climb', 8, {chip: bars_of(CLIMB, 8, vel=0.88)})
    m_h, m_h2, m_h3 = s.pat('Chip, hook', 8, {chip: bars_of(HOOK, 8, vel=0.9)}), s.pat('Chip, hook closes', 8, {chip: bars_of(HOOK2, 8, vel=0.92)}), s.pat('Chip, hook on top', 8, {chip: bars_of(HOOK3, 8, vel=0.95)})
    m_call, m_end = s.pat('Chip, call in the break', 8, {chip: bars_of(CALL, 8, vel=0.78)}), s.pat('Chip, last word', 8, {chip: bars_of(ENDING, 8, vel=0.82)})
    f_rise, f_sweep, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 1.5 * s.bar, 60, 0.8)]}), s.pat('Sweep', 2, {sweep: [pj.note(0, 1.9 * s.bar, 60, 0.8)]}), s.pat('Impact', 2, {boom: hits('X')})
    last = s.pat('Last chord', 4, {piano: tune('a2+e3+a3+c#4+e4:32', vel=0.7, gate=1), low: tune('a1:32', vel=0.75), bells: tune('a6:8 e6:8 a5:16', vel=0.6)})

    def drums(start, bars):
        for b in range(0, bars, 2):
            s.put('Drums', d_fill if b % 8 == 6 else d_turn if b % 4 == 2 else d_beat, start + b)

    # intro 0-8: the piano alone, then kick and hats
    s.mark(0, 'Intro'); s.put('Piano', k_verse, 0, 8); s.put('Drums', d_tops, 2, 2); s.put('Drums', d_light, 4, 2); s.put('Drums', d_build, 6); s.put('Effects', f_rise, 6)
    # verse 8-24
    s.mark(8, 'Verse'); s.put('Crash', d_crash, 8); s.put('Effects', f_boom, 8); drums(8, 16); s.put('Bass', b_verse, 8, 16); s.put('Piano', k_verse, 8, 16)
    s.put('Harp', h_verse, 16, 8); s.put('Chip', m_a, 8); s.put('Chip', m_a2, 16)
    # lift 24-32: chords that climb, long notes
    s.mark(24, 'Lift'); s.put('Crash', d_crash, 24); s.put('Drums', d_light, 24, 6); s.put('Drums', d_build, 30); s.put('Bass', b_lift, 24); s.put('Piano', k_lift, 24); s.put('Wide', w_lift, 24)
    s.put('Chip', m_l, 24); s.put('Effects', f_sweep, 30)
    # chorus 32-48
    s.mark(32, 'Chorus'); s.put('Crash', d_crash, 32); s.put('Effects', f_boom, 32); drums(32, 16); s.put('Bass', b_chorus, 32, 16); s.put('Piano', k_chorus, 32, 16); s.put('Wide', w_chorus, 32, 16)
    s.put('Harp', h_chorus, 40); s.put('Chip', m_h, 32); s.put('Chip', m_h2, 40); s.put('Crash', d_crash, 40)
    # break 48-56: held piano and wide chords, the kick comes back, half a bar of nothing
    s.mark(48, 'Break'); s.put('Effects', f_boom, 48); s.put('Piano', k_break, 48, 7.5); s.put('Wide', w_break, 48, 7.5); s.put('Bass', b_break, 52, 3.5); s.put('Drums', d_tops, 50, 2)
    s.put('Drums', d_light, 52, 2); s.put('Drums', d_build, 54, 1.5); s.put('Chip', m_call, 48, 7.5); s.put('Effects', f_rise, 54, 1.5); s.hush(band, 55.5)
    # last chorus 56-80: twice with everything, then once more with the top notes
    s.mark(56, 'Last chorus'); s.put('Crash', d_crash, 56); s.put('Effects', f_boom, 56); drums(56, 24); s.put('Bass', b_chorus, 56, 24); s.put('Piano', k_chorus, 56, 24)
    s.put('Wide', w_chorus, 56, 24); s.put('Harp', h_chorus, 56, 24); s.put('Bells', g_chorus, 64, 16); s.put('Chip', m_h, 56); s.put('Chip', m_h2, 64); s.put('Chip', m_h3, 72)
    s.put('Crash', d_crash, 64); s.put('Crash', d_crash, 72); s.put('Effects', f_boom, 72)
    # end 80-88: the first tune over the piano, the last chord
    s.mark(80, 'End'); s.put('Crash', d_crash, 80); s.put('Effects', f_boom, 80); s.put('Piano', k_verse, 80, 4); s.put('Drums', d_tops, 80, 4); s.put('Piano', last, 84); s.put('Chip', m_end, 80)

    s.auto('Piano comes near', ('strip', piano_s, 'volumeDb'), 0, [(0, -6, 0), (8, 0, 0)])
    s.auto('Wide chords open in the lift', ('slot', wide_s, 0, 'cutoff'), 24, [(0, 1200, 0.4), (8, 9000, 0)])
    s.auto('Wide chords in the break', ('slot', wide_s, 0, 'cutoff'), 48, [(0, 9000, -0.3), (2, 1500, 0), (7.5, 8000, 0.5), (8, 9000, 0)])
    s.auto('Hats fade at the end', ('strip', drum_s, 'volumeDb'), 80, [(0, -3, 0), (4, -24, 0)])
    finish(s, gain, glue=False, ceiling=-1.2)
    return s
