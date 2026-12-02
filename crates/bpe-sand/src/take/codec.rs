//! A moment's bytes: the grains it keeps, by serial, delta-coded and compressed.
//!
//! Before compressing: the frame, whether it is a key moment, the serials so far, then each kept
//! grain as the gap from the last serial (times two, plus one when the grain has gone) and, unless
//! gone, its quantized x, y and angle as zigzag numbers: in a key moment x and y from the grain
//! listed before it and the angle whole, in a change moment all three from the grain's last kept
//! pose (nothing for a grain born since). A key moment lists every living grain, so a take can be
//! read from any second's start.

use super::moved::Kept;

/// A grain's last kept quantized pose (x, y, angle), or none.
pub type Kept3 = Option<[i32; 3]>;

fn put(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn zig(v: i32) -> u64 {
    u64::from(((v << 1) ^ (v >> 31)) as u32)
}

fn unzig(v: u64) -> i32 {
    let v = v as u32;
    ((v >> 1) as i32) ^ -((v & 1) as i32)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn get(&mut self) -> anyhow::Result<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = *self.bytes.get(self.at).ok_or_else(|| anyhow::anyhow!("a moment ends early"))?;
            self.at += 1;
            v |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        anyhow::bail!("a moment is broken")
    }
}

/// The angle's quantum's difference the short way round (16 bits).
fn turn(a: i32, b: i32) -> i32 {
    i32::from((a - b) as i16)
}

/// Encodes a moment's kept grains (in serial order) and brings `last` (each serial's last kept
/// pose) up to it.
pub fn encode(frame: u32, key: bool, count: u32, kept: &[Kept], last: &mut Vec<Kept3>) -> Vec<u8> {
    if last.len() < count as usize {
        last.resize(count as usize, None);
    }
    let mut raw = Vec::with_capacity(16 + kept.len() * 5);
    put(&mut raw, u64::from(frame));
    raw.push(u8::from(key));
    put(&mut raw, u64::from(count));
    put(&mut raw, kept.len() as u64);
    let mut serial: i64 = -1;
    let mut before = [0i32; 2];
    for k in kept {
        let s = i64::from(k[0]);
        let gone = k[3] >> 16 & 1 == 1;
        put(&mut raw, ((s - serial - 1) as u64) << 1 | u64::from(gone));
        serial = s;
        let slot = &mut last[s as usize];
        if gone {
            *slot = None;
            continue;
        }
        let q = [k[1] as i32, k[2] as i32, i32::from(k[3] as u16)];
        let base = if key { [before[0], before[1], 0] } else { slot.unwrap_or([0, 0, 0]) };
        put(&mut raw, zig(q[0].wrapping_sub(base[0])));
        put(&mut raw, zig(q[1].wrapping_sub(base[1])));
        put(&mut raw, zig(if key { turn(q[2], 0) } else { turn(q[2], base[2]) }));
        before = [q[0], q[1]];
        *slot = Some(q);
    }
    lz4_flex::compress_prepend_size(&raw)
}

/// What a moment's head says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    pub frame: u32,
    pub key: bool,
    pub count: u32,
}

/// The most serials a moment may say (a garbled count is refused).
const MOST: u64 = crate::numbers::MOST_GRAINS as u64;

/// The most bytes `packed` bytes of LZ4 can unpack to (a garbled size is refused before it is made).
pub(crate) fn unpacks_to_at_most(packed: usize) -> u64 {
    packed as u64 * 255 + 64
}

