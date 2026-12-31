"""Iron Parade / Desfile de hierro. Orchestral march with a sub bass under it, 144 bpm, C minor, 80 bars (2:13).

The print workers march out with their iron tools on their shoulders. It begins with the snare drum alone. The
line a player gets is the brass. Phrases are sixteen bars (eight and eight). Form: drums 8, march 16, march with
bells 16, trio in E-flat major 16 (voices and kettledrums, ends in half a bar of nothing), full march 16, coda 8
that ends in C major.

The tune in one line: c c g | e-flat d c, long-short-long, the dotted step of a march, then down the scale. The
leap one waits for is the fifth up in every bar (c to g, c to a-flat, f to c). It stays between c4 and e-flat 5."""
from music import Song, bars_of, hits, held, alive, tune, moved, finish
import project as pj

T1 = ('c4:3 c4:1 g4:4 eb4:3 d4:1 c4:4 | c4:3 c4:1 ab4:4 g4:3 f4:1 eb4:4 | f4:3 f4:1 c5:4 ab4:3 g4:1 f4:4 | g4:6 r:2 b4:4 g4:4 | '
      'c4:3 c4:1 g4:4 eb4:3 d4:1 c4:4 | c4:3 c4:1 ab4:4 g4:3 f4:1 eb4:4 | eb4:3 f4:1 g4:4 f4:3 eb4:1 d4:4 | c4:8 r:8')
T2 = ('eb4:3 eb4:1 c5:4 g4:3 f4:1 eb4:4 | eb4:3 eb4:1 c5:4 bb4:3 ab4:1 g4:4 | ab4:3 ab4:1 eb5:4 c5:3 bb4:1 ab4:4 | g4:6 r:2 d5:4 b4:4 | '
      'c5:3 c5:1 g4:4 eb4:3 d4:1 c4:4 | c4:3 c4:1 ab4:4 g4:3 f4:1 eb4:4 | f4:3 g4:1 ab4:4 g4:3 f4:1 d4:4 | c4:8 r:8')
TRIO1 = 'r:16 | r:16 | r:16 | r:8 eb4:3 f4:1 g4:4 | r:16 | r:16 | r:16 | r:8 g4:3 g4:1 g4:4'
TRIO2 = 'bb4:8 g4:8 | f4:8 d4:8 | eb4:8 g4:8 | ab4:6 r:2 c5:4 ab4:4 | bb4:8 g4:8 | f4:8 bb4:8 | c5:8 ab4:8 | g4:6 r:10'
CODA = 'c4:3 c4:1 g4:4 e4:3 d4:1 c4:4 | c4:3 c4:1 g4:4 c5:8 | g4:3 g4:1 c5:4 e5:8 | r:16 | c5:16~ | c5:8 r:8 | c4:4 r:12 | r:16'
MARCH = [['c', 'eb4+g4'], ['ab', 'eb4+ab4'], ['f', 'f4+ab4'], ['g', 'd4+g4'], ['c', 'eb4+g4'], ['ab', 'eb4+ab4'], ['fg', ''], ['c', 'eb4+g4']]
BASS = {'c': 'c2:4 r:4 g1:4 r:4', 'ab': 'ab1:4 r:4 eb2:4 r:4', 'f': 'f1:4 r:4 c2:4 r:4', 'g': 'g1:4 r:4 d2:4 r:4', 'fg': 'f1:4 r:4 g1:4 r:4', 'eb': 'eb2:4 r:4 bb1:4 r:4',
        'bb': 'bb1:4 r:4 f1:4 r:4', 'bbd': 'd2:4 r:4 bb1:4 r:4'}
TRIO = [(['g3', 'bb3', 'eb4'], 'eb'), (['f3', 'bb3', 'd4'], 'bbd'), (['g3', 'c4', 'eb4'], 'c'), (['ab3', 'c4', 'eb4'], 'ab'),
        (['g3', 'bb3', 'eb4'], 'eb'), (['f3', 'bb3', 'd4'], 'bb'), (['ab3', 'c4', 'eb4'], 'ab'), (['g3', 'b3', 'd4'], 'g')]
