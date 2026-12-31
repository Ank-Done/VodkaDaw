"""Neon Ink / Tinta de neón. Synthwave, 100 bpm, A minor, 60 bars (2:24).

The night shift of a printing house under neon signs. The tune (the line a player gets) is a repeated note that
steps down, e e d c a: easy to remember, on the beat and just around it. Form: intro 8, verse 16, lift 8,
break 8 (it ends in half a bar of nothing), climax 16, end 4.

The tune in one line: e e d c a (on 1, 2, 2-and, 3, 4), answered a third lower; the leap one waits for is the a5 in
the sixth bar. It stays between g4 and c6."""
from music import Song, bars_of, hits, arp, held, moved, alive, tune, finish
import project as pj

VERSE = [['c4', 'e4', 'g4', 'b4'], ['c4', 'e4', 'f4', 'a4'], ['c4', 'd4', 'e4', 'g4'], ['b3', 'd4', 'e4', 'g4']]          # Am9 Fmaj7 Cadd9 Em7
LIFT = [['c4', 'd4', 'f4', 'a4'], ['b3', 'd4', 'g4', 'a4'], ['b3', 'd4', 'e4', 'g4'], ['a3', 'c4', 'e4', 'g4'],
        ['c4', 'd4', 'f4', 'a4'], ['b3', 'd4', 'f4', 'g4'], ['a3', 'c4', 'e4', 'f4'], ['g#3', 'b3', 'd4', 'e4']]             # Dm7 Gadd9 Em7 Am7 Dm7 G7 Fmaj7 E7
VERSE_BASS = [('a1', 'g1'), ('f1', 'b1'), ('c2', 'd2'), ('e1', 'b1')]
LIFT_BASS = [('d2', 'f#1'), ('g1', 'f1'), ('e1', 'g1'), ('a1', 'c2'), ('d2', 'f#1'), ('g1', 'g1'), ('f1', 'f1'), ('e1', 'g#1')]


def rolling(roots, busy=False):
    """The rolling bass: eighths on the root with the octave on the off-beats and a step into the next chord."""
    text = []
    for i, (root, lead) in enumerate(roots):
        high = root[:-1] + str(int(root[-1]) + 1)
        if busy and i % 2 == 1:
            text.append(f'{root}:2 {root}:1 {root}:1 {high}:2 {root}:2 {root}:2 {high}:1 {root}:1 {high}:2 {lead}:2')
        else:
            text.append(f'{root}:2 {root}:2 {high}:2 {root}:2 {root}:2 {root}:2 {high}:2 {lead}:2')
    return alive(bars_of(' '.join(text), len(roots), vel=0.82, gate=0.8), 7)


THEME_A = ('e5:2 r:2 e5:2 d5:2 c5:4 a4:4 | c5:2 r:2 c5:2 b4:2 a4:4 r:4 | g4:2 r:2 g4:2 a4:2 c5:2 d5:2 e5:4 | d5:6 b4:2 g4:4 r:4 | '
           'e5:2 r:2 e5:2 d5:2 c5:4 e5:4 | a5:6 g5:2 e5:4 r:4 | g5:2 r:2 e5:2 d5:2 c5:2 d5:2 e5:4 | d5:8 r:8')
THEME_A2 = ('e5:2 r:2 e5:2 d5:2 c5:4 a4:4 | c5:2 r:2 c5:2 b4:2 a4:4 r:4 | g4:2 r:2 g4:2 a4:2 c5:2 d5:2 e5:4 | g5:6 e5:2 d5:4 r:4 | '
           'e5:2 r:2 e5:2 d5:2 c5:4 e5:4 | a5:6 g5:2 e5:4 r:4 | c6:2 r:2 b5:2 a5:2 g5:2 e5:2 d5:4 | e5:8 r:8')
THEME_B = ('a5:3 g5:3 f5:2 r:2 d5:2 f5:4 | g5:3 f5:3 d5:2 r:2 b4:2 d5:4 | g5:3 e5:3 d5:2 r:2 b4:2 e5:4 | e5:6 c5:2 a4:4 r:4 | '
           'a5:3 g5:3 f5:2 r:2 d5:2 f5:4 | g5:3 f5:3 d5:2 r:2 g5:2 b5:4 | c6:6 a5:2 f5:4 a5:4 | g#5:8 e5:4 r:4')
