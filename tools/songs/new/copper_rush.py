"""Copper Rush / Fiebre de cobre. Jungle, 164 bpm, F-sharp minor, 96 bars (2:20).

Molten copper running through the channels of the foundry. It begins without drums: glass chords and a bell. The
line a player gets is the snare of the breakbeat, so here one plays the drums. Phrases are eight bars. Form:
intro 16, break 16, reese 16, half time 16 (the drums leave, half a bar of nothing), drop 24, end 8.

The tune in one line (the bell): f-sharp a c-sharp | b a, three notes up in 3+3+2 and two long ones down, the
same shape on each chord. The leap one waits for is up to c-sharp 6. It stays between c-sharp 5 and c-sharp 6."""
from music import Song, bars_of, hits, held, alive, tune, moved, finish
import project as pj

CHORDS = [['a3', 'c#4', 'e4', 'g#4'], ['a3', 'c#4', 'e4', 'g#4'], ['a3', 'c#4', 'd4', 'f#4'], ['a3', 'c#4', 'd4', 'f#4'],
          ['a3', 'b3', 'd4', 'f#4'], ['a3', 'b3', 'd4', 'f#4'], ['g#3', 'b3', 'c#4', 'f#4'], ['g#3', 'b3', 'c#4', 'f4']]       # F#m9 Dmaj7 Bm9 C#7sus C#7
BELL = ('f#5:3 a5:3 c#6:2 b5:4 a5:4 | g#5:3 a5:3 e5:2 f#5:8 | f#5:3 a5:3 c#6:2 b5:4 a5:4 | f#5:3 e5:3 c#5:2 d5:8 | '
        'd5:3 f#5:3 b5:2 a5:4 f#5:4 | e5:3 f#5:3 c#5:2 d5:8 | c#5:3 f#5:3 g#5:2 b5:4 g#5:4 | f5:3 g#5:3 c#6:2 r:8')
SUB = 'f#1:16~ | f#1:12 a1:4 | d2:16~ | d2:12 c#2:4 | b1:16~ | b1:12 d2:4 | c#2:16~ | c#2:12 g#1:4'
REESE = ('f#2:3 r:3 f#2:2 r:2 a2:2 f#2:4 | r:6 e2:2 f#2:3 r:1 c#3:4 | d2:3 r:3 d2:2 r:2 f#2:2 d2:4 | r:6 c#2:2 d2:3 r:1 a2:4 | '
         'b1:3 r:3 b1:2 r:2 d2:2 b1:4 | r:6 a1:2 b1:3 r:1 f#2:4 | c#2:3 r:3 c#2:2 r:2 g#2:2 c#2:4 | r:6 b1:2 c#2:3 r:1 f2:4')