MINOR = [['g3', 'c4', 'eb4'], ['ab3', 'c4', 'eb4'], ['ab3', 'c4', 'f4'], ['g3', 'b3', 'd4'], ['g3', 'c4', 'eb4'], ['ab3', 'c4', 'eb4'], ['ab3', 'c4', 'f4'], ['g3', 'c4', 'eb4']]


def song(gain=0.0):
    s = Song('iron-parade', 'Iron Parade', 144, key={'root': 0, 'scale': 'minor'}, preview=56)
    band = s.strip('Band')
    hall = s.strip('Hall', [pj.slot('reverb', size=0.9, decay=2.6, damp=0.45, predelay=0.03, lowCut=200)], out=band)
    kick_s = s.strip('Bass drum', sends=[(hall, -12)], out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-18, ratio=2.5, attack=0.02, release=0.12, makeup=1.5)], sends=[(hall, -9)], out=band)
    low_s = s.strip('Low brass and sub', [pj.slot('duck', listens=kick_s, depth=0.25, release=0.1)], sends=[(hall, -14)], out=band)
    str_s = s.strip('Strings', sends=[(hall, -8)], pan=-0.25, out=band)
    voice_s = s.strip('Voices', sends=[(hall, -4)], out=band)
    bell_s = s.strip('Bells', sends=[(hall, -6)], pan=0.3, out=band)
    hole_s = s.strip('Brass', [pj.slot('eq', gain4=2.5)], sends=[(hall, -8)], out=band)
    fx_s = s.strip('Effects', sends=[(hall, -5)], out=band)

    kick = s.ch('Bass drum', 'drum.kick', kick_s, volume=-8, tune=-3, decay=0.6)
    snare = s.ch('Snare drum', 'kit.breaks.snare', drum_s, volume=-7, decay=0.4)
    crash = s.ch('Cymbals', 'drum.crash', drum_s, volume=-5)
    timp = s.ch('Kettledrums', 'drum.tom', drum_s, volume=-5, decay=0.7, pan=0.15)
    low = s.ch('Low brass', 'brass.grave', low_s, volume=-4)
    sub = s.ch('Sub', 'bass.sub', low_s, volume=-9)
    strings = s.ch('Strings', 'strings.cortas', str_s, volume=-6)
    voices = s.ch('Voices', 'choir.ah', voice_s, volume=-11)
    glock = s.ch('Glockenspiel', 'bell.glockenspiel', bell_s, volume=-7)
    brass = s.ch('Brass (the missing line)', 'brass.seccion', hole_s, volume=0, hole=True)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-15, decay=0.85)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-8)

    # the snare drum: accents on the beats, soft strokes between, a roll at the end of every fourth bar
    roll = hits('X.gxX.gxX.gx', vel=0.9) + hits('xxxxxxXX', at=12 * 240, step=120, vel=0.7)
    sn_a = s.pat('Snare drum', 2, {snare: alive(hits('X.gxX.gxX.gxX.xx|X.gxX.gxX.xxXgxx', vel=0.9), 3), kick: hits('x.......x.......|x.......x.......')})
    sn_b = s.pat('Snare drum, roll', 2, {snare: alive(hits('X.gxX.gxX.gxX.xx', vel=0.9) + moved(roll, 3840), 4), kick: hits('x.......x.......|x.......x.......')})
    sn_solo = s.pat('Snare drum alone', 2, {snare: alive(hits('X.gxX.gxX.gxX.xx|X.gxX.gxX.xxXgxx', vel=0.8), 5)})
    sn_soft = s.pat('Snare drum, far away', 2, {snare: alive(hits('x...g.g.x...g.gg|x...g.g.x.g.g.g.', vel=0.5), 6)})
    cym = s.pat('Cymbals', 1, {crash: hits('x')})
    C, G = 63, 58     # the kettledrums' c and g, counted from the drum's own pitch
    tp_a = s.pat('Kettledrums', 2, {timp: [pj.note(0, 400, C, 0.9), pj.note(1920, 200, G, 0.7), pj.note(2400, 200, G, 0.7), pj.note(2880, 400, C, 0.85),
                                           pj.note(3840, 400, C, 0.9), pj.note(5760, 200, G, 0.8), pj.note(6240, 200, G, 0.6), pj.note(6720, 200, G, 0.7), pj.note(7200, 200, G, 0.8)]})
    tp_trio = s.pat('Kettledrums, slow', 2, {timp: [pj.note(0, 600, C, 0.7), pj.note(5760, 300, G, 0.5), pj.note(6720, 300, G, 0.6)]})
    tp_roll = s.pat('Kettledrums, roll', 2, {timp: [pj.note(i * 120, 110, C, 0.35 + 0.6 * i / 63) for i in range(64)]})

    def low_line(names):
        text = ' | '.join(BASS[n] for n in names)
        return bars_of(text, len(names), vel=0.85, gate=0.9)

    names = [m[0] for m in MARCH]
    l_march = s.pat('Low brass, march', 8, {low: low_line(names), sub: moved(low_line(names), 0, 0, 0.9)})
    l_trio = s.pat('Low brass, trio', 8, {low: bars_of(' | '.join(BASS[n].split()[0].replace(':4', ':16') for _, n in TRIO), 8, vel=0.6, gate=1)})
    eighths = []
    for i, (name, dyad) in enumerate(MARCH):
        text = ' '.join(['f4+ab4:2'] * 4 + ['d4+g4:2'] * 4) if name == 'fg' else ' '.join([dyad + ':2'] * 8)
        eighths += moved(tune(text, vel=0.7, gate=0.55), i * s.bar)
    st_march = s.pat('Strings, eighths', 8, {strings: alive([dict(n, v=round(n['v'] * (1.15 if n['t'] % 1920 == 0 else 0.85), 3)) for n in eighths], 9)})
    v_trio = s.pat('Voices, trio', 8, {voices: held([c for c, _ in TRIO], vel=0.7, up=12)})
    v_march = s.pat('Voices, march', 8, {voices: held(MINOR, vel=0.75, up=12)})
    m_1, m_2 = s.pat('Brass, march', 8, {brass: bars_of(T1, 8, vel=0.88, gate=0.85)}), s.pat('Brass, march goes up', 8, {brass: bars_of(T2, 8, vel=0.92, gate=0.85)})
    m_t1, m_t2 = s.pat('Brass, calls in the trio', 8, {brass: bars_of(TRIO1, 8, vel=0.7, gate=0.85)}), s.pat('Brass, sings in the trio', 8, {brass: bars_of(TRIO2, 8, vel=0.8, gate=0.95)})
    m_coda = s.pat('Brass, coda', 8, {brass: bars_of(CODA, 8, vel=0.95, gate=0.9)})
    g_1, g_2 = s.pat('Glockenspiel, march', 8, {glock: bars_of(T1, 8, vel=0.7, up=24)}), s.pat('Glockenspiel, march goes up', 8, {glock: bars_of(T2, 8, vel=0.72, up=24)})
    coda = s.pat('Coda', 8, {low: bars_of('c2:16 | c2:16 | c2:16 | g1:16 | c2:16~ | c2:8 r:8 | c2:4 r:12 | r:16', 8, vel=0.9, gate=0.95),
                             sub: bars_of('c2:16 | c2:16 | c2:16 | g1:16 | c2:16~ | c2:8 r:8 | c2:4 r:12 | r:16', 8, vel=0.8, gate=0.95, up=-12),
                             voices: bars_of('g4+c5+e5:16 | g4+c5+e5:16 | g4+c5+e5:16 | g4+b4+d5:16 | g4+c5+e5+g5:16~ | g4+c5+e5+g5:8 r:8 | g4+c5+e5:4 r:12 | r:16', 8, vel=0.8, gate=1),
                             strings: bars_of('e4+g4:16~ | e4+g4:16~ | e4+g4:16 | d4+g4:16 | e4+g4+c5:16~ | e4+g4+c5:8 r:8 | e4+g4+c5:4 r:12 | r:16', 8, vel=0.85, gate=1),
                             glock: bars_of('r:16 | r:16 | c6:4 e6:4 g6:8 | r:16 | c7:16 | r:16 | c6:4 r:12 | r:16', 8, vel=0.75)})
    f_rise, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 1.5 * s.bar, 60, 0.8)]}), s.pat('Impact', 2, {boom: hits('X')})
    pedal = s.pat('Low brass, one long note', 4, {low: tune('c2:64', vel=0.55, gate=1)})

    def drums(start, bars):
        for i in range(0, bars, 2):
            s.put('Snare drum', sn_b if i % 4 == 2 else sn_a, start + i)

    s.mark(0, 'Drums'); s.put('Snare drum', sn_solo, 0, 4); drums(4, 4); s.put('Low brass', pedal, 4); s.put('Kettledrums', tp_roll, 6)
    s.mark(8, 'March'); s.put('Cymbals', cym, 8); drums(8, 16); s.put('Low brass', l_march, 8, 16); s.put('Strings', st_march, 16, 8); s.put('Brass', m_1, 8); s.put('Brass', m_2, 16)
    s.put('Kettledrums', tp_a, 22)
    s.mark(24, 'March with bells'); s.put('Cymbals', cym, 24); drums(24, 16); s.put('Low brass', l_march, 24, 16); s.put('Strings', st_march, 24, 16); s.put('Brass', m_1, 24); s.put('Brass', m_2, 32)
    s.put('Bells', g_1, 24); s.put('Bells', g_2, 32); s.put('Kettledrums', tp_a, 30); s.put('Kettledrums', tp_a, 38); s.put('Cymbals', cym, 32)
    s.mark(40, 'Trio'); s.put('Voices', v_trio, 40, 15.5); s.put('Kettledrums', tp_trio, 40, 14); s.put('Low brass', l_trio, 48, 7.5); s.put('Snare drum', sn_soft, 48, 6)
    s.put('Brass', m_t1, 40); s.put('Brass', m_t2, 48, 7.5); s.put('Effects', f_rise, 54); s.put('Kettledrums', tp_roll, 54, 1.5); s.hush(band, 55.5)
    s.mark(56, 'Full march'); s.put('Cymbals', cym, 56); s.put('Effects', f_boom, 56); drums(56, 16); s.put('Low brass', l_march, 56, 16); s.put('Strings', st_march, 56, 16)
    s.put('Voices', v_march, 56, 16); s.put('Brass', m_1, 56); s.put('Brass', m_2, 64); s.put('Bells', g_1, 56); s.put('Bells', g_2, 64); s.put('Kettledrums', tp_a, 56, 16); s.put('Cymbals', cym, 64)
    s.mark(72, 'Coda'); s.put('Cymbals', cym, 72); s.put('Effects', f_boom, 72); drums(72, 4); s.put('Coda', coda, 72); s.put('Brass', m_coda, 72); s.put('Kettledrums', tp_a, 72, 2)
    s.put('Kettledrums', tp_roll, 74); s.put('Kettledrums', tp_roll, 76, 1.5); s.put('Cymbals', cym, 76); s.put('Cymbals', cym, 78); s.put('Effects', f_boom, 78)
    s.put('Snare drum', sn_b, 76, 2)

    s.auto('Drums come nearer', ('strip', drum_s, 'volumeDb'), 0, [(0, -12, 0), (8, 0, 0)])
    s.auto('Voices swell in the trio, and stand full in the march', ('strip', voice_s, 'volumeDb'), 40, [(0, -4, 0), (8, 0, 0), (15.5, 3, 0), (16, 3, 0)])
    s.auto('Strings lean in', ('strip', str_s, 'volumeDb'), 16, [(0, -6, 0), (8, 0, 0)])
    s.auto('Hall grows for the coda', ('strip', hall, 'volumeDb'), 72, [(0, 0, 0), (4, 3, 0)])
    finish(s, gain, glue=False)
    return s