THEME_B2 = ('a5:3 g5:3 f5:2 r:2 d5:2 f5:4 | g5:3 f5:3 d5:2 r:2 b4:2 d5:4 | g5:3 e5:3 d5:2 r:2 b4:2 e5:4 | e5:6 c5:2 a4:4 r:4 | '
            'a5:3 g5:3 f5:2 r:2 d5:2 a5:4 | b5:3 a5:3 g5:2 r:2 g5:2 b5:4 | c6:6 a5:2 c6:4 b5:4 | c6:8 a5:4 r:4')
BREAK_CALL = 'e5:2 r:2 e5:2 d5:2 c5:4 r:4 | r:16 | c5:2 r:2 c5:2 b4:2 a4:4 r:4 | r:16 | e5:2 r:2 e5:2 d5:2 c5:4 a4:4 | r:16 | g4:2 a4:2 c5:2 d5:2 e5:2 g5:2 a5:4 | b5:8 r:8'
COUNTER = 'f4:8~ a4:8 | g4:8~ b4:8 | g4:8~ b4:8 | a4:8~ c5:8 | f4:8~ a4:8 | g4:8~ d5:8 | e5:8~ f5:8 | e5:12 d5:4'
ENDING = 'e5:2 r:2 e5:2 d5:2 c5:4 a4:4 | c5:2 r:2 c5:2 b4:2 a4:8 | r:16 | r:16'


