"""Clay Cumbia / Cumbia de barro. Cumbia, 102 bpm, G major, 56 bars (2:12).

A dance in the potters' yard: hands still grey from the wheel, somebody brought an accordion. It begins with the
güiro alone. The line a player gets is the accordion. Phrases are eight bars, a call of four and an answer of four.
Form: intro 4, first theme 16, second theme 8 (in E minor), first theme 8, only the rhythm 8 (ends in half a bar
of nothing), last chorus 8 (a flute sings under it, one quick run), end 4.

The tune in one line: b a g d | e g b: long-short and two steps down the chord, then up again in quarters; the
same rhythm one step higher in the third bar. The leap one waits for is up to c6 there. It stays between c5 and d6.
No two notes are closer than an eighth, except the run in the last chorus."""
from music import Song, bars_of, hits, alive, tune, moved, finish
import project as pj

CH = {'G': 'b3+d4+g4', 'Em': 'b3+e4+g4', 'C': 'c4+e4+g4', 'D7': 'c4+d4+f#4', 'B7': 'a3+b3+d#4', 'Am': 'a3+c4+e4'}
LOW = {'G': ('g1', 'd2'), 'Em': ('e2', 'b1'), 'C': ('c2', 'g1'), 'D7': ('d2', 'a1'), 'B7': ('b1', 'f#2'), 'Am': ('a1', 'e2')}
FIRST = ['G', 'Em', 'C', 'D7', 'G', 'Em', 'C D7', 'G']
SECOND = ['Em', 'Em', 'B7', 'B7', 'Am', 'D7', 'G', 'D7']
A1 = ('b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:4 r:4 | c6:6@.95 b5:2 a5:4 e5:4 | f#5:4 a5:4 d5:4 r:4 | '
      'b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:2 a5:2 g5:2 e5:2 | c5:4@.92 e5:4 f#5:4 a5:4 | g5:8@.95 r:8')
A2 = ('b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:4 r:4 | c6:6@.95 b5:2 a5:4 e5:4 | f#5:4 a5:4 d5:4 r:4 | '
      'b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:4 d6:4@.95 | c6:4 a5:4 f#5:4 a5:4 | g5:8@.95 r:8')
A3 = ('b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:4 r:4 | c6:6@.95 b5:2 a5:4 e5:4 | f#5:4 a5:4 d5:4 r:4 | '
      'b5:6@.95 a5:2 g5:4 d5:4 | e5:4 g5:4 b5:1 c6:1 b5:1 a5:1 g5:2 e5:2 | c6:4@.95 a5:4 f#5:4 d6:4@.95 | g5:8@.95 r:8')
B = ('e5:2@.92 e5:2 g5:4 b5:4 r:4 | r:4 b5:4 a5:4 g5:4 | d#5:2@.92 d#5:2 f#5:4 a5:4 r:4 | r:4 a5:4 f#5:4 d#5:4 | '
     'a5:2@.95 a5:2 c6:4 b5:4 a5:4 | f#5:4 a5:4 c6:4 r:4 | b5:6@.95 a5:2 g5:4 d5:4 | f#5:4 a5:4 d5:4 r:4')
LAST = 'b5:6@.95 a5:2 g5:4 d5:4 | d5:4 f#5:4 a5:4 c6:4 | g5:8@1 r:8 | r:16'
UNDER = 'd5:8 b4:8 | b4:8 g4:8 | e5:8 c5:8 | d5:8 a4:8 | d5:8 b4:8 | b4:8 e5:8 | e5:8 d5:8 | b4:12 r:4'
ECHO = 'r:16 | r:4 g5:4 f#5:4 e5:4 | r:16 | r:4 f#5:4 d#5:4 b4:4 | r:16 | r:16 | r:16 | r:8 a5:4 c6:4'


def offbeats(names, vel=0.62):
    """The organ on every 'and', as the left hand of a cumbia does: short, the same chord four times a bar."""
    out = []
    for b, name in enumerate(names):
        two = name.split()
        text = ' '.join(f'r:2 {CH[two[min(i // 2, len(two) - 1)]]}:2' for i in range(4))
        out += moved(tune(text, vel=vel, gate=0.6), b * 3840)
    return alive(out, 11)


def tumbao(names, vel=0.86):
    """The bass on 1, 3 and 4: the root, its fifth, the root again."""
    bars = []
    for name in names:
        two = name.split()
        (r, f), (r2, _) = LOW[two[0]], LOW[two[-1]]
        bars.append(f'{r}:6 r:2 {f if len(two) == 1 else r2}:4 {r2}:4')
    return alive(bars_of(' | '.join(bars), len(names), vel=vel, gate=0.85), 12, 0.05)


