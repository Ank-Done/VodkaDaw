"""Black Plate / Plancha negra. Phonk, 145 bpm felt in half time, B minor with a lowered second, 80 bars (2:12).

The black plate goes on the press last and makes everything heavy. The snare falls only on the third beat, the 808
slides, the hats roll in threes. The line a player gets is the cowbell, tuned and played as a tune. Form: intro 8,
riff 16, slide 16 (other chords, long notes, the 808 slides), quiet part 8 (low voices; ends in half a bar of
nothing), drop 24 (the riff with answers twice, then the long notes over everything), end 8.

The tune in one line: b (rest) b d (rest) b f-sharp | e d b: a knock, a knock and a step, a knock and a leap, then
down in 3+3+2. In the slide part: three long notes up a chord, e g b. It stays between f-sharp 4 and d6."""
from music import Song, bars_of, hits, held, alive, tune, finish
import project as pj

RIFF_CHORDS = [['b2', 'd3', 'f#3'], ['b2', 'd3', 'f#3'], ['b2', 'd3', 'g3'], ['a#2', 'c#3', 'f#3']]                           # Bm Bm G F#
SLIDE_CHORDS = [['b2', 'e3', 'g3'], ['b2', 'e3', 'g3'], ['b2', 'd3', 'f#3'], ['b2', 'd3', 'f#3'],
                ['b2', 'd3', 'g3'], ['b2', 'd3', 'g3'], ['c3', 'e3', 'g3'], ['a#2', 'c#3', 'e3', 'f#3']]                       # Em Em Bm Bm G G C F#7

RIFF = ('b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:8 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | f#5:3 e5:3 c#5:2 a#4:4 r:4 | '
        'b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:2 d5:2 e5:4 | g5:2 r:2 g5:2 f#5:2 r:2 d5:2 b4:4 | c#5:6 r:2 f#4:4 r:4')
RIFF2 = ('b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:8 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | f#5:3 e5:3 c#5:2 f#5:4 r:4 | '
         'b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:2 e5:2 f#5:4 | a5:2 r:2 a5:2 g5:2 r:2 e5:2 d5:4 | c#5:4 a#4:4 f#4:6 r:2')
LONG = ('e5:6 g5:6 b5:4 | a5:3 g5:3 e5:2 r:8 | d5:6 f#5:6 b5:4 | a5:3 f#5:3 d5:2 r:8 | '
        'g5:6 b5:6 d6:4 | b5:3 g5:3 d5:2 r:4 g5:4 | e5:4 g5:4 c6:4 g5:4 | f#5:3 a#5:3 c#6:2 r:8')
LONG2 = ('e5:6 g5:6 b5:4 | a5:3 g5:3 e5:2 r:8 | d5:6 f#5:6 b5:4 | a5:3 f#5:3 d5:2 r:8 | '
         'g5:6 b5:6 d6:4 | b5:3 g5:3 d5:2 r:2 b5:2 d6:4 | c6:4 g5:4 e5:4 c6:4 | a#5:6 f#5:2 r:8')
ANSWERS = ('b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:2 b5:2 a5:4 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | f#5:3 e5:3 c#5:2 a#4:4 r:4 | '
           'b5:2 r:2 b5:2 a5:2 r:2 f#5:2 d5:4 | e5:3 d5:3 b4:2 r:2 d5:2 e5:4 | g5:2 r:2 g5:2 f#5:2 r:2 d5:2 b4:4 | c#5:4 a#4:4 f#5:6 r:2')
ANSWERS2 = ('b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:2 b5:2 d6:4 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | f#5:3 e5:3 c#5:2 f#5:4 r:4 | '
            'b5:2 r:2 b5:2 a5:2 r:2 f#5:2 b5:4 | a5:3 g5:3 e5:2 r:2 e5:2 f#5:4 | g5:2 r:2 g5:2 b5:2 r:2 d6:2 b5:4 | a#5:4 c#6:4 f#5:6 r:2')
