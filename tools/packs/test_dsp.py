"""Tests of the measuring in dsp.py on made signals whose truth is known. Run: python tools/packs/test_dsp.py

Recordings cannot say what their true pitch is; a made tone can. Each test here fails if the part it guards is
taken out or made worse (the numbers in the messages are what was measured when the test was written).
"""
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
import check  # noqa: E402
import dsp  # noqa: E402

SR = 44100


def tone(key, seconds, sr=SR, vibrato_cents=0.0, vibrato_hz=5.5, decay=0.0, stretch=0.0, partials=10, tremolo_db=0.0, seed=1):
    """A tone on `key` (with fraction): harmonics falling off, optional vibrato, decay, stiff-string stretch."""
    t = np.arange(int(seconds * sr)) / sr
    f0 = dsp.hz_of(key)
    cents = vibrato_cents * np.sin(2 * np.pi * vibrato_hz * t)
    phase = 2 * np.pi * np.cumsum(f0 * 2 ** (cents / 1200)) / sr
    rng = np.random.default_rng(seed)
    x = np.zeros(len(t))
    for h in range(1, partials + 1):
        if h * f0 * 1.1 > sr / 2:
            break
        x += np.sin(h * math.sqrt(1 + stretch * h * h) * phase + rng.uniform(0, 6.28)) / h ** 1.2
    if decay:
        x *= np.exp(-t * decay)
    if tremolo_db:
        x *= 10 ** (tremolo_db / 20 * np.sin(2 * np.pi * vibrato_hz * t))
    return 0.3 * x / np.abs(x).max()


def cents(a, b):
    return (a - b) * 100


def test_pitch_of_plain_tones():
    # Both measures find a steady tone within a third of a cent, from a low bass note to a high flute note.
    for key in (28.0, 40.37, 57.0, 69.21, 84.0, 96.5):
        x = tone(key, 1.5)
        lo, hi = int(0.2 * SR), int(1.3 * SR)
        guess = dsp.hz_of(key + 0.2)  # the first guess may be 20 cents off
        a = dsp.track_harmonic(x, SR, lo, hi, guess)
        b = dsp.track_period(x, SR, lo, hi, guess)
        assert abs(cents(a, key)) < 0.35, f"harmonic measure {cents(a, key):+.2f} cents off on key {key}"
        assert abs(cents(b, key)) < 0.35, f"period measure {cents(b, key):+.2f} cents off on key {key}"


def test_pitch_with_vibrato_is_the_mean():
    # A single reading of a tone with 30 cents of vibrato is up to 30 cents off; the track's mean is within 1.
    for key in (55.0, 76.3, 88.0):
        x = tone(key, 2.2, vibrato_cents=30)
        lo, hi = int(0.2 * SR), int(0.2 * SR + 11 * SR / 5.5)  # whole turns of the vibrato, as a loop has
        a = dsp.track_harmonic(x, SR, lo, hi, dsp.hz_of(key))
        b = dsp.track_period(x, SR, lo, hi, dsp.hz_of(key))
        assert abs(cents(a, key)) < 1.0 and abs(cents(b, key)) < 1.0, f"vibrato: {cents(a, key):+.2f} / {cents(b, key):+.2f} cents on key {key}"


def test_pitch_of_a_dying_note():
    for key in (33.0, 52.4, 64.0):
        x = tone(key, 2.0, decay=3.0)
        lo, hi = dsp.pitch_region(x, SR)
        a = dsp.track_harmonic(x, SR, lo, hi, dsp.hz_of(key), 5)
        b = dsp.track_period(x, SR, lo, hi, dsp.hz_of(key))
        assert abs(cents(a, key)) < 0.5 and abs(cents(b, key)) < 0.5, f"decay: {cents(a, key):+.2f} / {cents(b, key):+.2f} cents on key {key}"


def test_period_measure_does_not_jump_a_period():
    # At 20 ms the wave of a high note has turned many times; searching too wide matches it one turn early or
    # late, which reads 50 cents and more off.
    key = 91.0
    x = tone(key, 1.0)
    b = dsp.track_period(x, SR, int(0.1 * SR), int(0.9 * SR), dsp.hz_of(key + 0.25))
    assert abs(cents(b, key)) < 0.5, f"{cents(b, key):+.1f} cents"


