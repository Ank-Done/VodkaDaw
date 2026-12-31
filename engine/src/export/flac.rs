//! A small FLAC writer. FLAC stores sound without loss: each block of samples is written as a guess (the next
//! sample from the few before it) plus what the guess got wrong, and the errors, being small, take few bits.
//! This writer uses the format's four fixed guesses and its code for small numbers ("Rice"), and for stereo the
//! better of left/right and middle/side. A specialised encoder squeezes a few percent more; every reader reads this.
use std::io::{Result, Write};

const BLOCK: usize = 4096;

struct Bits {
    bytes: Vec<u8>,
    acc: u64,
    n: u32,
}
impl Bits {
    fn put(&mut self, value: u64, bits: u32) {
        let mut left = bits;
        while left > 0 {
            let take = left.min(32);
            let part = (value >> (left - take)) & ((1u64 << take) - 1);
            self.acc = (self.acc << take) | part;
            self.n += take;
            while self.n >= 8 {
                self.bytes.push((self.acc >> (self.n - 8)) as u8);
                self.n -= 8;
            }
            left -= take;
        }
    }
    fn signed(&mut self, value: i64, bits: u32) {
        self.put(value as u64 & ((1u64 << bits) - 1), bits);
    }
    fn align(&mut self) {
        if self.n > 0 {
            self.put(0, 8 - self.n);
        }
    }
}

fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |mut crc, b| {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
        crc
    })
}
fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |mut crc, b| {
        crc ^= (*b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 };
        }
        crc
    })
}

/// What the guess of each order leaves over. Order 0 guesses nothing, order 1 "the same as before", order 2 "the
/// same step as before", and so on.
fn residual(x: &[i64], order: usize, out: &mut Vec<i64>) {
    out.clear();
    for i in order..x.len() {
        out.push(match order {
            0 => x[i],
            1 => x[i] - x[i - 1],
            2 => x[i] - 2 * x[i - 1] + x[i - 2],
            3 => x[i] - 3 * x[i - 1] + 3 * x[i - 2] - x[i - 3],
            _ => x[i] - 4 * x[i - 1] + 6 * x[i - 2] - 4 * x[i - 3] + x[i - 4],
        });
    }
}

#[inline]
fn fold(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}

/// The best Rice parameter for a run of errors and the bits it takes.
fn rice(part: &[i64], most: u32) -> (u32, u64) {
    let sum: u64 = part.iter().map(|v| fold(*v)).sum();
    let mean = sum / part.len().max(1) as u64;
    let guess = (64 - mean.leading_zeros()).saturating_sub(1).min(most);
    let cost = |k: u32| part.iter().map(|v| (fold(*v) >> k) + 1 + k as u64).sum::<u64>();
    (guess.saturating_sub(1)..=(guess + 1).min(most)).map(|k| (k, cost(k))).min_by_key(|x| x.1).unwrap_or((0, u64::MAX))
}

/// One channel of one block, as its bits. `bps` is the sample size of this channel (one more for a side channel).
struct Sub {
    order: usize,
    /// How many times the block is halved into parts with a Rice parameter each, and those parameters.
    split: u32,
    params: Vec<u32>,
    res: Vec<i64>,
    bits: u64,
    same: bool,
}

