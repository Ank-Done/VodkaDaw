"""Hot Ink / Tinta caliente. Reggaetón, 94 bpm, E minor with the raised seventh, 52 bars (2:13).

Ink still warm from the rollers, a street party in front of the print shop. It begins with a guitar alone. The
line a player gets is the marimba. Phrases are four bars. Form: intro 4, verse 16, lift 4, chorus 8,
quiet part 8 (voices and clave only, ends in half a bar of nothing), chorus twice 8, end 4.

The tune in one line: (rest) b e g | f-sharp e b: three eighths up the chord, then down in 3+3+2, the rhythm of
the drums. The leap one waits for is the a5 over the B7 at the end of each phrase. It stays between a4 and c6."""
from music import Song, bars_of, hits, held, alive, tune, moved, finish
import project as pj

VERSE = [['e3', 'g3', 'b3'], ['e3', 'g3', 'c4'], ['e3', 'a3', 'c4'], ['d#3', 'f#3', 'a3', 'b3']]            # Em C Am B7
CHORUS = [['e3', 'g3', 'b3'], ['d3', 'g3', 'b3'], ['e3', 'g3', 'c4'], ['d#3', 'f#3', 'a3', 'b3']]           # Em G C B7
TUNE = ('r:2 b4:2 e5:2 g5:2 f#5:3 e5:3 b4:2 | c5:3 e5:3 g5:2 e5:4 r:4 | r:2 a4:2 c5:2 e5:2 d5:3 c5:3 a4:2 | b4:3 d#5:3 f#5:2 a5:4 r:4')
TUNE2 = ('r:2 b4:2 e5:2 g5:2 f#5:3 e5:3 b4:2 | c5:3 e5:3 g5:2 e5:4 r:4 | r:2 a4:2 c5:2 e5:2 d5:3 c5:3 e5:2 | f#5:3 d#5:3 b4:2 b4:4 r:4')
HOOK = ('e5:4 g5:2 b5:2 r:2 b5:2 a5:2 g5:2 | d5:4 g5:2 b5:2 r:2 a5:2 g5:2 f#5:2 | e5:4 g5:2 c6:2 r:2 b5:2 a5:2 g5:2 | f#5:3 f#5:3 d#5:2 b4:4 r:4')
HOOK2 = ('e5:4 g5:2 b5:2 r:2 b5:2 a5:2 g5:2 | d5:4 g5:2 b5:2 r:2 a5:2 g5:2 f#5:2 | e5:4 g5:2 c6:2 r:2 b5:2 a5:2 g5:2 | f#5:3 a5:3 b5:2 e5:4 r:4')
QUIET = 'r:16 | r:16 | r:2 a4:2 c5:2 e5:2 d5:3 c5:3 a4:2 | b4:8 r:8 | r:2 b4:2 e5:2 g5:2 f#5:3 e5:3 b4:2 | c5:8 r:8 | r:2 a4:2 c5:2 e5:2 d5:3 c5:3 e5:2 | f#5:3 a5:3 b5:2 r:8'


def strum(chords, vel=0.6):
    """The guitar on the off-beats: short chords on 1-and and 3-and, a pair into the next bar."""
    out = []
    for b, c in enumerate(chords):
        text = 'r:2 ' + '+'.join(c) + ':2 r:3 ' + '+'.join(c) + ':1 r:2 ' + '+'.join(c) + ':2 r:2 ' + '+'.join(c) + ':1 r:1'
        out += moved(tune(text, vel=vel, gate=0.8, up=12), b * 3840)
    return alive(out, 4)


def low(roots):
    """The bass with the drums' 3+3+2, a fifth at the end of the bar."""
    text = ' | '.join(f'{r}:3 r:3 {r}:2 r:3 {r}:3 {f}:2' for r, f in roots)
    return bars_of(text, len(roots), vel=0.85, gate=0.9)