def test_wrong_octave_in_the_name_is_not_believed():
    x = tone(67.0, 1.2)
    key, _, how = dsp.pitch(x, SR, int(0.2 * SR), int(1.0 * SR), dsp.note_in_name("Vln_G3_p.wav"))
    assert abs(key - 67.0) < 0.05 and how == "measured", (key, how)
    # And a name helps where the measurement alone lands on the fifth: a tone whose third harmonic is strongest.
    assert dsp.note_in_name("LLVln_ArcoVib_A#3_f.wav") == (10, 58)
    assert dsp.note_in_name("Eb1_mf_d.wav") == (3, 27)
    assert dsp.note_in_name("staccato_a3_rr1.wav") == (9, 57)
    assert dsp.note_in_name("bar_f_01.flac") is None


def test_loop_of_a_vibrato_tone_has_no_seam():
    key = 62.0
    x = tone(key, 4.0, vibrato_cents=25)
    loop = dsp.find_loop(x, SR, dsp.hz_of(key), int(0.4 * SR), int(3.8 * SR), 1.0, 2.2)
    assert loop is not None and (loop["b"] - loop["a"]) / SR >= 1.0
    y, fade, _ = dsp.bake_loop(x[:, None], loop["a"], loop["b"], SR)
    m = y[:, 0]
    seam = check.seam_click(m, SR, loop["a"], loop["b"], dsp.hz_of(key))
    assert seam < 1.5, f"seam {seam:.2f}"
    # The pitch of the loop played round and round is still the tone's.
    again = check.looped(m, loop["a"], loop["b"], 3)
    b = dsp.track_period(again, SR, loop["a"], len(again) - 64, dsp.hz_of(key))
    assert abs(cents(b, key)) < 1.5, f"{cents(b, key):+.2f}"
    # A loop cut anywhere, without the fade, clicks: the check must see that.
    bad = check.seam_click(x, SR, loop["a"], loop["a"] + int(1.2345 * SR), dsp.hz_of(key))
    assert bad > 3.0, f"a hard cut read only {bad:.2f}"


def test_loudness_ignores_what_the_ear_ignores():
    low, high = tone(33.0, 1.0, partials=1), tone(81.0, 1.0, partials=1)
    assert dsp.loudness(high[:, None], SR) - dsp.loudness(low[:, None], SR) > 3.0, "a low tone of the same power must count as quieter"
    assert abs(dsp.loudness(0.5 * high[:, None], SR) - dsp.loudness(high[:, None], SR) + 6.02) < 0.05


def test_flatten_holds_a_swell_steady_and_keeps_tremolo():
    t = np.arange(4 * SR) / SR
    x = (tone(60.0, 4.0, tremolo_db=2.0) * 10 ** (-(t * 2.0) / 20))[:, None]  # fades by 2 dB each second
    lo, hi = int(0.5 * SR), int(3.5 * SR)
    y = dsp.flatten(x, SR, lo, hi)[:, 0]
    at, slow = dsp.env_db(y, SR, 0.3, 0.05)
    part = slow[(at > lo + 0.3 * SR) & (at < hi - 0.3 * SR)]
    assert part.max() - part.min() < 0.8, f"slow level still moves {part.max() - part.min():.1f} dB"
    at, fast = dsp.env_db(y, SR, 0.03, 0.005)
    part = fast[(at > lo + 0.3 * SR) & (at < hi - 0.3 * SR)]
    assert part.max() - part.min() > 3.0, "the tremolo was ironed out with the swell"
    assert np.allclose(y[: lo - int(0.2 * SR)], x[: lo - int(0.2 * SR), 0]), "the start of the note was touched"


def test_hiss_is_read_only_where_nothing_plays():
    note = tone(60.0, 1.0)
    hiss = 10 ** (-60 / 20) * 0.3 * np.random.default_rng(3).standard_normal(int(0.4 * SR))
    floor = dsp.noise_floor(np.concatenate([hiss, note + 0 * note]), SR)
    assert floor is not None and 50 < floor < 70, floor
    assert dsp.noise_floor(note, SR) is None, "a recording with no silence says nothing about its hiss"


