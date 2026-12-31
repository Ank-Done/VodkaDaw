//! A FLAC reader for the tests, written from the format's description and not from the writer: what the writer
//! got wrong, this would not read back. It knows only what the writer may use (fixed guesses, Rice codes).

pub struct Flac {
    pub rate: u32,
    pub channels: usize,
    pub bps: u32,
    pub frames: u64,
    pub md5: [u8; 16],
    /// Interleaved whole samples.
    pub samples: Vec<i32>,
}

struct Reader<'a> {
    data: &'a [u8],
    bit: usize,
}
impl Reader<'_> {
    fn get(&mut self, bits: u32) -> Result<u64, String> {
        let mut v = 0u64;
        for _ in 0..bits {
            let byte = *self.data.get(self.bit / 8).ok_or("the file ends early")?;
            v = (v << 1) | ((byte >> (7 - self.bit % 8)) & 1) as u64;
            self.bit += 1;
        }
        Ok(v)
    }
    fn signed(&mut self, bits: u32) -> Result<i64, String> {
        let v = self.get(bits)? as i64;
        Ok(if v >> (bits - 1) != 0 { v - (1i64 << bits) } else { v })
    }
    fn unary(&mut self) -> Result<u64, String> {
        let mut n = 0;
        while self.get(1)? == 0 {
            n += 1;
        }
        Ok(n)
    }
}

fn crc8(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |mut crc, b| {
        crc ^= b;
        (0..8).for_each(|_| crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 });
        crc
    })
}
fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0u16, |mut crc, b| {
        crc ^= (*b as u16) << 8;
        (0..8).for_each(|_| crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x8005 } else { crc << 1 });
        crc
    })
}

fn subframe(r: &mut Reader, n: usize, bps: u32) -> Result<Vec<i64>, String> {
    if r.get(1)? != 0 {
        return Err("a subframe does not start with a zero".into());
    }
    let kind = r.get(6)?;
    if r.get(1)? != 0 {
        return Err("wasted bits are not expected".into());
    }
    match kind {
        0 => Ok(vec![r.signed(bps)?; n]),
        1 => (0..n).map(|_| r.signed(bps)).collect(),
        8..=12 => {
            let order = (kind - 8) as usize;
            let mut x: Vec<i64> = (0..order).map(|_| r.signed(bps)).collect::<Result<_, _>>()?;
            let method = r.get(2)?;
            if method > 1 {
                return Err("an unknown way of coding the errors".into());
            }
            let width = if method == 0 { 4 } else { 5 };
            let split = r.get(4)?;
            let parts = 1usize << split;
            for part in 0..parts {
                let k = r.get(width)? as u32;
                if k == (1 << width) - 1 {
                    return Err("escaped partitions are not expected".into());
                }
                let count = n / parts - if part == 0 { order } else { 0 };
                for _ in 0..count {
                    let u = (r.unary()? << k) | r.get(k)?;
                    let e = (u >> 1) as i64 ^ -((u & 1) as i64);
                    let i = x.len();
                    x.push(e + match order {
                        0 => 0,
                        1 => x[i - 1],
                        2 => 2 * x[i - 1] - x[i - 2],
                        3 => 3 * x[i - 1] - 3 * x[i - 2] + x[i - 3],
                        _ => 4 * x[i - 1] - 6 * x[i - 2] + 4 * x[i - 3] - x[i - 4],
                    });
                }
            }
            Ok(x)
        }
        other => Err(format!("subframe type {other} is not expected")),
    }
}