def song(gain=0.0):
    s = Song('hot-ink', 'Hot Ink', 94, key={'root': 4, 'scale': 'harmonicMinor'}, preview=40)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.5, decay=1.6, damp=0.4, predelay=0.015, lowCut=250)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-16, ratio=3, attack=0.015, release=0.1, makeup=1.5)], sends=[(room, -14)], out=band)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.45, release=0.12)], out=band)
    gtr_s = s.strip('Guitar', [pj.slot('eq', lowCut=180, gain4=2)], sends=[(room, -10)], pan=-0.25, out=band)
    voice_s = s.strip('Voices', [pj.slot('chorus', mix=0.3)], sends=[(room, -5)], out=band)
    brass_s = s.strip('Brass', sends=[(room, -9)], pan=0.2, out=band)
    hole_s = s.strip('Marimba', [pj.slot('delay', mix=0.15, time=5, feedback=0.25, tone=0.6)], sends=[(room, -9)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -6)], out=band)

    kick = s.ch('Kick', 'kit.latin.kick', kick_s, volume=-4)
    snare = s.ch('Snare', 'kit.trap.snare', drum_s, volume=-1)
    rim = s.ch('Rim', 'drum.rim', drum_s, volume=-8, pan=-0.2)
    shaker = s.ch('Shaker', 'kit.latin.maraca', drum_s, volume=6, pan=0.3)
    hat = s.ch('Hat', 'kit.trap.hat', drum_s, volume=1, pan=0.15)
    clave = s.ch('Clave', 'kit.latin.clave', drum_s, volume=-2, pan=-0.35)
    timbal = s.ch('Timbales', 'kit.latin.timbal', drum_s, volume=-10, pan=0.25)
    conga = s.ch('Conga', 'kit.latin.conga-alta', drum_s, volume=-7, pan=-0.3)
    bass = s.ch('Bass', 'bass.redondo', bass_s, volume=0)
    gtr = s.ch('Guitar', 'pluck.nailon', gtr_s, volume=2)
    voices = s.ch('Voices', 'choir.oh', voice_s, volume=-11)
    brass = s.ch('Brass', 'brass.seccion', brass_s, volume=-2)
    mar = s.ch('Marimba (the missing line)', 'bell.marimba', hole_s, volume=5, hole=True)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-13, decay=0.8)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-9)

    # the dembow: kick on every beat, the snare's 3+3+2 across it
    d_a = {kick: hits('x...x...x...x...|x...x...x...x...'), snare: hits('...x..x....x..x.|...x..x....x..x.'), shaker: alive(hits('x.oxx.oxx.oxx.ox|x.oxx.oxx.oxx.ox', vel=0.9), 3),
           conga: hits('..........g..g..|......g...g..gx.')}
    d_turn = {kick: hits('x...x...x...x...|x...x...x...x...'), snare: hits('...x..x....x..x.|...x..x....x.xxx'), shaker: alive(hits('x.oxx.oxx.oxx.ox|x.oxx.oxx.ox....', vel=0.9), 5),
              conga: hits('..........g..g..|......g...g.....')}
    d_fill = {kick: hits('x...x...x...x...|x...x...x.......'), snare: hits('...x..x....x..x.|...x..x.........'), shaker: alive(hits('x.oxx.oxx.oxx.ox|x.oxx.ox........', vel=0.9), 6),
              timbal: tune('r:16 | r:8 e4:1 e4:1 e4:2@.95 c4:1 c4:1 a3:2@1', vel=0.8)}
    p_beat, p_turn, p_fill = s.pat('Dembow', 2, d_a), s.pat('Dembow, turn', 2, d_turn), s.pat('Dembow, timbal fill', 2, d_fill)
    p_hats = s.pat('Hats, fast', 2, {hat: alive(hits('x.x.x.xxx.x.x.x.|x.x.xxx.x.x.xxxx', vel=0.8), 8)})
    p_clave = s.pat('Clave', 2, {clave: hits('x..x..x...x.x...|x..x..x...x.x...')})
    p_thin = s.pat('Rim and shaker', 2, {rim: hits('...x..x....x..x.|...x..x....x..x.'), shaker: alive(hits('x.o.x.o.x.o.x.o.|x.o.x.o.x.o.x.o.', vel=0.8), 7)})
    p_roll = s.pat('Snare roll', 2, {snare: hits('x...x...x...x...|x.x.x.x.xxxx....', vel=0.75), kick: hits('x.......x.......|x...x...x.......')})

    b_verse = s.pat('Bass, verse', 4, {bass: low([('e1', 'b1'), ('c2', 'g1'), ('a1', 'e2'), ('b1', 'f#1')])})
    b_chorus = s.pat('Bass, chorus', 4, {bass: low([('e1', 'b1'), ('g1', 'd2'), ('c2', 'g1'), ('b1', 'd#2')])})
    g_intro = s.pat('Guitar, the tune alone', 4, {gtr: bars_of(TUNE, 4, vel=0.75, gate=1) + held([[c[0]] for c in VERSE], vel=0.55, up=-12)})
    g_verse, g_chorus = s.pat('Guitar, verse', 4, {gtr: strum(VERSE)}), s.pat('Guitar, chorus', 4, {gtr: strum(CHORUS, 0.66)})
    v_verse, v_chorus = s.pat('Voices, verse', 4, {voices: held(VERSE, vel=0.6, up=12)}), s.pat('Voices, chorus', 4, {voices: held(CHORUS, vel=0.7, up=12)})
    br = s.pat('Brass answers', 4, {brass: bars_of('r:10 b4+e5:2 r:2 b4+e5:2 | r:10 b4+d5:2 r:2 b4+d5:2 | r:10 c5+e5:2 r:2 c5+e5:2 | r:8 b4+d#5:3 b4+d#5:3 a4+d#5:2', 4, vel=0.8, gate=0.7)})
    m_a, m_a2 = s.pat('Marimba, tune', 4, {mar: bars_of(TUNE, 4, vel=0.85)}), s.pat('Marimba, tune closes', 4, {mar: bars_of(TUNE2, 4, vel=0.85)})
    m_h, m_h2 = s.pat('Marimba, hook', 4, {mar: bars_of(HOOK, 4, vel=0.9)}), s.pat('Marimba, hook closes', 4, {mar: bars_of(HOOK2, 4, vel=0.92)})
    m_q = s.pat('Marimba, quiet part', 8, {mar: bars_of(QUIET, 8, vel=0.75)})
    m_end = s.pat('Marimba, last word', 4, {mar: bars_of('r:2 b4:2 e5:2 g5:2 f#5:3 e5:3 b4:2 | e5:16 | r:16 | r:16', 4, vel=0.85)})
    last = s.pat('Last chord', 4, {gtr: tune('e3+b3+e4+g4+b4:32', vel=0.7, gate=1), bass: tune('e1:32', vel=0.8), voices: held([VERSE[0]], 3, vel=0.55, up=12)})
    f_rise, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 2 * s.bar, 60, 0.8)]}), s.pat('Impact', 2, {boom: hits('X')})

    def drums(start, bars, last=None):
        for b in range(0, bars, 2):
            s.put('Drums', last if last and b == bars - 2 else p_fill if b % 8 == 6 else p_turn if b % 4 == 2 else p_beat, start + b)

    s.mark(0, 'Intro'); s.put('Guitar', g_intro, 0); s.put('Clave', p_clave, 2, 2)
    s.mark(4, 'Verse'); drums(4, 16); s.put('Bass', b_verse, 4, 16); s.put('Guitar', g_verse, 4, 16); s.put('Clave', p_clave, 12, 8)
    for i in range(4):
        s.put('Marimba', m_a2 if i % 2 else m_a, 4 + 4 * i)
    s.put('Voices', v_verse, 12, 8)
    s.mark(20, 'Lift'); s.put('Drums', p_thin, 20, 2); s.put('Drums', p_roll, 22); s.put('Guitar', g_verse, 20, 4); s.put('Voices', v_verse, 20, 4); s.put('Effects', f_rise, 22)
    s.put('Marimba', m_a, 20)
    s.mark(24, 'Chorus'); s.put('Effects', f_boom, 24); drums(24, 8); s.put('Hats', p_hats, 24, 8); s.put('Bass', b_chorus, 24, 8); s.put('Guitar', g_chorus, 24, 8)
    s.put('Voices', v_chorus, 24, 8); s.put('Brass', br, 24, 8); s.put('Marimba', m_h, 24); s.put('Marimba', m_h2, 28)
    s.mark(32, 'Quiet part'); s.put('Voices', v_verse, 32, 7.5); s.put('Clave', p_clave, 32, 6); s.put('Guitar', g_verse, 36, 3.5); s.put('Marimba', m_q, 32, 7.5); s.hush(band, 39.5)
    s.mark(40, 'Chorus, twice'); s.put('Effects', f_boom, 40); drums(40, 8); s.put('Hats', p_hats, 40, 8); s.put('Bass', b_chorus, 40, 8); s.put('Guitar', g_chorus, 40, 8)
    s.put('Voices', v_chorus, 40, 8); s.put('Brass', br, 40, 8); s.put('Clave', p_clave, 40, 8); s.put('Marimba', m_h, 40); s.put('Marimba', m_h2, 44)
    s.mark(48, 'End'); s.put('Effects', f_boom, 48); s.put('Guitar', last, 48); s.put('Marimba', m_end, 48); s.put('Clave', p_clave, 48, 2)

    s.auto('Voices come in', ('strip', voice_s, 'volumeDb'), 12, [(0, -12, 0), (8, -3, 0), (12, 0, 0)])
    s.auto('Voices in the quiet part', ('strip', voice_s, 'volumeDb'), 32, [(0, 0, 0), (7.5, 4, 0), (8, 0, 0)])
    s.auto('Guitar in the quiet part', ('strip', gtr_s, 'volumeDb'), 36, [(0, -8, 0), (3.5, -2, 0), (4, 0, 0)])
    s.auto('Reverb grows in the lift', ('strip', room, 'volumeDb'), 20, [(0, 0, 0), (3.9, 5, 0), (4, 0, 0)])
    finish(s, gain, glue=False)
    return s