def song(gain=0.0):
    s = Song('copper-rush', 'Copper Rush', 164, key={'root': 6, 'scale': 'minor'}, preview=64)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.8, decay=3.2, damp=0.4, predelay=0.02, lowCut=300)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('drive', mix=0.4, type=0, amount=0.35), pj.slot('comp', threshold=-18, ratio=4, attack=0.008, release=0.08, makeup=2)], sends=[(room, -18)], out=band)
    hole_s = s.strip('Snare', [pj.slot('reverb', mix=0.16, size=0.4, decay=0.7, damp=0.3, lowCut=350)], out=band)
    sub_s = s.strip('Sub', [pj.slot('duck', listens=kick_s, depth=0.4, release=0.08)], out=band)
    reese_s = s.strip('Reese', [pj.slot('eq', lowCut=90), pj.slot('filter', type=1, cutoff=900, reso=0.2), pj.slot('duck', listens=kick_s, depth=0.3, release=0.08)], out=band)
    pad_s = s.strip('Glass chords', [pj.slot('filter', type=0, cutoff=5000, reso=0.1), pj.slot('chorus', mix=0.4)], sends=[(room, -5)], out=band)
    bell_s = s.strip('Bell', [pj.slot('delay', mix=0.3, time=6, feedback=0.45, tone=0.6)], sends=[(room, -7)], out=band)
    str_s = s.strip('Strings', sends=[(room, -8)], pan=-0.2, out=band)
    fx_s = s.strip('Effects', sends=[(room, -5)], out=band)

    kick = s.ch('Kick', 'kit.dnb.kick', kick_s, volume=-5)
    snare = s.ch('Snare (the missing line)', 'kit.dnb.snare', hole_s, volume=-1, hole=True)
    ghost = s.ch('Ghost snare', 'kit.breaks.snare', drum_s, volume=-9, pan=0.1)
    hat = s.ch('Hat', 'kit.dnb.hat', drum_s, volume=-1, pan=0.25, choke=1)
    ohat = s.ch('Open hat', 'kit.dnb.open-hat', drum_s, volume=-2, pan=0.25, choke=1)
    ride = s.ch('Ride', 'kit.dnb.ride', drum_s, volume=-6, pan=-0.3)
    crash = s.ch('Crash', 'kit.breaks.crash', drum_s, volume=-3, pan=-0.1)
    sub = s.ch('Sub', 'bass.sub', sub_s, volume=-4.5)
    reese = s.ch('Reese', 'bass.reese', reese_s, volume=-2)
    pad = s.ch('Glass chords', 'pad.cristal', pad_s, volume=0)
    bell = s.ch('Bell', 'bell.fm', bell_s, volume=0, pan=0.15)
    strings = s.ch('Strings', 'strings.cortas', str_s, volume=-5)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-12, decay=0.9)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-7)

    def beat(name, k, sn, g, h, o='................|................'):
        rest = s.pat(name, 2, {kick: hits(k), ghost: hits(g), hat: alive(hits(h, vel=0.9), len(name)), ohat: hits(o)})
        return rest, s.pat(name + ', snare', 2, {snare: hits(sn)})

    a, a_sn = beat('Break', 'x.........x.....|x.....x...x.....', '....x.......x...|....x..x....x...', '.......g.g.....g|.........g.g...g', 'x.x.x.xxx.x.x.x.|x.x.x.x.x.xxx.x.', '..............x.|................')
    b, b_sn = beat('Break, busier', 'x.....x...x.....|x..x......x.....', '....x.....x.x...|....x..x.x..x.x.', '.......g.......g|......g....g....', 'x.x.xxx.x.x.x.xx|x.x.x.xxx.x.x.x.', '................|..............x.')
    f, f_sn = beat('Break, fill', 'x.........x.....|x.....x.........', '....x.......x...|....x..x..x.x.x.', '.......g.g.....g|................', 'x.x.x.xxx.x.x.x.|x.x.x.x.........')
    h, h_sn = beat('Half time', 'x.....x.........|x.........x.....', '........x.......|........x.....x.', '..............g.|....g...........', 'x...x...x...x...|x...x...x...x.x.')
    rides = s.pat('Ride', 2, {ride: hits('x.x.x.x.x.x.x.x.|x.x.x.x.x.x.x.xx')})
    hats_only = s.pat('Hats alone', 2, {hat: alive(hits('x...x...x...x.x.|x...x..xx...x...', vel=0.8), 4)})
    cr = s.pat('Crash', 1, {crash: hits('x')})
    chords = s.pat('Glass chords', 8, {pad: held(CHORDS, vel=0.62)})
    bells = s.pat('Bell tune', 8, {bell: bars_of(BELL, 8, vel=0.8, gate=1)})
    bells_soft = s.pat('Bell tune, first half only', 8, {bell: bars_of(' | '.join(BELL.split(' | ')[:2] + ['r:16', 'r:16'] + BELL.split(' | ')[4:6] + ['r:16', 'r:16']), 8, vel=0.7, gate=1)})
    subs = s.pat('Sub', 8, {sub: bars_of(SUB, 8, vel=0.85, gate=1)})
    reeses = s.pat('Reese line', 8, {reese: alive(bars_of(REESE, 8, vel=0.85, gate=0.92), 12)})
    stabs = s.pat('String stabs', 8, {strings: alive([n for i, c in enumerate(CHORDS) for n in moved(tune('r:6 ' + '+'.join(c) + ':2 r:4 ' + '+'.join(c) + ':2 r:2', vel=0.75, gate=0.6, up=12), i * s.bar)], 8)})
    f_rise, f_boom = s.pat('Riser', 4, {riser: [pj.note(0, 3.5 * s.bar, 60, 0.85)]}), s.pat('Impact', 2, {boom: hits('X')})
    last = s.pat('Last chord', 8, {pad: held([CHORDS[0]], 6, vel=0.6), bell: bars_of('f#5:3 a5:3 c#6:2 b5:4 a5:4 | f#5:16 | r:16 | r:16 | r:16 | r:16 | r:16 | r:16', 8, vel=0.75, gate=1), sub: tune('f#1:64', vel=0.8)})

    def drums(start, bars, busy=False):
        for i in range(0, bars, 2):
            rest, sn = (f, f_sn) if i % 8 == 6 else (b, b_sn) if (busy and i % 4 == 2) or i % 8 == 4 else (a, a_sn)
            s.put('Drums', rest, start + i); s.put('Snare', sn, start + i)

    s.mark(0, 'Intro'); s.put('Chords', chords, 0, 16); s.put('Bell', bells_soft, 0); s.put('Bell', bells, 8); s.put('Hats', hats_only, 8, 8); s.put('Effects', f_rise, 12)
    s.mark(16, 'Break'); s.put('Crash', cr, 16); s.put('Effects', f_boom, 16); drums(16, 16); s.put('Sub', subs, 16, 16); s.put('Chords', chords, 16, 16); s.put('Bell', bells_soft, 24)
    s.mark(32, 'Reese'); s.put('Crash', cr, 32); drums(32, 16, busy=True); s.put('Sub', subs, 32, 16); s.put('Reese', reeses, 32, 16); s.put('Chords', chords, 32, 16); s.put('Bell', bells, 40)
    s.mark(48, 'Half time'); s.put('Effects', f_boom, 48)
    for i in range(0, 8, 2):
        s.put('Drums', h, 48 + i); s.put('Snare', h_sn, 48 + i)
    s.put('Sub', subs, 48, 8); s.put('Chords', chords, 48, 15.5); s.put('Bell', bells, 48); s.put('Bell', bells, 56, 7.5); s.put('Hats', hats_only, 56, 6); s.put('Effects', f_rise, 60, 3.5)
    s.put('Snare', f_sn, 60); s.put('Snare', b_sn, 62, 1.5); s.hush(band, 63.5)
    s.mark(64, 'Drop'); s.put('Crash', cr, 64); s.put('Effects', f_boom, 64); drums(64, 24, busy=True); s.put('Ride', rides, 72, 16); s.put('Sub', subs, 64, 24); s.put('Reese', reeses, 64, 24)
    s.put('Chords', chords, 64, 24); s.put('Bell', bells, 64, 24); s.put('Strings', stabs, 72, 16); s.put('Crash', cr, 72); s.put('Crash', cr, 80)
    s.mark(88, 'End'); s.put('Crash', cr, 88); s.put('Effects', f_boom, 88); s.put('Chords', last, 88); s.put('Hats', hats_only, 88, 4)

    cut = ('slot', pad_s, 0, 'cutoff')
    s.auto('Chords open', cut, 0, [(0, 500, 0.3), (16, 5000, 0)])
    s.auto('Chords close and burst open', cut, 48, [(0, 5000, 0), (8, 1200, 0), (15.5, 600, 0), (16, 8000, 0)])
    s.auto('Reese opens', ('slot', reese_s, 1, 'cutoff'), 32, [(0, 350, 0.3), (16, 1500, 0)])
    s.auto('Reese in the drop', ('slot', reese_s, 1, 'cutoff'), 64, [(0, 900, 0), (8, 2400, 0), (16, 1200, 0), (24, 3000, 0)])
    s.auto('Chords low in the intro', ('strip', pad_s, 'volumeDb'), 0, [(0, -8, 0), (14, -3, 0), (16, 0, 0)])
    s.auto('Chords low in the half time', ('strip', pad_s, 'volumeDb'), 56, [(0, -6, 0), (7.5, -2, 0), (8, 0, 0)])
    s.auto('Bell far away', ('strip', bell_s, 'volumeDb'), 0, [(0, -10, 0), (16, -3, 0)])
    finish(s, gain, glue=False)
    return s