/// Decodes a moment into `last` (a key moment first forgets every grain).
pub fn decode(bytes: &[u8], last: &mut Vec<Kept3>) -> anyhow::Result<Head> {
    let size = bytes.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    anyhow::ensure!(
        size.is_some_and(|s| u64::from(s) <= (MOST * 20).min(unpacks_to_at_most(bytes.len()))),
        "a moment is broken"
    );
    let raw = lz4_flex::decompress_size_prepended(bytes)?;
    let mut r = Reader { bytes: &raw, at: 0 };
    let frame = r.get()? as u32;
    let key = *r.bytes.get(r.at).ok_or_else(|| anyhow::anyhow!("a moment ends early"))? != 0;
    r.at += 1;
    let count = r.get()?;
    let n = r.get()?;
    anyhow::ensure!(count <= MOST && n <= count, "a moment is broken");
    if key {
        last.clear();
    }
    last.resize(count as usize, None);
    let mut serial: i64 = -1;
    let mut before = [0i32; 2];
    for _ in 0..n {
        let v = r.get()?;
        // (Each serial after the last: a step past the count is refused before it is added.)
        anyhow::ensure!(v >> 1 < (count as i64 - serial - 1) as u64, "a moment lists a serial past its count");
        serial += 1 + (v >> 1) as i64;
        let s = serial;
        let slot = &mut last[s as usize];
        if v & 1 == 1 {
            *slot = None;
            continue;
        }
        let (dx, dy, da) = (unzig(r.get()?), unzig(r.get()?), unzig(r.get()?));
        let base = if key { [before[0], before[1], 0] } else { slot.unwrap_or([0, 0, 0]) };
        let q = [base[0].wrapping_add(dx), base[1].wrapping_add(dy), base[2].wrapping_add(da) & 0xffff];
        before = [q[0], q[1]];
        *slot = Some(q);
    }
    Ok(Head { frame, key, count: count as u32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moments_come_back_as_they_were_kept() {
        let mut w = Vec::new();
        let key: Vec<Kept> = vec![[0, 10, (-20i32) as u32, 65_000], [3, 400, 900, 7], [4, 1, 2, 3]];
        let a = encode(60, true, 5, &key, &mut w);
        let change: Vec<Kept> = vec![[1, 5, 5, 5], [3, 401, 899, 65_535], [4, 0, 0, 1 << 16]];
        let b = encode(61, false, 6, &change, &mut w);
        let mut r = Vec::new();
        assert_eq!(decode(&a, &mut r).unwrap(), Head { frame: 60, key: true, count: 5 });
        assert_eq!(decode(&b, &mut r).unwrap(), Head { frame: 61, key: false, count: 6 });
        assert_eq!(r, w);
        assert_eq!(r[0], Some([10, -20, 65_000]));
        assert_eq!(r[1], Some([5, 5, 5]));
        assert_eq!(r[3], Some([401, 899, 65_535]));
        assert_eq!(r[4], None);
        assert_eq!(r[5], None);
        assert!(decode(&b[..b.len() - 3], &mut r).is_err());
    }

    /// A broken moment is refused, never a panic: every byte flipped, every length cut short, and
    /// steps and turns at the ends of their numbers.
    #[test]
    fn a_broken_moment_is_refused_never_a_panic() {
        let mut kept = Vec::new();
        let key: Vec<Kept> = vec![[0, 10, (-20i32) as u32, 65_000], [3, 400, 900, 7], [4, 1, 2, 3]];
        let a = encode(60, true, 5, &key, &mut kept);
        let mut after = kept.clone();
        let b = encode(61, false, 5, &[[3, 401, 899, 9]], &mut after);
        for bytes in [&a, &b] {
            for cut in 0..bytes.len() {
                assert!(decode(&bytes[..cut], &mut kept.clone()).is_err());
            }
            for at in 0..bytes.len() {
                for flip in [0x01u8, 0x10, 0x80, 0xff] {
                    let mut x = bytes.clone();
                    x[at] ^= flip;
                    let _ = decode(&x, &mut kept.clone());
                }
            }
        }
        // A moment written by hand: its frame, whether it is a key, then its numbers.
        let raw = |frame: u64, key: bool, numbers: &[u64]| {
            let mut r = Vec::new();
            put(&mut r, frame);
            r.push(u8::from(key));
            for v in numbers {
                put(&mut r, *v);
            }
            lz4_flex::compress_prepend_size(&r)
        };
        // (count 5, 2 grains: serial 0 moved by nothing, then a step past any count)
        assert!(decode(&raw(2, false, &[5, 2, 0, 0, 0, 0, u64::MAX - 1]), &mut kept.clone()).is_err());
        // (count 5, 1 grain: serial 3 turned as far as a number goes)
        let turned = decode(&raw(2, false, &[5, 1, 3 << 1, 0, 0, zig(i32::MAX)]), &mut kept.clone());
        assert!(turned.is_ok());
        // A size its bytes could never hold.
        let mut big = a.clone();
        big[..4].copy_from_slice(&(200u32 << 20).to_le_bytes());
        assert!(decode(&big, &mut kept.clone()).is_err());
    }
}