def test_the_players_pitch_measure_is_ported_right():
    # A tone 30 cents sharp of what is claimed must read +30, as packcheck.rs would read it.
    for key in (36.0, 60.0, 84.0):
        x = tone(key + 0.30, 0.6)
        c = dsp.cents_player(x[int(0.08 * SR): int(0.43 * SR)], SR, dsp.hz_of(key))
        assert c is not None and abs(c - 30.0) < 1.0, f"read {c} on key {key}"
    assert dsp.cents_player(np.random.default_rng(4).standard_normal(SR // 2), SR, 440.0) is None, "noise has no pitch"


def test_a_click_in_a_held_note_is_found():
    x = tone(45.0, 3.0)
    quiet, _ = dsp.corner(x, SR)
    assert quiet < 2.0, f"a clean tone read {quiet:.1f}"
    x[int(1.703 * SR)] += 0.2
    loud, when = dsp.corner(x, SR)
    assert loud > 4.0 and abs(when - 1.7) < 0.02, (loud, when)


def test_where_a_note_speaks():
    t = np.arange(SR) / SR
    x = tone(60.0, 1.0) * np.clip(t / 0.3, 0, 1)  # rises for 0.3 s
    assert abs(dsp.speaks(x) / SR - 0.1) < 0.02, dsp.speaks(x) / SR
    # Two notes of the same level after the stroke read the same, however hard the stroke was.
    hit = tone(60.0, 1.0) * (1 + 3 * np.exp(-t * 60))
    assert abs(dsp.body_db(hit, SR, 0) - dsp.body_db(tone(60.0, 1.0), SR, 0)) < 0.2


def test_onset_and_trim():
    x = np.concatenate([1e-5 * np.random.default_rng(2).standard_normal(int(0.3 * SR)), tone(60.0, 1.0)])
    on = dsp.onset(x, SR)
    assert abs(on - 0.3 * SR) < 0.006 * SR, f"onset found {on / SR:.3f} s, the note begins at 0.300"


def _pack(zones):
    """A made pack in a folder of its own: zones = [(root, seconds of sound, gainDb)]. Returns the folder."""
    import json
    import tempfile
    import soundfile as sf
    # Made packs lie in the worktree's own `out`, which git leaves out: the system's temp folder is shared.
    home = Path(__file__).resolve().parents[2] / "out" / "packs-test"
    home.mkdir(parents=True, exist_ok=True)
    folder = Path(tempfile.mkdtemp(prefix="pack-", dir=home))
    out = []
    for i, (root, seconds, gain) in enumerate(zones):
        name = f"k{root}-{i}.flac"
        sf.write(str(folder / name), 0.2 * tone(root, seconds, decay=6.0 if seconds < 1.0 else 0.0), SR, format="FLAC", subtype="PCM_16")
        out.append(dict(file=name, root=root, fine=0.0, **({"gainDb": gain} if gain else {})))
    (folder / "pack.json").write_text(json.dumps(dict(format=1, id="made", zones=out)), "utf-8")
    return folder


def test_a_recording_turned_down_alone_shows_as_a_step():
    even = dsp.worst_step(dsp.as_played(_pack([(60, 1.0, 0), (62, 1.0, 0), (64, 1.0, 0)]), 100))[0]
    assert even < 1.0, f"three equal notes read {even:.1f} dB apart"
    step = dsp.worst_step(dsp.as_played(_pack([(60, 1.0, 0), (62, 1.0, -6.0), (64, 1.0, 0)]), 100))[0]
    assert 5.0 < step < 7.0, f"a note turned down 6 dB reads as a step of {step:.1f} dB"


def test_a_key_far_from_any_recording_shows_as_a_step():
    # A note of 0.2 s played an octave up is over after 0.1 s: nothing is left where the player listens.
    step, (below, above) = dsp.worst_step(dsp.as_played(_pack([(60, 0.2, 0), (84, 0.2, 0)]), 100))
    assert step > 20.0, f"the hole between the two recordings reads as only {step:.1f} dB"


def test_uneven_strokes_and_takes_are_found_as_the_player_plays_them():
    even = dsp.Played(_pack([(60, 0.5, 0), (60, 0.5, 0), (63, 0.5, 0), (63, 0.5, 0)]))
    step, _, spread, _ = dsp.stroke_steps(even.strokes(100))
    assert step < 1.5 and spread < 0.5, f"equal notes read {step:.1f} dB apart, their takes {spread:.1f}"
    odd = dsp.Played(_pack([(60, 0.5, 0), (60, 0.5, -5.0), (63, 0.5, 0), (63, 0.5, 0)]))
    step, at, spread, where = dsp.stroke_steps(odd.strokes(100))
    assert 4.0 < spread < 6.0 and where in (60, 61), f"a take 5 dB down reads {spread:.1f} dB apart at key {where}"
    assert step > 4.0, f"the step to the next recording's stroke reads {step:.1f} dB"


def test_blend_mixes_in_the_neighbouring_recording():
    p = dsp.Played(_pack([(60, 0.5, 0), (64, 0.5, 12.0)]))
    alone = dsp.stroke_db(*p.note(61, 100, 0, 0.0))
    mixed = dsp.stroke_db(*p.note(61, 100, 0, 1.0))
    assert mixed - alone > 3.0, f"a quarter of the way to a louder recording, blend 1 must mix it in ({mixed - alone:+.1f} dB)"
    assert abs(dsp.stroke_db(*p.note(60, 100, 0, 1.0)) - dsp.stroke_db(*p.note(60, 100, 0, 0.0))) < 0.01, "on a recorded key nothing is mixed"
    assert abs(dsp.stroke_db(*p.note(61, 100, 0, 0.5)) - alone) < 0.01, "blend 0.5 mixes only in the middle half of the way"


def test_a_loop_that_dips_at_every_turn_is_found():
    x = 0.2 * tone(69, 3.0)
    a, b = SR, 2 * SR
    steady = dsp.loop_dip(x, SR, a, b)
    assert steady[0] < 1.0 and not dsp.dips_at_the_join(steady), f"a steady tone reads a dip of {steady[0]:.1f} dB"
    wavy = dsp.loop_dip(0.2 * tone(69, 3.0, tremolo_db=8.0), SR, a, b)
    assert not dsp.dips_at_the_join(wavy), f"a tone that wavers everywhere is taken for a bad loop: {wavy}"
    x[b - 2000: b] *= 0.08  # 22 dB down for 45 ms before the loop closes
    dip = dsp.loop_dip(x, SR, a, b)
    assert dip[0] > 10.0 and dsp.dips_at_the_join(dip), f"a hole of 22 dB at the loop's end reads as a dip of only {dip[0]:.1f} dB"


def test_a_hole_in_a_held_note_is_found():
    x = 0.2 * tone(72, 4.0, vibrato_cents=20.0, tremolo_db=3.0)
    assert dsp.hole(x, SR, int(0.2 * SR), int(3.8 * SR)) is None, "a note that only wavers has no hole"
    x[int(2.05 * SR): int(2.10 * SR)] *= 0.1  # 20 dB down for 50 ms
    got = dsp.hole(x, SR, int(0.2 * SR), int(3.8 * SR))
    assert got is not None and abs(got[0] - 2.07) < 0.04 and got[1] > 12.0, f"the hole at 2.05 s was read as {got}"
    x = 0.2 * tone(72, 4.0)
    x[int(2.05 * SR): int(2.06 * SR)] *= 0.1  # 10 ms: too short to count
    assert dsp.hole(x, SR, int(0.2 * SR), int(3.8 * SR)) is None, "a dip of 10 ms is not a hole"


def test_a_stretch_shorter_than_one_window_has_a_level():
    at, db = dsp.env_db(0.1 * np.ones(40), SR, 0.004, 0.001)
    assert len(db) == 1 and np.isfinite(db[0])


if __name__ == "__main__":
    failed = 0
    for name, fn in sorted(globals().items()):
        if name.startswith("test_") and callable(fn):
            try:
                fn()
                print("ok  ", name)
            except AssertionError as e:
                failed += 1
                print("FAIL", name, "-", e)
    import shutil
    shutil.rmtree(Path(__file__).resolve().parents[2] / "out" / "packs-test", ignore_errors=True)
    sys.exit(1 if failed else 0)
