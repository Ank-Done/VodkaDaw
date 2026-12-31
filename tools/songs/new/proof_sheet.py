"""Proof Sheet / Pliego de prueba. Lo-fi, 82 bpm, E-flat major, swung sixteenths, 48 bars (2:20).

The first sheet off the press, read slowly with a coffee. It begins with worn keys alone. Phrases are six bars
long (five bars and a one-bar tag), which keeps it from sounding square. The line a player gets is the vibraphone.
Form: keys alone 6, tune 12, other side 6, tune 6, bass alone 6 (after half a bar of nothing), everything 6, end 6.

The tune in one line: (rest on 1) g b-flat c d b-flat, three eighths up, a push and a long note, the same rhythm one
step lower in each bar. The leap one waits for is the g5 on the fourth bar. It stays between g4 and g5."""
from music import Song, bars_of, hits, held, alive, tune, moved, finish
import project as pj

A = [['g3', 'bb3', 'd4', 'f4'], ['g3', 'bb3', 'd4', 'eb4'], ['ab3', 'c4', 'eb4', 'g4'], ['ab3', 'c4', 'd4', 'g4'], ['f3', 'bb3', 'd4', 'g4']]   # Ebmaj9 Cm9 Fm9 Bb13 Gm7
TAG = 'g3+c4+eb4:8 ab3+c4+eb4+f4:8'                                                                                                              # Abmaj7 Bb7sus
B = [['g3', 'c4', 'eb4', 'g4'], ['f3', 'bb3', 'd4', 'g4'], ['ab3', 'c4', 'eb4', 'g4'], ['ab3', 'c4', 'd4', 'f4'], ['g3', 'bb3', 'd4', 'f4']]     # Abmaj7 Gm7 Fm9 Bb9 Ebmaj9
TUNE = ('r:2 g4:2 bb4:2 c5:2 d5:3 bb4:5 | r:2 g4:2 g4:2 bb4:2 d5:3 c5:5 | r:2 g4:2 ab4:2 c5:2 eb5:3 c5:5 | r:4 g5:4 f5:2 d5:2 c5:4 | bb4:6 r:2 d5:2 c5:2 bb4:4 | c5:3 eb5:3 f5:2 r:8')
TUNE2 = ('r:2 g4:2 bb4:2 c5:2 d5:3 bb4:5 | r:2 g4:2 g4:2 bb4:2 d5:3 c5:5 | r:2 g4:2 ab4:2 c5:2 eb5:3 c5:5 | r:4 g5:4 f5:2 d5:2 eb5:4 | d5:6 r:2 bb4:2 c5:2 d5:4 | eb5:3 d5:3 bb4:2 r:8')
OTHER = ('eb5:2 d5:2 c5:2 g4:2 c5:3 eb5:5 | d5:2 c5:2 bb4:2 g4:2 bb4:3 d5:5 | c5:2 bb4:2 ab4:2 g4:2 ab4:3 c5:5 | r:4 f5:4 eb5:2 d5:2 c5:4 | bb4:6 r:2 g4:2 bb4:2 d5:4 | f5:8 r:8')
WALK = ('eb2:6 r:2 eb2:2 g2:2 bb2:4 | c2:6 r:2 c2:2 eb2:2 g2:4 | f2:6 r:2 f2:2 ab2:2 c3:4 | bb1:6 r:2 bb1:2 d2:2 f2:4 | g1:6 r:2 g1:2 bb1:2 d2:4 | ab1:8 bb1:6 d2:2')
WALK_B = ('ab1:6 r:2 ab1:2 c2:2 eb2:4 | g1:6 r:2 g1:2 bb1:2 d2:4 | f1:6 r:2 f1:2 ab1:2 c2:4 | bb1:6 r:2 bb1:2 d2:2 f2:4 | eb2:6 r:2 eb2:2 d2:2 bb1:4 | ab1:8 bb1:6 d2:2')
SOLO = ('eb2:3 g2:3 bb2:2 c3:4 bb2:2 g2:2 | c2:3 eb2:3 g2:2 bb2:6 r:2 | f2:3 ab2:3 c3:2 eb3:4 c3:2 ab2:2 | bb1:3 d2:3 f2:2 ab2:4 g2:2 f2:2 | g2:6 f2:2 d2:4 bb1:4 | ab1:8 bb1:4 r:4')


def comp(chords, tag=TAG, vel=0.6):
    """The keys: the chord on 1, again softly on the and of 2, and the tag in the sixth bar."""
    out = []
    for b, c in enumerate(chords):
        out += moved(tune('+'.join(c) + ':6 ' + '+'.join(c) + ':6@' + str(vel * 0.8) + ' r:4', vel=vel, gate=0.95), b * 3840)
    return alive(out + moved(tune(tag, vel=vel, gate=0.95), 5 * 3840), 21, 0.12)


