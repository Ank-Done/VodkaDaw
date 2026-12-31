"""Night Press / Prensa de noche. Techno, 132 bpm, D phrygian, 72 bars (2:11).

The big press at three in the morning. It begins with the kick alone. The line a player gets is the stab: two
off-beat hits and a push, a a . b-flat a, with a leap up to d5 that comes every fourth bar. Phrases are four bars
long, built from a two-bar bass riff. Form: intro 8, riff 16, dark chords 16, break 8 (ends in half a bar of
nothing), drop 16, strip-down 8.

The tune in one line: (rest) a (rest) a (rest) b-flat a, on the off-beats 1-and, 2-and, then just before 4;
fourth bar: the same start, then d5 c5 a. It stays between d4 and d5."""
from music import Song, bars_of, hits, held, alive, tune, finish
import project as pj

RIFF = 'd2:1 r:1 d2:1 d3:1 r:1 d2:1 eb2:1 r:1 d2:1 r:1 d3:1 d2:1 r:1 f2:1 eb2:1 r:1 | d2:1 r:1 d2:1 d3:1 r:1 d2:1 eb2:1 r:1 d2:1 r:1 d3:1 d2:1 r:1 c2:1 d2:1 c3:1'
CELL = '{r}2:1 r:1 {r}2:1 {r}3:1 r:1 {r}2:1 {n}2:1 r:1 {r}2:1 r:1 {r}3:1 {r}2:1 r:1 {m}2:1 {n}2:1 r:1'
# The riff under the chords: the same shape on each chord's root, with that chord's own neighbours.
RIFF_UP = ' | '.join(CELL.format(r=r, n=n, m=m) for r, n, m in [('d', 'eb', 'f'), ('d', 'eb', 'f'), ('eb', 'f', 'g'), ('eb', 'f', 'g'), ('g', 'a', 'bb'), ('g', 'a', 'bb'), ('eb', 'f', 'g'), ('a', 'bb', 'c#')])
STAB = ('r:2 a4:2 r:2 a4:2 r:1 bb4:3 a4:4 | r:2 a4:2 r:2 a4:2 r:1 c5:3 a4:2 g4:2 | r:2 a4:2 r:2 a4:2 r:1 bb4:3 a4:4 | r:2 a4:2 r:2 a4:2 r:1 d5:3 c5:2 a4:2')
STAB_LOW = ('r:2 d4:2 r:2 d4:2 r:1 eb4:3 d4:4 | r:2 d4:2 r:2 d4:2 r:1 f4:3 d4:2 c4:2 | r:2 d4:2 r:2 d4:2 r:1 eb4:3 d4:4 | r:2 f4:2 r:2 f4:2 r:1 a4:3 g4:2 f4:2')
SONG = ('d5:6 c5:2 bb4:4 a4:4 | g4:6 a4:2 bb4:8 | bb4:6 a4:2 g4:4 f4:4 | eb4:6 f4:2 g4:4 r:4 | '
        'd5:6 c5:2 bb4:4 a4:4 | g4:6 a4:2 bb4:4 d5:4 | c5:6 bb4:2 a4:4 g4:4 | a4:8 r:8')
DARK = [['d3', 'f3', 'a3', 'c4'], ['d3', 'f3', 'a3', 'c4'], ['eb3', 'g3', 'bb3', 'd4'], ['eb3', 'g3', 'bb3', 'd4'],
        ['d3', 'g3', 'bb3', 'd4'], ['d3', 'g3', 'bb3', 'd4'], ['eb3', 'g3', 'bb3', 'd4'], ['e3', 'g3', 'a3', 'c#4']]      # Dm7 Ebmaj7 Gm Ebmaj7 A7