pub fn read(data: &[u8]) -> Result<Flac, String> {
    if data.get(..4) != Some(b"fLaC") {
        return Err("it does not start as FLAC".into());
    }
    let mut r = Reader { data, bit: 32 };
    let mut out = Flac { rate: 0, channels: 0, bps: 0, frames: 0, md5: [0; 16], samples: Vec::new() };
    loop {
        let last = r.get(1)? == 1;
        let kind = r.get(7)?;
        let len = r.get(24)? as usize;
        let next = r.bit + len * 8;
        if kind == 0 {
            let (min, max) = (r.get(16)?, r.get(16)?);
            if min != 4096 || max != 4096 {
                return Err(format!("block sizes {min} to {max}"));
            }
            r.get(48)?;
            out.rate = r.get(20)? as u32;
            out.channels = r.get(3)? as usize + 1;
            out.bps = r.get(5)? as u32 + 1;
            out.frames = r.get(36)?;
            for b in &mut out.md5 {
                *b = r.get(8)? as u8;
            }
        }
        r.bit = next;
        if last {
            break;
        }
    }
    let mut number = 0;
    while r.bit / 8 < data.len() {
        let start = r.bit / 8;
        if r.get(16)? != 0xFFF8 {
            return Err(format!("frame {number} does not start with the sync code"));
        }
        let (size, rate, layout, depth) = (r.get(4)?, r.get(4)?, r.get(4)?, r.get(3)?);
        r.get(1)?;
        // The frame's number, written as UTF-8 writes a character.
        let first = r.get(8)?;
        let extra = (first as u8).leading_ones().saturating_sub(1);
        let mut index = if extra == 0 { first } else { first & (0x3F >> extra) };
        for _ in 0..extra {
            index = (index << 6) | (r.get(8)? & 0x3F);
        }
        if index != number {
            return Err(format!("frame {number} says it is frame {index}"));
        }
        let n = match size {
            6 => r.get(8)? as usize + 1,
            7 => r.get(16)? as usize + 1,
            8..=15 => 256usize << (size - 8),
            _ => return Err("an unexpected block size".into()),
        };
        let says = [0, 88_200, 176_400, 192_000, 8000, 16_000, 22_050, 24_000, 32_000, 44_100, 48_000, 96_000].get(rate as usize).copied().ok_or("an unexpected rate code")?;
        if says != 0 && says != out.rate {
            return Err(format!("the frame says {says} Hz, the stream {}", out.rate));
        }
        if ![0, 0, 0, 0, 16, 0, 24, 0][depth as usize] == out.bps && depth != 0 {
            return Err("the frame's sample size differs from the stream's".into());
        }
        let head = &data[start..r.bit / 8];
        if crc8(head) as u64 != r.get(8)? {
            return Err(format!("frame {number}: the header's check sum is wrong"));
        }
        let widths: Vec<u32> = match layout {
            0..=7 => vec![out.bps; layout as usize + 1],
            8 => vec![out.bps, out.bps + 1],
            9 => vec![out.bps + 1, out.bps],
            10 => vec![out.bps, out.bps + 1],
            _ => return Err("an unexpected channel layout".into()),
        };
        if widths.len() != out.channels {
            return Err("the frame has another number of channels than the stream".into());
        }
        let mut chans = Vec::new();
        for w in &widths {
            chans.push(subframe(&mut r, n, *w)?);
        }
        r.bit = r.bit.div_ceil(8) * 8;
        let body = &data[start..r.bit / 8];
        if crc16(body) as u64 != r.get(16)? {
            return Err(format!("frame {number}: the check sum is wrong"));
        }
        for i in 0..n {
            let (a, b) = (chans[0][i], chans.get(1).map(|c| c[i]).unwrap_or(0));
            let pair = match layout {
                8 => (a, a - b),
                9 => (a + b, b),
                10 => {
                    let mid = (a << 1) | (b & 1);
                    ((mid + b) >> 1, (mid - b) >> 1)
                }
                _ => (a, b),
            };
            if out.channels == 2 {
                out.samples.extend([pair.0 as i32, pair.1 as i32]);
            } else {
                out.samples.extend(chans.iter().map(|c| c[i] as i32));
            }
        }
        number += 1;
    }
    if out.samples.len() as u64 != out.frames * out.channels as u64 {
        return Err(format!("{} samples read, the stream promised {} frames", out.samples.len(), out.frames));
    }
    Ok(out)
}
