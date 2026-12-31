"""Listening by measuring: reading wave files, loudness (ITU-R BS.1770), true peak, spectra by thirds of an octave.
Nothing in here plays a sound."""
import struct
import numpy as np
from scipy import signal

RATE = 48000


def read(path):
    """A wave file of 32 bit floats as an array (frames, channels) and its rate."""
    b = open(path, 'rb').read()
    at, fmt, data = 12, None, None
    while at + 8 <= len(b):
        tag, size = b[at:at + 4], struct.unpack('<I', b[at + 4:at + 8])[0]
        if tag == b'fmt ':
            fmt = struct.unpack('<HHIIHH', b[at + 8:at + 24])
        elif tag == b'data':
            data = b[at + 8:at + 8 + size]
        at += 8 + size + (size & 1)
    kind, ch, rate, _, _, bits = fmt
    if kind == 3 and bits == 32:
        x = np.frombuffer(data, '<f4').astype(np.float64)
    elif bits == 16:
        x = np.frombuffer(data, '<i2').astype(np.float64) / 32768
    else:
        raise ValueError(f'{path}: {bits} bit of kind {kind} is not read here')
    return x.reshape(-1, ch), rate


def write(path, x, rate=RATE):
    x = np.atleast_2d(np.asarray(x, dtype='<f4').T).T if np.ndim(x) == 1 else np.asarray(x, dtype='<f4')
    ch = x.shape[1]
    data = x.astype('<f4').tobytes()
    head = b'RIFF' + struct.pack('<I', 36 + len(data)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 3, ch, rate, rate * ch * 4, ch * 4, 32) + b'data' + struct.pack('<I', len(data))
    open(path, 'wb').write(head + data)


def db(x):
    return 20 * np.log10(np.maximum(np.abs(x), 1e-12))


def k_weight(x, rate=RATE):
    """The two filters of BS.1770, worked out for any rate."""
    def shelf():
        f0, g, q = 1681.974450955533, 3.999843853973347, 0.7071752369554196
        k = np.tan(np.pi * f0 / rate); vh = 10 ** (g / 20); vb = vh ** 0.4996667741545416
        a0 = 1 + k / q + k * k
        return [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0], [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    def high():
        f0, q = 38.13547087602444, 0.5003270373238773
        k = np.tan(np.pi * f0 / rate)
        a0 = 1 + k / q + k * k
        return [1, -2, 1], [1, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]
    b1, a1 = shelf(); b2, a2 = high()
    return signal.lfilter(b2, a2, signal.lfilter(b1, a1, x, axis=0), axis=0)


def blocks(x, rate=RATE, seconds=0.4, hop=0.1):
    """Mean square of the K-weighted sound, all channels added, for each block."""
    k = k_weight(x, rate)
    p = np.sum(k * k, axis=1)
    c = np.concatenate([[0], np.cumsum(p)])
    n, h = int(seconds * rate), int(hop * rate)
    if len(p) < n:
        return np.array([c[-1] / max(1, len(p))])
    starts = np.arange(0, len(p) - n + 1, h)
    return (c[starts + n] - c[starts]) / n


def lufs_of(ms):
    return -0.691 + 10 * np.log10(np.maximum(ms, 1e-12))


def lufs(x, rate=RATE):
    """Integrated loudness with both gates."""
    b = blocks(x, rate)
    b = b[lufs_of(b) > -70]
    if not len(b):
        return -120.0
    b2 = b[lufs_of(b) > lufs_of(b.mean()) - 10]
    return float(lufs_of(b2.mean() if len(b2) else b.mean()))


def loudest(x, rate=RATE, seconds=0.4):
    """The loudest stretch of that length (momentary loudness at 0.4 s, short-term at 3 s)."""
    return float(lufs_of(blocks(x, rate, seconds, min(0.05, seconds / 4)).max()))


def true_peak(x):
    """dB of the highest point of the wave between the samples as well (4 times oversampled)."""
    return float(db(np.max(np.abs(signal.resample_poly(x, 4, 1, axis=0)))))


THIRDS = 1000 * 2.0 ** (np.arange(-17, 14) / 3)   # 20 Hz to 20 kHz


def thirds(x, rate=RATE):
    """Level in dB of each third of an octave, of the sum of the channels' powers."""
    mono = x if x.ndim == 1 else None
    spec = 0
    cols = [x] if mono is not None else [x[:, i] for i in range(x.shape[1])]
    for col in cols:
        f, p = signal.welch(col, rate, nperseg=min(16384, max(256, len(col))), scaling='spectrum')
        spec = spec + p
    out = []
    for c in THIRDS:
        m = (f >= c / 2 ** (1 / 6)) & (f < c * 2 ** (1 / 6))
        out.append(10 * np.log10(max(spec[m].sum(), 1e-14)))
    return np.array(out)


def envelope(x, rate=RATE, ms=5):
    """Peak level in steps of a few milliseconds."""
    mono = np.max(np.abs(x), axis=1) if x.ndim > 1 else np.abs(x)
    n = int(rate * ms / 1000)
    pad = (-len(mono)) % n
    return np.pad(mono, (0, pad)).reshape(-1, n).max(axis=1)


def width(x):
    """Side against mid in dB (very negative is mono), and the correlation of left and right."""
    l, r = x[:, 0], x[:, 1]
    mid, side = (l + r) / 2, (l - r) / 2
    e = lambda v: float(np.mean(v * v)) + 1e-14
    corr = float(np.sum(l * r) / (np.sqrt(np.sum(l * l) * np.sum(r * r)) + 1e-14))
    return 10 * np.log10(e(side) / e(mid)), corr


def for_listening(wav, path):
    """A render as a file for a person: 16 bit, and not more than a second of silence after its last sound."""
    import os
    x, rate = read(wav)
    loud = np.nonzero(np.abs(x).max(axis=1) > 10 ** (-60 / 20))[0]
    x = x[:min(len(x), loud[-1] + rate)] if len(loud) else x
    data = (np.clip(x, -1, 1) * 32767).astype('<i2').tobytes()
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, 'wb') as f:
        f.write(b'RIFF' + struct.pack('<I', 36 + len(data)) + b'WAVEfmt ' + struct.pack('<IHHIIHH', 16, 1, 2, rate, rate * 4, 4, 16) + b'data' + struct.pack('<I', len(data)) + data)