def song(gain=0.0):
    s = Song('clay-cumbia', 'Clay Cumbia', 102, key={'root': 7, 'scale': 'major'}, preview=44)
    band = s.strip('Band')
    yard = s.strip('Yard', [pj.slot('reverb', size=0.35, decay=0.9, damp=0.55, predelay=0.008, lowCut=250)], out=band)
    kick_s = s.strip('Kick', out=band)
    perc_s = s.strip('Hands', sends=[(yard, -11)], out=band)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.2, release=0.1)], out=band)
    organ_s = s.strip('Organ', [pj.slot('eq', lowCut=200, highCut=6000)], sends=[(yard, -9)], pan=-0.3, out=band)
    flute_s = s.strip('Flute', sends=[(yard, -6)], pan=0.3, out=band)
    hole_s = s.strip('Accordion', [pj.slot('chorus', mix=0.35, rate=0.8, depth=0.4)], sends=[(yard, -9)], out=band)

    guiro = s.ch('Güiro', 'kit.latin.maraca', perc_s, volume=4, pan=0.3, decay=0.55)
    bell = s.ch('Bell', 'kit.latin.cencerro', perc_s, volume=-3, pan=-0.2)
    conga_hi = s.ch('Conga, high', 'kit.latin.conga-alta', perc_s, volume=-5, pan=-0.35)
    conga_lo = s.ch('Conga, low', 'kit.latin.conga-baja', perc_s, volume=-9, pan=-0.25)
    timbal = s.ch('Timbales', 'kit.latin.timbal', perc_s, volume=-8, pan=0.25)
    clave = s.ch('Clave', 'kit.latin.clave', perc_s, volume=-2, pan=0.4)
    kick = s.ch('Kick', 'kit.latin.kick', kick_s, volume=-6)
    bass = s.ch('Bass', 'bass.dedos', bass_s, volume=1)
    organ = s.ch('Organ', 'organ.percusivo', organ_s, volume=-2)
    flute = s.ch('Flute', 'lead.flauta', flute_s, volume=-7)
    acc = s.ch('Accordion (the missing line)', 'keys.lenguetas', hole_s, volume=3, hole=True)

    # cha, ca-cha: a long scrape on the beat, two short ones after it. The hands change a little every two bars.
    scrape = 'X.oxX.oxX.oxX.ox|X.oxX.oxX.oxX.ox'
    h_a = {guiro: alive(hits(scrape, vel=0.9), 1), bell: hits('x...o...x...o...|x...o...x...o.o.'), conga_hi: hits('....x.....g.....|....x..g..g.....'),
           conga_lo: hits('............x.x.|............x.x.'), kick: hits('x.......x.......|x.......x.......', vel=0.8)}
    h_b = {guiro: alive(hits(scrape, vel=0.9), 2), bell: hits('x...o...x...o...|x...o...x.o.x...'), conga_hi: hits('....x.....g.....|....x.....g..g..'),
           conga_lo: hits('............x.x.|..........x.x.x.'), kick: hits('x.......x.......|x.......x.......', vel=0.8)}
    h_fill = {guiro: alive(hits('X.oxX.oxX.oxX.ox|X.oxX.ox........', vel=0.9), 3), bell: hits('x...o...x...o...|x...o...........'), conga_hi: hits('....x.....g.....|....x...........'),
              conga_lo: hits('............x.x.|................'), kick: hits('x.......x.......|x...............', vel=0.8),
              timbal: tune('r:16 | r:8 e4:2 e4:2@.95 c4:2 a3:2@1', vel=0.8)}
    p_a, p_b, p_fill = s.pat('Hands', 2, h_a), s.pat('Hands, other bars', 2, h_b), s.pat('Hands, timbal fill', 2, h_fill)
    p_guiro = s.pat('Güiro alone', 2, {guiro: alive(hits(scrape, vel=0.85), 4)})
    p_join = s.pat('Bell and congas join', 2, {bell: hits('x...o...x...o...|x...o...x...o.o.'), conga_hi: hits('....x.....g.....|....x..g..g.....'), conga_lo: hits('............x.x.|............x.x.'),
                                               bass: tune('r:16 | r:8 d2:4 f#2:4', vel=0.8)})
    p_talk = s.pat('Timbales talk', 2, {timbal: tune('e4:2@.95 r:4 e4:2 c4:2 r:6 | r:4 c4:2 c4:2 a3:2@.95 r:2 e4:2 c4:2', vel=0.8), kick: hits('x.......x.......|x.......x.......', vel=0.85)})
    p_clave = s.pat('Clave', 2, {clave: hits('x..x..x...x.x...|x..x..x...x.x...')})

    o_first, o_second = s.pat('Organ, first theme', 8, {organ: offbeats(FIRST)}), s.pat('Organ, second theme', 8, {organ: offbeats(SECOND)})
    b_first, b_second = s.pat('Bass, first theme', 8, {bass: tumbao(FIRST)}), s.pat('Bass, second theme', 8, {bass: tumbao(SECOND)})
    m_1, m_2, m_3 = (s.pat(name, 8, {acc: bars_of(text, 8, vel=0.82, gate=0.92)}) for name, text in
                     (('Accordion, the tune asks', A1), ('Accordion, the tune answers', A2), ('Accordion, last chorus', A3)))
    m_b = s.pat('Accordion, second theme', 8, {acc: bars_of(B, 8, vel=0.82, gate=0.92)})
    f_echo = s.pat('Flute, echoes', 8, {flute: bars_of(ECHO, 8, vel=0.7, gate=0.95)})
    f_under = s.pat('Flute, sings under the tune', 8, {flute: bars_of(UNDER, 8, vel=0.72, gate=1)})
    end = s.pat('End', 4, {acc: bars_of(LAST, 4, vel=0.88, gate=0.92), organ: offbeats(['G', 'D7'], 0.66) + moved(tune('b3+d4+g4:4', vel=0.8, gate=0.9), 2 * 3840),
                           bass: bars_of('g1:6 r:2 d2:4 g1:4 | d2:6 r:2 a1:4 d2:4 | g1:6@1 r:10 | r:16', 4, vel=0.86, gate=0.85),
                           flute: bars_of('d5:8 b4:8 | a4:8 c5:8 | b4:6 r:10 | r:16', 4, vel=0.72, gate=1),
                           guiro: alive(hits(scrape, vel=0.9), 5), bell: hits('x...o...x...o...|x...o...x...x...|X'), kick: hits('x.......x.......|x.......x.......|X', vel=0.85),
                           conga_hi: hits('....x.....g.....|....x.....g.gx..'), conga_lo: hits('............x.x.|..........x.x.x.|x'),
                           timbal: tune('r:16 | r:8 e4:2 e4:2 c4:2 a3:2 | e4:4@1 r:12 | r:16', vel=0.85)})

    def hands(start, bars):
        for b in range(0, bars, 2):
            s.put('Hands', p_fill if b % 8 == 6 else p_b if b % 4 == 2 else p_a, start + b)

    s.mark(0, 'Intro'); s.put('Hands', p_guiro, 0, 4); s.put('Bell', p_join, 2)
    s.mark(4, 'First theme'); hands(4, 16); s.put('Organ', o_first, 4, 16); s.put('Bass', b_first, 4, 16); s.put('Accordion', m_1, 4); s.put('Accordion', m_2, 12)
    s.mark(20, 'Second theme'); hands(20, 8); s.put('Organ', o_second, 20); s.put('Bass', b_second, 20); s.put('Accordion', m_b, 20); s.put('Flute', f_echo, 20)
    s.mark(28, 'First theme again'); hands(28, 8); s.put('Organ', o_first, 28); s.put('Bass', b_first, 28); s.put('Accordion', m_2, 28); s.put('Clave', p_clave, 28, 8)
    s.mark(36, 'Only the rhythm'); s.put('Hands', p_guiro, 36, 7.5); s.put('Bell', p_join, 36, 1); s.put('Bell', p_join, 38, 1); s.put('Clave', p_clave, 38, 5.5)
    s.put('Timbales', p_talk, 40, 3.5); s.put('Congas', s.pat('Congas alone', 2, {conga_hi: hits('....x.....g.....|....x..g..g.gx..'), conga_lo: hits('............x.x.|..........x.x.x.')}), 36, 7.5)
    s.hush(band, 43.5)
    s.mark(44, 'Last chorus'); hands(44, 8); s.put('Organ', o_first, 44); s.put('Bass', b_first, 44); s.put('Accordion', m_3, 44); s.put('Flute', f_under, 44); s.put('Clave', p_clave, 44, 8)
    s.mark(52, 'End'); s.put('End', end, 52)

    s.auto('The güiro comes nearer', ('strip', perc_s, 'volumeDb'), 0, [(0, -9, 0), (3, -4, 0), (4, 0, 0)])
    s.auto('Organ leans in for the answer', ('strip', organ_s, 'volumeDb'), 12, [(0, 0, 0), (6, 1.5, 0), (8, 0, 0)])
    s.auto('The hands play softer, then harder', ('strip', perc_s, 'volumeDb'), 36, [(0, -8, 0), (4, -6, 0), (7.5, -1, 0), (8, 0, 0)])
    s.auto('The yard rings more in the last chorus', ('strip', yard, 'volumeDb'), 44, [(0, 0, 0), (8, 2.5, 0), (10, 0, 0)])
    finish(s, gain, glue=False)
    return s