def song(gain=0.0):
    s = Song('neon-ink', 'Neon Ink', 100, key={'root': 9, 'scale': 'minor'}, preview=40)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.7, decay=2.8, damp=0.5, predelay=0.02, lowCut=250)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-16, ratio=3, attack=0.02, release=0.12, makeup=1.5)], sends=[(room, -16)], out=band)
    snare_s = s.strip('Snare', [pj.slot('reverb', mix=0.28, size=0.6, decay=1.1, damp=0.3, predelay=0.01, lowCut=300)], out=drum_s)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.35, release=0.12), pj.slot('width', width=0.6, bassMono=160)], out=band)
    pad_s = s.strip('Chords', [pj.slot('filter', type=1, cutoff=6000, reso=0.12), pj.slot('duck', listens=kick_s, depth=0.5, release=0.25),
                               pj.slot('chorus', mix=0.35, rate=0.3, depth=0.5)], sends=[(room, -9)], out=band)
    arp_s = s.strip('Arp', [pj.slot('delay', mix=0.3, time=6, feedback=0.42, tone=0.5)], sends=[(room, -14)], out=band)
    lead_s = s.strip('Lead', [pj.slot('delay', mix=0.22, time=8, feedback=0.3, tone=0.5)], sends=[(room, -10)], out=band)
    hole_s = s.strip('Melody', [pj.slot('delay', mix=0.18, time=6, feedback=0.3, tone=0.6)], sends=[(room, -11)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -6)], out=band)

    kick = s.ch('Kick', 'kit.house.kick', kick_s, volume=-6)
    snare = s.ch('Snare', 'kit.house.snare', snare_s, volume=-1.5)
    clap = s.ch('Clap', 'kit.house.clap', snare_s, volume=-6)
    hat = s.ch('Hat', 'kit.house.hat', drum_s, volume=-2, pan=0.2, choke=1)
    ohat = s.ch('Open hat', 'kit.house.open-hat', drum_s, volume=-4, pan=0.2, choke=1)
    tom = s.ch('Toms', 'drum.tom', drum_s, volume=-10, pan=-0.15)
    crash = s.ch('Crash', 'drum.crash', drum_s, volume=-4, pan=-0.2)
    bass = s.ch('Bass', 'bass.punteado', bass_s, volume=-5.5)
    pad = s.ch('Pad', 'pad.noche', pad_s, volume=-2.5)
    keys = s.ch('Keys', 'keys.piano-sintetico', pad_s, volume=-3.5, pan=-0.2)
    arpc = s.ch('Arp', 'pluck.corto', arp_s, volume=-3, pan=0.25)
    lead = s.ch('Counter line', 'lead.deslizante', lead_s, volume=-4, pan=-0.1)
    mel = s.ch('Melody (the missing line)', 'pluck.brillante', hole_s, volume=2, hole=True)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-9, decay=0.85)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-9)

    # ---- drums: two bars that differ, a small fill every fourth bar, toms every eighth
    beat = {kick: hits('x.......x.x.....|x.....x.x.......'), snare: hits('....X..g....X...|....X..g.g..X...'),
            clap: hits('....x.......x...|....x.......x...'), hat: hits('x.o.x.ogx.o.x.o.|x.o.x.ogx.o.x.g.'), ohat: hits('..............o.|..............x.')}
    turn = {kick: hits('x.......x.x.....|x.....x.x.....x.'), snare: hits('....X..g....X...|....X..g.g..X.xx'),
            clap: hits('....x.......x...|....x.......x...'), hat: hits('x.o.x.ogx.o.x.o.|x.o.x.ogx.o.....'), ohat: hits('..............o.|................')}
    fill = {kick: hits('x.......x.x.....|x.....x.x.......'), snare: hits('....X..g....X...|....X...x.x.....'),
            hat: hits('x.o.x.ogx.o.x.o.|x.o.x.o.........'), tom: tune('r:16 | r:8 r:2 g4:1 g4:1 e4:2@.9 c4:2@1', vel=0.8), clap: hits('....x.......x...|....x...........')}
    light = {hat: hits('x.o.x.o.x.o.x.o.|x.o.x.ogx.o.x.g.'), kick: hits('x...............|x.........x.....')}
    build = {snare: hits('x...x...x...x...|x.x.x.x.........', vel=0.8), kick: hits('x.......x.......|x...x...x...x...'), tom: tune('r:16 | r:4 e4:2 c4:2 r:8', vel=0.9)}
    d_beat, d_turn, d_fill = s.pat('Beat', 2, beat), s.pat('Beat, turn', 2, turn), s.pat('Beat, tom fill', 2, fill)
    d_light, d_build = s.pat('Hats alone', 2, light), s.pat('Snare build', 2, build)
    d_crash = s.pat('Crash', 1, {crash: hits('x')})

    b_verse, b_lift = s.pat('Bass, verse', 4, {bass: rolling(VERSE_BASS)}), s.pat('Bass, lift', 8, {bass: rolling(LIFT_BASS, busy=True)})
    b_long = s.pat('Bass, long notes', 4, {bass: bars_of('a1:16 | f1:16 | c2:16 | e1:12 b1:4', 4, vel=0.75)})
    b_back = s.pat('Bass, coming back', 2, {bass: bars_of('c2:16 | e1:8 r:8', 2, vel=0.75)})
    p_verse, p_lift = s.pat('Chords, verse', 4, {pad: held(VERSE, vel=0.62)}), s.pat('Chords, lift', 8, {pad: held(LIFT, vel=0.66)})
    k_lift = s.pat('Keys, off-beat', 8, {keys: alive([n for b, c in enumerate(LIFT) for n in moved(tune('r:2 ' + '+'.join(c) + ':2 r:4 ' + '+'.join(c) + ':3 r:1 ' + '+'.join(c) + ':2 r:2', vel=0.7, gate=0.7), b * s.bar)], 3)})
    a_verse = s.pat('Arp, verse', 4, {arpc: alive(arp(VERSE, up=12, vel=0.62), 11)})
    a_lift = s.pat('Arp, lift', 8, {arpc: alive(arp(LIFT, order=(0, 2, 1, 3, 2, 3, 1, 2), up=12, vel=0.66), 12)})
    m_a, m_a2 = s.pat('Melody A', 8, {mel: bars_of(THEME_A, 8, vel=0.85)}), s.pat('Melody A, second time', 8, {mel: bars_of(THEME_A2, 8, vel=0.85)})
    m_b, m_b2 = s.pat('Melody B', 8, {mel: bars_of(THEME_B, 8, vel=0.88)}), s.pat('Melody B, last time', 8, {mel: bars_of(THEME_B2, 8, vel=0.92)})
    m_break, m_end = s.pat('Melody, call in the break', 8, {mel: bars_of(BREAK_CALL, 8, vel=0.78)}), s.pat('Melody, ending', 4, {mel: bars_of(ENDING, 4, vel=0.8)})
    c_line = s.pat('Counter line', 8, {lead: bars_of(COUNTER, 8, vel=0.7, gate=0.98)})
    c_high = s.pat('Counter line, octave up', 8, {lead: bars_of(COUNTER, 8, vel=0.74, gate=0.98, up=12)})
    f_rise, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 1.5 * s.bar, 60, 0.8)]}), s.pat('Impact', 2, {boom: hits('X')})
    p_end = s.pat('Last chord', 4, {pad: held([VERSE[0]], 4, vel=0.6), bass: bars_of('a1:16~ a1:16~ a1:16 r:16', 4, vel=0.7), keys: tune('a3+e4+b4+c5:32', vel=0.6)})

    def drums(start, bars, last=None):
        """A drum part of so many bars: turn every fourth bar, tom fill every eighth, `last` for the final two."""
        for b in range(0, bars, 2):
            p = d_fill if b % 8 == 6 else d_turn if b % 4 == 2 else d_beat
            s.put('Drums', last if last and b == bars - 2 else p, start + b)

    # intro 0-8
    s.mark(0, 'Intro'); s.put('Chords', p_verse, 0, 8); s.put('Arp', a_verse, 4, 4); s.put('Drums', d_fill, 6)
    s.put('Effects', f_rise, 6)
    # verse 8-24
    s.mark(8, 'Verse'); s.put('Crash', d_crash, 8); s.put('Effects', f_boom, 8); drums(8, 16); s.put('Bass', b_verse, 8, 16); s.put('Chords', p_verse, 8, 16)
    s.put('Arp', a_verse, 8, 16); s.put('Melody', m_a, 8); s.put('Melody', m_a2, 16); s.put('Effects', f_rise, 22)
    # lift 24-32
    s.mark(24, 'Lift'); s.put('Crash', d_crash, 24); drums(24, 8); s.put('Bass', b_lift, 24); s.put('Chords', p_lift, 24); s.put('Keys', k_lift, 24)
    s.put('Arp', a_lift, 24); s.put('Melody', m_b, 24)
    # break 32-40
    s.mark(32, 'Break'); s.put('Effects', f_boom, 32); s.put('Chords', p_verse, 32, 8); s.put('Arp', a_verse, 32, 8); s.put('Bass', b_back, 38); s.hush(band, 39.5)
    s.put('Drums', d_light, 36, 2); s.put('Drums', d_build, 38); s.put('Melody', m_break, 32); s.put('Effects', f_rise, 38)
    # climax 40-56
    s.mark(40, 'Climax'); s.put('Crash', d_crash, 40); s.put('Effects', f_boom, 40); drums(40, 16); s.put('Bass', b_lift, 40, 16); s.put('Chords', p_lift, 40, 16)
    s.put('Keys', k_lift, 40, 16); s.put('Arp', a_lift, 40, 16); s.put('Melody', m_b, 40); s.put('Melody', m_b2, 48); s.put('Lead', c_line, 40); s.put('Lead', c_high, 48)
    s.put('Crash', d_crash, 48)
    # end 56-60
    s.mark(56, 'End'); s.put('Crash', d_crash, 56); s.put('Effects', f_boom, 56); s.put('Chords', p_end, 56); s.put('Melody', m_end, 56); s.put('Arp', a_verse, 56, 2)

    # ---- what moves: the chords open in the intro, close in the break and open into the climax
    s.auto('Chords open', ('slot', pad_s, 0, 'cutoff'), 0, [(0, 350, 0.4), (8, 6000, 0)])
    s.auto('Chords come up', ('strip', pad_s, 'volumeDb'), 0, [(0, -15, 0), (6, -8, 0), (8, 0, 0)])
    s.auto('Chords step back', ('strip', pad_s, 'volumeDb'), 32, [(0, -11, 0), (6, -8, 0), (8, 0, 0)])
    s.auto('Chords close and open', ('slot', pad_s, 0, 'cutoff'), 32, [(0, 6000, -0.3), (2, 700, 0), (6, 900, 0.5), (8, 9000, 0)])
    s.auto('Arp comes nearer', ('strip', arp_s, 'volumeDb'), 4, [(0, -20, 0), (4, -5, 0)])
    s.auto('Arp in the break', ('strip', arp_s, 'volumeDb'), 32, [(0, -12, 0), (6, -6, 0), (8, 0, 0)])
    s.auto('Ending fades', ('strip', arp_s, 'volumeDb'), 56, [(0, 0, 0), (2, -30, 0)])
    finish(s, gain, glue=False)
    return s