fn plan(x: &[i64], bps: u32) -> Sub {
    let n = x.len();
    if x.iter().all(|v| *v == x[0]) {
        return Sub { order: 0, split: 0, params: Vec::new(), res: Vec::new(), bits: 8 + bps as u64, same: true };
    }
    let wide = bps > 16;
    let most = if wide { 30 } else { 14 };
    let mut best = Sub { order: usize::MAX, split: 0, params: Vec::new(), res: Vec::new(), bits: 8 + bps as u64 * n as u64, same: false };
    let mut res = Vec::with_capacity(n);
    // The guess that leaves the least over.
    let order = (0..=4.min(n - 1))
        .min_by_key(|&o| {
            residual(x, o, &mut res);
            res.iter().map(|v| v.unsigned_abs()).sum::<u64>()
        })
        .unwrap_or(0);
    residual(x, order, &mut res);
    for split in 0..=6u32 {
        let parts = 1usize << split;
        if n % parts != 0 || n / parts <= order {
            break;
        }
        let mut bits = 8 + (order as u64 * bps as u64) + 6;
        let mut params = Vec::with_capacity(parts);
        let mut at = 0;
        for part in 0..parts {
            let len = n / parts - if part == 0 { order } else { 0 };
            let (k, cost) = rice(&res[at..at + len], most);
            bits += cost + if wide { 5 } else { 4 };
            params.push(k);
            at += len;
        }
        if bits < best.bits {
            best = Sub { order, split, params, res: Vec::new(), bits, same: false };
        }
    }
    if best.order != usize::MAX {
        best.res = res;
    }
    best
}

fn write_sub(w: &mut Bits, x: &[i64], bps: u32, sub: &Sub) {
    if sub.same {
        w.put(0b0_000000_0, 8);
        w.signed(x[0], bps);
        return;
    }
    if sub.order == usize::MAX {
        // Nothing helped (noise): the samples as they are.
        w.put(0b0_000001_0, 8);
        x.iter().for_each(|v| w.signed(*v, bps));
        return;
    }
    w.put((0b001000 | sub.order as u64) << 1, 8);
    x[..sub.order].iter().for_each(|v| w.signed(*v, bps));
    let wide = bps > 16;
    w.put(wide as u64, 2);
    w.put(sub.split as u64, 4);
    let parts = 1usize << sub.split;
    let mut at = 0;
    for part in 0..parts {
        let len = x.len() / parts - if part == 0 { sub.order } else { 0 };
        let k = sub.params[part];
        w.put(k as u64, if wide { 5 } else { 4 });
        for v in &sub.res[at..at + len] {
            let u = fold(*v);
            let mut zeros = u >> k;
            while zeros >= 32 {
                w.put(0, 32);
                zeros -= 32;
            }
            w.put(1, zeros as u32 + 1);
            if k > 0 {
                w.put(u & ((1u64 << k) - 1), k);
            }
        }
        at += len;
    }
}

/// The frame number in the format's own way of writing numbers of any size (as UTF-8 does).
fn number(w: &mut Bits, n: u64) {
    if n < 0x80 {
        return w.put(n, 8);
    }
    let extra = (1..=6).find(|&e| n < 1u64 << (5 * e + 6)).unwrap_or(6);
    w.put((0xFFu64 << (7 - extra)) & 0xFF | (n >> (6 * extra)), 8);
    for i in (0..extra).rev() {
        w.put(0x80 | ((n >> (6 * i)) & 0x3F), 8);
    }
}