LONG3 = ('e5:6 g5:6 b5:4 | a5:3 g5:3 e5:2 r:8 | d5:6 f#5:6 b5:4 | a5:3 f#5:3 d5:2 r:8 | '
         'g5:6 b5:6 d6:4 | b5:3 g5:3 d5:2 r:4 g5:4 | c6:4 g5:4 e5:4 g5:4 | f#5:3 a#5:3 f#5:2 c#6:6 r:2')
QUIET = 'r:16 | r:16 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | r:16 | e5:3 d5:3 b4:2 r:8 | r:16 | b4:4 d5:4 f#5:4 a5:4 | b5:6 r:10'
ENDING = 'b4:2 r:2 b4:2 d5:2 r:2 b4:2 f#5:4 | e5:3 d5:3 b4:2 r:8 | b4:2 r:2 b4:2 d5:2 r:2 b4:2 g5:4 | r:16 | b4:8 f#5:8 | b5:16 | r:16 | r:16'


def eight(text, roots):
    """One bar of the 808 for each root: `text` with R for the root."""
    return ' | '.join(text.replace('R', r) for r in roots)


def slides(roots):
    """The 808 of the slide part: a long root, then a short octave that slides back down into the root."""
    out = []
    for b, r in enumerate(roots):
        k, t = pj.STEP, b * 3840
        low = tune(r + ':4')[0]['n']
        out += [pj.note(t, 9.5 * k, low, 0.9), pj.note(t + 10 * k, 2 * k, low + 12, 0.85), pj.note(t + 12 * k, 3.6 * k, low, 0.85, glide=True)]
    return out