def song(gain=0.0):
    s = Song('proof-sheet', 'Proof Sheet', 82, key={'root': 3, 'scale': 'major'}, swing=0.55, preview=36)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.45, decay=1.4, damp=0.7, predelay=0.01, lowCut=300)], out=band)
    kick_s = s.strip('Kick', out=band)
    drum_s = s.strip('Drums', [pj.slot('drive', mix=0.5, type=0, amount=0.3, tone=0.4), pj.slot('eq', highCut=9000)], sends=[(room, -14)], out=band)
    bass_s = s.strip('Bass', [pj.slot('duck', listens=kick_s, depth=0.3, release=0.15)], out=band)
    keys_s = s.strip('Keys', [pj.slot('eq', highCut=5500, lowCut=140), pj.slot('chorus', mix=0.45, rate=0.6, depth=0.6), pj.slot('duck', listens=kick_s, depth=0.3, release=0.25)],
                     sends=[(room, -10)], out=band)
    pad_s = s.strip('Strings', [pj.slot('eq', highCut=4000)], sends=[(room, -6)], out=band)
    hole_s = s.strip('Vibraphone', [pj.slot('delay', mix=0.14, time=8, feedback=0.25, tone=0.35)], sends=[(room, -8)], out=band)
    air_s = s.strip('Room noise', [pj.slot('eq', highCut=6000, lowCut=400)], out=band)

    kick = s.ch('Kick', 'kit.lofi.kick', kick_s, volume=-5)
    snare = s.ch('Snare', 'kit.lofi.snare', drum_s, volume=-2)
    hat = s.ch('Hat', 'kit.lofi.hat', drum_s, volume=4, pan=0.2)
    rim = s.ch('Rim', 'kit.lofi.rim', drum_s, volume=-5, pan=-0.25)
    shaker = s.ch('Shaker', 'kit.lofi.shaker', drum_s, volume=2, pan=-0.3)
    bass = s.ch('Bass', 'bass.goma', bass_s, volume=-2)
    keys = s.ch('Worn keys', 'keys.gastadas', keys_s, volume=3, cutoff=2600)
    pad = s.ch('Strings', 'strings.lentas', pad_s, volume=-9)
    vib = s.ch('Vibraphone (the missing line)', 'bell.vibrafono', hole_s, volume=-2, hole=True)
    air = s.ch('Room noise', 'fx.viento', air_s, volume=-17, lfo2Rate=0.4)

    # boom-bap, never the same two bars: ghost snares and a late kick move around
    d1 = {kick: hits('x.....x...x.....|x......x..x.....'), snare: hits('....x..g....x...|....x.....g.x..g'), hat: alive(hits('x.x.x.xgx.x.x.x.|x.x.x.x.x.xgx.x.', vel=0.85), 31, 0.2)}
    d2 = {kick: hits('x.....x...x.....|x.....x..xx.....'), snare: hits('....x.......x..g|....x..g....x...'), hat: alive(hits('x.x.x.xgx.x.x.x.|x.x.xgx.x.x.x.xx', vel=0.85), 32, 0.2)}
    d3 = {kick: hits('x.....x...x.....|x...............'), snare: hits('....x..g....x...|....x...g.x.x.xx', vel=0.9), hat: alive(hits('x.x.x.xgx.x.x.x.|x.x.x.x.........', vel=0.85), 33, 0.2)}
    p1, p2, p3 = s.pat('Beat', 2, d1), s.pat('Beat, other bars', 2, d2), s.pat('Beat, tag', 2, d3)
    p_rim = s.pat('Rim alone', 2, {rim: hits('....x.......x...|....x.....x.x...'), shaker: alive(hits('x.g.x.g.x.g.x.g.|x.g.x.g.x.g.x.g.', vel=0.8), 9)})
    p_shake = s.pat('Shaker', 2, {shaker: alive(hits('x.g.x.g.x.g.x.g.|x.g.x.g.x.g.x.gg', vel=0.8), 10)})
    k_a, k_b = s.pat('Keys', 6, {keys: comp(A)}), s.pat('Keys, other side', 6, {keys: comp(B, 'g3+c4+eb4:8 ab3+d4+f4:8')})
    b_a, b_b = s.pat('Bass', 6, {bass: alive(bars_of(WALK, 6, vel=0.8, gate=0.9), 5)}), s.pat('Bass, other side', 6, {bass: alive(bars_of(WALK_B, 6, vel=0.8, gate=0.9), 6)})
    b_solo = s.pat('Bass alone', 6, {bass: alive(bars_of(SOLO, 6, vel=0.88, gate=0.92), 7)})
    st = s.pat('Strings', 6, {pad: held([['bb4', 'd5'], ['bb4', 'd5'], ['c5', 'eb5'], ['c5', 'd5'], ['bb4', 'd5'], ['c5', 'eb5']], vel=0.55)})
    m_a, m_a2, m_b = s.pat('Vibraphone, tune', 6, {vib: bars_of(TUNE, 6, vel=0.8, gate=1)}), s.pat('Vibraphone, tune closes', 6, {vib: bars_of(TUNE2, 6, vel=0.8, gate=1)}), \
        s.pat('Vibraphone, other side', 6, {vib: bars_of(OTHER, 6, vel=0.85, gate=1)})
    m_solo = s.pat('Vibraphone answers the bass', 6, {vib: bars_of('r:16 | r:10 g5:6 | r:16 | r:10 f5:2 d5:4 | r:16 | r:8 bb4:2 c5:2 d5:4', 6, vel=0.7, gate=1)})
    m_end = s.pat('Vibraphone, last word', 6, {vib: bars_of('r:2 g4:2 bb4:2 c5:2 d5:3 bb4:5 | r:2 g4:2 g4:2 bb4:2 d5:3 c5:5 | r:4 g5:4 f5:2 d5:2 eb5:4~ | eb5:16 | r:16 | r:16', 6, vel=0.75, gate=1)})
    end = s.pat('Last chords', 6, {keys: alive(tune('g3+bb3+d4+f4:16 | g3+bb3+d4+eb4:16 | ab3+c4+eb4+f4:16 | g3+bb3+d4+f4+bb4:32', vel=0.55, gate=1), 3),
                                   bass: bars_of('eb2:16 | c2:16 | bb1:16 | eb2:16~ | eb2:16 | r:16', 6, vel=0.75, gate=1)})
    hiss = s.pat('Room noise', 6, {air: [pj.note(0, 6 * s.bar - 200, 60, 0.6)]})

    def drums(start, shake=True):
        s.put('Drums', p1, start); s.put('Drums', p2, start + 2); s.put('Drums', p3, start + 4)
        if shake:
            s.put('Shaker', p_shake, start, 6)

    s.put('Room noise', hiss, 0, 48)
    s.mark(0, 'Keys alone'); s.put('Keys', k_a, 0); s.put('Drums', p_rim, 4)
    s.mark(6, 'Tune'); drums(6, False); drums(12); s.put('Keys', k_a, 6, 12); s.put('Bass', b_a, 6, 12); s.put('Vibraphone', m_a, 6); s.put('Vibraphone', m_a2, 12)
    s.mark(18, 'Other side'); drums(18); s.put('Keys', k_b, 18); s.put('Bass', b_b, 18); s.put('Vibraphone', m_b, 18); s.put('Strings', st, 18)
    s.mark(24, 'Tune again'); drums(24); s.put('Keys', k_a, 24, 5.5); s.put('Bass', b_a, 24, 5.5); s.put('Vibraphone', m_a2, 24, 5.5); s.hush(band, 29.5)
    s.mark(30, 'Bass alone'); s.put('Bass', b_solo, 30); s.put('Drums', p_rim, 30, 6); s.put('Vibraphone', m_solo, 30)
    s.mark(36, 'Everything'); drums(36); s.put('Keys', k_b, 36); s.put('Bass', b_b, 36); s.put('Vibraphone', m_b, 36); s.put('Strings', st, 36)
    s.mark(42, 'End'); s.put('Keys', end, 42); s.put('Vibraphone', m_end, 42); s.put('Drums', p_rim, 42, 2)

    s.auto('Keys come out of the tape', ('slot', keys_s, 0, 'highCut'), 0, [(0, 1400, 0.3), (6, 5500, 0)])
    s.auto('Keys far away at first', ('strip', keys_s, 'volumeDb'), 0, [(0, -7, 0), (5, -4, 0), (6, 0, 0)])
    s.auto('The band steps back for the bass', ('strip', band, 'volumeDb'), 30, [(0, 0, 0), (0.05, -4.5, 0), (5.5, -4.5, 0), (6, 0, 0)])
    s.auto('Strings swell', ('strip', pad_s, 'volumeDb'), 36, [(0, -4, 0), (5, 3, 0), (6, 0, 0)])
    s.auto('Keys wobble more at the end', ('slot', keys_s, 1, 'depth'), 42, [(0, 0.6, 0), (6, 1.0, 0)])
    s.auto('Noise stays to the last', ('strip', air_s, 'volumeDb'), 42, [(0, 0, 0), (4, 4, 0), (5.5, -40, 0)])
    finish(s, gain, glue=False)
    return s