/// Writes whole samples (already rounded to `bps` bits) as a FLAC stream. `channels` is 1 to 8.
pub(super) fn write(samples: &[i32], channels: usize, rate: u32, bps: u32, out: &mut dyn Write) -> Result<()> {
    let channels = channels.clamp(1, 8);
    let frames = samples.len() / channels;
    let mut body: Vec<u8> = Vec::with_capacity(samples.len() * 2);
    let (mut least, mut most) = (u32::MAX, 0u32);
    let rate_code = match rate {
        88_200 => 1, 176_400 => 2, 192_000 => 3, 8_000 => 4, 16_000 => 5, 22_050 => 6, 24_000 => 7, 32_000 => 8, 44_100 => 9, 48_000 => 10, 96_000 => 11,
        _ => 0,
    };
    let mut chans: Vec<Vec<i64>> = vec![Vec::with_capacity(BLOCK); channels + 2];
    for (index, block) in samples.chunks(BLOCK * channels).enumerate() {
        let n = block.len() / channels;
        for (c, chan) in chans.iter_mut().enumerate().take(channels) {
            chan.clear();
            chan.extend(block.iter().skip(c).step_by(channels).map(|v| *v as i64));
        }
        let mut w = Bits { bytes: Vec::with_capacity(n * channels * 2), acc: 0, n: 0 };
        // The header of the frame.
        w.put(0b1111_1111_1111_1000, 16);
        let size_code = match n {
            256 => 8, 512 => 9, 1024 => 10, 2048 => 11, 4096 => 12,
            _ if n <= 256 => 6,
            _ => 7,
        };
        w.put(size_code, 4);
        w.put(rate_code, 4);
        // Stereo: both sides, or one side and the difference, or the middle and the difference, whatever is least.
        let mut layout = channels as u64 - 1;
        let mut subs: Vec<(usize, u32, Sub)> = Vec::new();
        if channels == 2 {
            let (l, r) = (chans[0].clone(), chans[1].clone());
            chans[2] = l.iter().zip(&r).map(|(a, b)| (a + b) >> 1).collect();
            chans[3] = l.iter().zip(&r).map(|(a, b)| a - b).collect();
            let plans = [plan(&chans[0], bps), plan(&chans[1], bps), plan(&chans[2], bps), plan(&chans[3], bps + 1)];
            let cost = [plans[0].bits + plans[1].bits, plans[0].bits + plans[3].bits, plans[3].bits + plans[1].bits, plans[2].bits + plans[3].bits];
            let best = (0..4).min_by_key(|&i| cost[i]).unwrap_or(0);
            let [a, b, c, d] = plans;
            (layout, subs) = match best {
                0 => (1, vec![(0, bps, a), (1, bps, b)]),
                1 => (8, vec![(0, bps, a), (3, bps + 1, d)]),
                2 => (9, vec![(3, bps + 1, d), (1, bps, b)]),
                _ => (10, vec![(2, bps, c), (3, bps + 1, d)]),
            };
        } else {
            for c in 0..channels {
                subs.push((c, bps, plan(&chans[c], bps)));
            }
        }
        w.put(layout, 4);
        w.put(match bps { 8 => 1, 12 => 2, 16 => 4, 20 => 5, 24 => 6, _ => 0 }, 3);
        w.put(0, 1);
        number(&mut w, index as u64);
        match size_code {
            6 => w.put(n as u64 - 1, 8),
            7 => w.put(n as u64 - 1, 16),
            _ => {}
        }
        let crc = crc8(&w.bytes);
        w.put(crc as u64, 8);
        for (c, bits, sub) in &subs {
            write_sub(&mut w, &chans[*c], *bits, sub);
        }
        w.align();
        let crc = crc16(&w.bytes);
        w.put(crc as u64, 16);
        least = least.min(w.bytes.len() as u32);
        most = most.max(w.bytes.len() as u32);
        body.extend_from_slice(&w.bytes);
    }

    // The stream's own header: what a reader needs before the first frame.
    let mut head = Bits { bytes: Vec::with_capacity(42), acc: 0, n: 0 };
    head.put(0x664C_6143, 32);
    head.put(0x80, 8);
    head.put(34, 24);
    head.put(BLOCK as u64, 16);
    head.put(BLOCK as u64, 16);
    head.put(if frames == 0 { 0 } else { least as u64 }, 24);
    head.put(most as u64, 24);
    head.put(rate as u64, 20);
    head.put(channels as u64 - 1, 3);
    head.put(bps as u64 - 1, 5);
    head.put(frames as u64, 36);
    let bytes = (bps as usize).div_ceil(8);
    let mut raw = Vec::with_capacity(samples.len() * bytes);
    samples.iter().for_each(|v| raw.extend_from_slice(&v.to_le_bytes()[..bytes]));
    out.write_all(&head.bytes)?;
    out.write_all(&super::md5::md5(&raw))?;
    out.write_all(&body)
}