def song(gain=0.0):
    s = Song('night-press', 'Night Press', 132, key={'root': 2, 'scale': 'phrygian'}, preview=48)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.85, decay=3.5, damp=0.6, predelay=0.03, lowCut=300)], out=band)
    kick_s = s.strip('Kick', [pj.slot('drive', mix=0.5, type=0, amount=0.3)], sends=[(room, -24)], out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-18, ratio=3, attack=0.01, release=0.1, makeup=2)], sends=[(room, -18)], out=band)
    bass_s = s.strip('Acid', [pj.slot('duck', listens=kick_s, depth=0.4, release=0.1), pj.slot('drive', mix=0.6, type=0, amount=0.45), pj.slot('delay', mix=0.12, time=4, feedback=0.3)], out=band)
    sub_s = s.strip('Sub', [pj.slot('duck', listens=kick_s, depth=0.7, release=0.12)], out=band)
    pad_s = s.strip('Chords', [pj.slot('duck', listens=kick_s, depth=0.6, release=0.2), pj.slot('phaser', mix=0.4, rate=0.08, depth=0.6)], sends=[(room, -6)], out=band)
    hole_s = s.strip('Stab', [pj.slot('delay', mix=0.25, time=6, feedback=0.45, tone=0.45)], sends=[(room, -9)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -4)], out=band)

    kick = s.ch('Kick', 'kit.techno.kick', kick_s, volume=-10)
    clap = s.ch('Clap', 'kit.techno.clap', drum_s, volume=-3)
    hat = s.ch('Hat', 'kit.techno.hat', drum_s, volume=0, pan=0.15, choke=1)
    ohat = s.ch('Open hat', 'kit.techno.open-hat', drum_s, volume=0, pan=-0.15, choke=1)
    tick = s.ch('Tick', 'kit.techno.tick', drum_s, volume=-3, pan=0.4)
    ride = s.ch('Ride', 'kit.techno.ride', drum_s, volume=-4, pan=-0.3)
    acid = s.ch('Acid bass', 'bass.acido', bass_s, volume=-1)
    sub = s.ch('Sub', 'bass.sub', sub_s, volume=-9)
    pad = s.ch('Dark chords', 'pad.oscuro', pad_s, volume=3)
    stab = s.ch('Stab (the missing line)', 'stab.rave', hole_s, volume=4, hole=True)
    siren = s.ch('Siren', 'lead.chillon', hole_s, volume=-6, pan=-0.2)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-13, decay=0.85)
    boom = s.ch('Impact', 'fx.impacto', fx_s, volume=-7)
    drop = s.ch('Pitch drop', 'fx.caida-de-tono', fx_s, volume=-10)

    four = hits('x...x...x...x...|x...x...x...x...')
    k_plain, k_push = s.pat('Kick', 2, {kick: four}), s.pat('Kick, pushed', 2, {kick: hits('x...x...x...x...|x...x...x..x..x.')})
    hats = {hat: alive(hits('gxogoxoggxogoxog|gxogoxoggxogoxxg', vel=0.9), 5), ohat: hits('..x...x...x...x.|..x...x...x...x.')}
    h_plain = s.pat('Hats', 2, hats)
    h_turn = s.pat('Hats, turn', 2, {hat: alive(hits('gxogoxoggxogoxog|gxogoxoggxo.....', vel=0.9), 6), ohat: hits('..x...x...x...x.|..x...x.........'), clap: hits('................|............x.xx', vel=0.8)})
    c_plain = s.pat('Clap', 2, {clap: hits('....x.......x...|....x.......x..g')})
    t_plain = s.pat('Tick', 2, {tick: alive(hits('..x..x....x..x..|..x..x.x..x...x.'), 9)})
    r_plain = s.pat('Ride', 2, {ride: hits('x.o.x.o.x.o.x.o.|x.o.x.o.x.o.x.oo')})
    b_riff, b_up = s.pat('Acid riff', 2, {acid: alive(bars_of(RIFF, 2, vel=0.85, gate=0.7), 2)}), s.pat('Acid riff, under the chords', 8, {acid: alive(bars_of(RIFF_UP, 8, vel=0.85, gate=0.7), 3)})
    s_plain = s.pat('Sub, off the beat', 1, {sub: bars_of('r:2 d1:2 r:2 d1:2 r:2 d1:2 r:2 d1:2', 1, vel=0.8, gate=0.85, up=12)})
    s_dark = s.pat('Sub under the chords', 8, {sub: bars_of(' | '.join(f'r:2 {n}:2 r:2 {n}:2 r:2 {n}:2 r:2 {n}:2' for n in ['d2', 'd2', 'eb2', 'eb2', 'g1', 'g1', 'eb2', 'a1']), 8, vel=0.8, gate=0.85)})
    p_dark = s.pat('Dark chords', 8, {pad: held(DARK, vel=0.7)})
    m_stab, m_low = s.pat('Stab', 4, {stab: bars_of(STAB, 4, vel=0.88, gate=0.75)}), s.pat('Stab, low', 4, {stab: bars_of(STAB_LOW, 4, vel=0.8, gate=0.75)})
    m_song = s.pat('Stab, long notes', 8, {stab: bars_of(SONG, 8, vel=0.85, gate=0.95)})
    m_end = s.pat('Stab, last word', 4, {stab: bars_of('r:2 a4:2 r:2 a4:2 r:1 bb4:3 a4:4 | r:16 | r:2 a4:2 r:2 a4:2 r:1 d5:3 c5:2 a4:2 | d4:16', 4, vel=0.85, gate=0.8)})
    sir = s.pat('Siren', 8, {siren: bars_of('d5:16~ | d5:16 | eb5:16~ | eb5:16 | d5:16~ | d5:16 | eb5:16~ | e5:16', 8, vel=0.6, gate=1)})
    f_rise = s.pat('Riser', 4, {riser: [pj.note(0, 3.5 * s.bar, 60, 0.85)]})
    f_boom, f_drop = s.pat('Impact', 2, {boom: hits('X')}), s.pat('Pitch drop', 2, {drop: tune('d5:16', vel=0.8)})

    def groove(start, bars, clap_too=True, ticks=True, rides=False):
        for b in range(0, bars, 2):
            last = b % 8 == 6
            s.put('Kick', k_push if last else k_plain, start + b)
            s.put('Hats', h_turn if last else h_plain, start + b)
            if clap_too and not last:
                s.put('Clap', c_plain, start + b)
        if ticks:
            s.put('Tick', t_plain, start, bars)
        if rides:
            s.put('Ride', r_plain, start, bars)

    # intro 0-8: the kick alone, then hats and the sub
    s.mark(0, 'Intro'); s.put('Kick', k_plain, 0, 8); s.put('Hats', h_plain, 4, 2); s.put('Hats', h_turn, 6); s.put('Sub', s_plain, 4, 4); s.put('Effects', f_rise, 4)
    # riff 8-24
    s.mark(8, 'Riff'); s.put('Effects', f_boom, 8); groove(8, 16, clap_too=False); s.put('Clap', c_plain, 16, 6); s.put('Acid', b_riff, 8, 16); s.put('Sub', s_plain, 8, 16)
    s.put('Stab', m_low, 12); s.put('Stab', m_stab, 16, 8)
    # dark chords 24-40: the riff leaves, long notes
    s.mark(24, 'Dark chords'); s.put('Effects', f_drop, 24); groove(24, 16, ticks=False); s.put('Chords', p_dark, 24, 16); s.put('Sub', s_dark, 24, 16); s.put('Stab', m_song, 24)
    s.put('Stab', m_song, 32); s.put('Acid', b_up, 32, 8); s.put('Siren', sir, 32); s.put('Effects', f_rise, 36)
    # break 40-48: no kick, no bass
    s.mark(40, 'Break'); s.put('Effects', f_boom, 40); s.put('Chords', p_dark, 40, 7.5); s.put('Tick', t_plain, 42, 4); s.put('Stab', m_low, 44, 3.5)
    s.put('Effects', f_rise, 44, 3.5); s.hush(band, 47.5)
    # drop 48-64
    s.mark(48, 'Drop'); s.put('Effects', f_boom, 48); groove(48, 16, rides=True); s.put('Acid', b_riff, 48, 8); s.put('Acid', b_up, 56, 8); s.put('Sub', s_plain, 48, 8); s.put('Sub', s_dark, 56)
    s.put('Chords', p_dark, 56); s.put('Stab', m_stab, 48, 8); s.put('Stab', m_song, 56); s.put('Siren', sir, 56); s.put('Effects', f_boom, 56)
    # strip-down 64-72
    s.mark(64, 'Strip-down'); s.put('Effects', f_drop, 64); s.put('Kick', k_plain, 64, 6); s.put('Hats', h_plain, 64, 4); s.put('Acid', b_riff, 64, 6); s.put('Sub', s_plain, 64, 4); s.put('Stab', m_end, 68)
    s.put('Effects', f_boom, 71)

    cut = ('channel', acid, 'cutoff')
    s.auto('Acid opens', cut, 8, [(0, 180, 0.3), (14, 900, 0), (16, 320, 0)])
    s.auto('Acid, second time', cut, 32, [(0, 250, 0.4), (8, 1400, 0)])
    s.auto('Acid, wide open', cut, 48, [(0, 500, 0), (6, 1600, 0), (8, 600, 0.3), (15.5, 3200, 0), (16, 700, -0.5), (22, 160, 0)])
    s.auto('Acid bites', ('channel', acid, 'reso'), 48, [(0, 0.72, 0), (16, 0.85, 0), (22, 0.6, 0)])
    s.auto('Chords rise in the break', ('strip', pad_s, 'volumeDb'), 40, [(0, -16, 0), (4, -12, 0), (7.5, -5, 0), (8, 0, 0)])
    s.auto('Kick comes out of the dark', ('strip', kick_s, 'volumeDb'), 0, [(0, -9, 0), (8, 0, 0)])
    s.auto('Kick fades away', ('strip', kick_s, 'volumeDb'), 68, [(0, 0, 0), (2, -18, 0)])
    finish(s, gain, glue=False)
    return s