def song(gain=0.0):
    s = Song('black-plate', 'Black Plate', 145, key={'root': 11, 'scale': 'phrygian'}, preview=48)
    band = s.strip('Band')
    room = s.strip('Reverb', [pj.slot('reverb', size=0.8, decay=3.2, damp=0.65, predelay=0.02, lowCut=350)], out=band)
    kick_s = s.strip('Kick', [pj.slot('drive', mix=0.4, type=0, amount=0.35)], out=band)
    drum_s = s.strip('Drums', [pj.slot('comp', threshold=-18, ratio=3, attack=0.008, release=0.09, makeup=2)], sends=[(room, -16)], out=band)
    bass_s = s.strip('808', [pj.slot('duck', listens=kick_s, depth=0.35, release=0.08), pj.slot('drive', mix=0.55, type=0, amount=0.5), pj.slot('width', width=0.3, bassMono=200)], out=band)
    pad_s = s.strip('Dark', [pj.slot('filter', type=1, cutoff=2400, reso=0.2), pj.slot('duck', listens=kick_s, depth=0.4, release=0.25)], sends=[(room, -7)], out=band)
    bell_s = s.strip('Keys', [pj.slot('drive', mix=0.35, type=1, amount=0.4), pj.slot('delay', mix=0.25, time=6, feedback=0.4, tone=0.35)], sends=[(room, -8)], pan=-0.2, out=band)
    hole_s = s.strip('Cowbell', [pj.slot('drive', mix=0.5, type=0, amount=0.45), pj.slot('eq', lowCut=250, highCut=9000), pj.slot('delay', mix=0.14, time=6, feedback=0.3, tone=0.4)],
                     sends=[(room, -11)], out=band)
    fx_s = s.strip('Effects', sends=[(room, -5)], out=band)

    kick = s.ch('Kick', 'kit.trap.kick', kick_s, volume=-6)
    snare = s.ch('Snare', 'kit.trap.snare', drum_s, volume=0)
    clap = s.ch('Clap', 'kit.trap.clap', drum_s, volume=-5)
    hat = s.ch('Hat', 'kit.trap.hat', drum_s, volume=-2, pan=0.2, choke=1)
    ohat = s.ch('Open hat', 'kit.trap.open-hat', drum_s, volume=-8, pan=0.2, choke=1)
    rim = s.ch('Rim', 'drum.rim', drum_s, volume=-10, pan=-0.3)
    crash = s.ch('Crash', 'drum.crash', drum_s, volume=-8, pan=-0.2)
    # The 808 sounds c2 on its root key: with the root on c2 a written note is the note heard.
    low = s.ch('808', 'bass.808-largo', bass_s, volume=-4, root=36, glide=0.12)
    pad = s.ch('Dark chords', 'pad.oscuro', pad_s, volume=1)
    voices = s.ch('Low voices', 'choir.graves', pad_s, volume=-6)
    keys = s.ch('Worn keys', 'keys.gastadas', bell_s, volume=-3)
    hit = s.ch('Orchestra hit', 'stab.orquesta', fx_s, volume=-9)
    # The cowbell rings at 800 Hz on its root key, a little above g5: tuned so that a written note is the note heard.
    bell = s.ch('Cowbell (the missing line)', 'drum.cencerro', hole_s, volume=7, hole=True, root=79, tune=-0.35, decay=0.72)
    riser = s.ch('Riser', 'fx.subida-de-ruido', fx_s, volume=-13, decay=0.85)
    boom = s.ch('Impact', 'fx.golpe-grave', fx_s, volume=-8)

    # ---- drums in half time: the snare on 3 only; hats in eighths with rolls in threes and in thirty-seconds
    def hats(text, rolls=()):
        out = hits(text)
        for at, count, step, v in rolls:               # at in sixteenths; a roll replaces what stood there
            out = [n for n in out if not at * 240 <= n['t'] < at * 240 + count * step] + hits('o' * count, at=at * 240, step=step, length=step * 0.8, vel=v)
        return sorted(out, key=lambda n: n['t'])
    beat = {kick: hits('x.....x...x.....|x.....x......x..'), snare: hits('........X.......|........X.......'), clap: hits('........x.......|........x.......'),
            hat: alive(hats('x.x.x.x.x.x.x.x.|x.x.x.x.x.x.x.x.', [(12, 6, 160, 0.8), (28, 4, 120, 0.7)]), 3), ohat: hits('....o...........|....o...........')}
    turn = {kick: hits('x.....x...x.....|x.....x...x..x..'), snare: hits('........X.......|........X.....xx'), clap: hits('........x.......|........x.......'),
            hat: alive(hats('x.x.x.x.x.x.x.x.|x.x.x.x.x.x.x...', [(4, 6, 160, 0.8), (24, 8, 120, 0.7)]), 5), ohat: hits('....o...........|............o...'), rim: hits('...o.......o....|...o............')}
    fill = {kick: hits('x.....x...x.....|x.....x.........'), snare: hits('........X.......|........X..x.xxx'), clap: hits('........x.......|........x.......'),
            hat: alive(hats('x.x.x.x.x.x.x.x.|x.x.x.x.........', [(12, 6, 160, 0.8)]), 7), ohat: hits('....o...........|................')}
    thin = {hat: alive(hats('x.x.x.x.x.x.x.x.|x.x.x.x.x.x.x.x.', [(28, 6, 160, 0.7)]), 9), rim: hits('...o.......o....|...o......o.....')}
    build = {snare: hits('x...x...x...x...|x.x.x.x.xxxx....', vel=0.75), kick: hits('x.......x.......|x...x...x.......')}
    d_beat, d_turn, d_fill = s.pat('Half time', 2, beat), s.pat('Half time, turn', 2, turn), s.pat('Half time, snare fill', 2, fill)
    d_thin, d_build = s.pat('Hats and rim', 2, thin), s.pat('Snare build', 2, build)
    d_crash = s.pat('Crash', 1, {crash: hits('x')})

    b_riff = s.pat('808, riff', 4, {low: bars_of(eight('R:6 R:2 r:2 R:5 r:1', ['b1', 'b1', 'g1']) + ' | f#1:6 f#1:2 r:2 f#1:2 a#1:2 c#2:2', 4, vel=0.9, gate=0.95)})
    b_slide = s.pat('808, slides', 8, {low: slides(['e1', 'e1', 'b1', 'b1', 'g1', 'g1', 'c2', 'f#1'])})
    b_long = s.pat('808, long notes', 4, {low: bars_of('b1:14 r:2 | b1:14 r:2 | g1:14 r:2 | f#1:10 r:6', 4, vel=0.8, gate=1)})
    p_riff, p_slide = s.pat('Dark chords, riff', 4, {pad: held(RIFF_CHORDS, vel=0.65, up=12)}), s.pat('Dark chords, slide', 8, {pad: held(SLIDE_CHORDS, vel=0.65, up=12)})
    p_quiet = s.pat('Dark chords, quiet part', 8, {pad: held([RIFF_CHORDS[0], RIFF_CHORDS[2], SLIDE_CHORDS[0], RIFF_CHORDS[3]], 2, vel=0.6, up=12)})
    v_quiet = s.pat('Low voices', 8, {voices: held([RIFF_CHORDS[0], RIFF_CHORDS[2], SLIDE_CHORDS[0], RIFF_CHORDS[3]], 2, vel=0.6)})
    v_slide = s.pat('Low voices, slide', 8, {voices: held(SLIDE_CHORDS, vel=0.6)})
    k_riff = s.pat('Worn keys', 4, {keys: alive(bars_of('r:8 f#4+b4:3 f#4+b4:3 d4:2 | r:16 | r:8 g4+b4:3 g4+b4:3 d4:2 | r:8 f#4+a#4:8', 4, vel=0.7, gate=0.9), 5)})
    k_slide = s.pat('Worn keys, slide', 8, {keys: alive(bars_of('r:8 b3:2 e4:2 g4:4 | r:16 | r:8 b3:2 d4:2 f#4:4 | r:16 | r:8 b3:2 d4:2 g4:4 | r:16 | r:8 c4:2 e4:2 g4:4 | r:8 a#3+e4:8', 8, vel=0.7, gate=0.9), 6)})
    o_hit = s.pat('Orchestra hit', 4, {hit: tune('b2+f#3+b3+d4:4', vel=0.9)})
    m_a, m_a2 = s.pat('Cowbell, riff', 8, {bell: bars_of(RIFF, 8, vel=0.85)}), s.pat('Cowbell, riff closes', 8, {bell: bars_of(RIFF2, 8, vel=0.85)})
    m_b, m_b2 = s.pat('Cowbell, long notes', 8, {bell: bars_of(LONG, 8, vel=0.88)}), s.pat('Cowbell, long notes close', 8, {bell: bars_of(LONG2, 8, vel=0.88)})
    m_h, m_h2 = s.pat('Cowbell, riff with answers', 8, {bell: bars_of(ANSWERS, 8, vel=0.92)}), s.pat('Cowbell, answers close', 8, {bell: bars_of(ANSWERS2, 8, vel=0.94)})
    m_b3 = s.pat('Cowbell, long notes over everything', 8, {bell: bars_of(LONG3, 8, vel=0.92)})
    m_q, m_end = s.pat('Cowbell, quiet part', 8, {bell: bars_of(QUIET, 8, vel=0.78)}), s.pat('Cowbell, last word', 8, {bell: bars_of(ENDING, 8, vel=0.82)})
    f_rise, f_boom = s.pat('Riser', 2, {riser: [pj.note(0, 1.5 * s.bar, 60, 0.8)]}), s.pat('Sub boom', 2, {boom: hits('X')})

    last = s.pat('Last chord', 3, {pad: held([RIFF_CHORDS[0]], 3, vel=0.6, up=12), low: tune('b1:40', vel=0.8, gate=1), keys: tune('f#4+b4:8 d4:24', vel=0.65)})

    def drums(start, bars):
        for b in range(0, bars, 2):
            s.put('Drums', d_fill if b % 8 == 6 else d_turn if b % 4 == 2 else d_beat, start + b)

    # intro 0-8: dark chords and the worn keys, hats from bar 4
    s.mark(0, 'Intro'); s.put('Dark chords', p_riff, 0, 8); s.put('Keys', k_riff, 0, 8); s.put('Drums', d_thin, 4, 2); s.put('Drums', d_build, 6); s.put('Effects', f_rise, 6)
    # riff 8-24
    s.mark(8, 'Riff'); s.put('Crash', d_crash, 8); s.put('Effects', f_boom, 8); drums(8, 16); s.put('808', b_riff, 8, 16); s.put('Dark chords', p_riff, 8, 16); s.put('Keys', k_riff, 16, 8)
    s.put('Cowbell', m_a, 8); s.put('Cowbell', m_a2, 16)
    # slide 24-40: other chords, the 808 slides, long notes
    s.mark(24, 'Slide'); s.put('Crash', d_crash, 24); s.put('Effects', f_boom, 24); drums(24, 16); s.put('808', b_slide, 24, 16); s.put('Dark chords', p_slide, 24, 16)
    s.put('Keys', k_slide, 24, 16); s.put('Voices', v_slide, 32); s.put('Cowbell', m_b, 24); s.put('Cowbell', m_b2, 32); s.put('Effects', f_rise, 38)
    # quiet part 40-48: voices and chords, no drums until the build
    s.mark(40, 'Quiet part'); s.put('Effects', f_boom, 40); s.put('Dark chords', p_quiet, 40, 7.5); s.put('Voices', v_quiet, 40, 7.5); s.put('808', b_long, 44, 3.5)
    s.put('Drums', d_build, 46, 1.5); s.put('Cowbell', m_q, 40, 7.5); s.put('Effects', f_rise, 46, 1.5); s.hush(band, 47.5)
    # drop 48-72
    s.mark(48, 'Drop'); s.put('Crash', d_crash, 48); s.put('Effects', f_boom, 48); drums(48, 24); s.put('808', b_riff, 48, 16); s.put('Dark chords', p_riff, 48, 16)
    s.put('Keys', k_riff, 48, 16); s.put('Hits', o_hit, 48, 16); s.put('Cowbell', m_h, 48); s.put('Cowbell', m_h2, 56); s.put('Crash', d_crash, 56)
    s.put('Crash', d_crash, 64); s.put('Effects', f_boom, 64); s.put('808', b_slide, 64); s.put('Dark chords', p_slide, 64); s.put('Keys', k_slide, 64); s.put('Voices', v_slide, 64)
    s.put('Hits', o_hit, 64, 8); s.put('Cowbell', m_b3, 64)
    # end 72-80: the riff once more over hats and a long 808, then three knocks up the chord over the last one
    s.mark(72, 'End'); s.put('Effects', f_boom, 72); s.put('Drums', d_thin, 72, 4); s.put('808', b_long, 72); s.put('Dark chords', p_riff, 72, 4); s.put('Last chord', last, 76); s.put('Cowbell', m_end, 72)

    s.auto('Dark chords open', ('slot', pad_s, 0, 'cutoff'), 0, [(0, 300, 0.4), (8, 2400, 0)])
    s.auto('Dark chords in the quiet part', ('strip', pad_s, 'volumeDb'), 40, [(0, 4, 0), (7.5, 6, 0), (8, 0, 0)])
    s.auto('Dark chords open before the drop', ('slot', pad_s, 0, 'cutoff'), 40, [(0, 900, 0), (7.5, 4500, 0.4), (8, 2400, 0)])
    s.auto('Dark chords fade', ('strip', pad_s, 'volumeDb'), 76, [(0, 0, 0), (3, -30, 0)])
    s.auto('Hats fade', ('strip', drum_s, 'volumeDb'), 72, [(0, 0, 0), (4, -20, 0)])
    finish(s, gain, glue=False, ceiling=-1.2)
    return s
