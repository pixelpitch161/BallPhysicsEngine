//! A take's other files: its head, each second's born grains' looks, and the restart points (a
//! body's [`SandState`], compressed). Each is written whole to a `.part` file and then renamed.

use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};

use crate::body::SandState;

const HEAD_MAGIC: &[u8; 8] = b"BPESTAK1";
const LOOKS_MAGIC: &[u8; 8] = b"BPESLOK1";
const POINT_MAGIC: &[u8; 8] = b"BPESPNT1";

/// How a grain looks (kept once, the second it is born).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrainLook {
    pub size: f32,
    pub kind: u8,
    pub shape: u8,
    pub level: u16,
}

/// What a take's head says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TakeHead {
    pub format: u32,
    pub print: u64,
    /// Moments kept (frames 0 to `frames - 1`).
    pub frames: u32,
    /// Quanta a pixel of the grains' places.
    pub per_px: f32,
    pub bytes: u64,
}

fn write_whole(path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let part = path.with_file_name(name);
    std::fs::write(&part, bytes).with_context(|| format!("couldn't write {}", part.display()))?;
    std::fs::rename(&part, path)?;
    Ok(())
}

pub fn head_path(dir: &Path) -> PathBuf {
    dir.join("take.bin")
}

pub fn looks_path(dir: &Path, second: u32) -> PathBuf {
    dir.join(format!("looks-{second:06}.bin"))
}

pub fn point_path(dir: &Path, frame: u32) -> PathBuf {
    dir.join(format!("point-{frame:06}.bin"))
}

pub fn write_head(dir: &Path, head: &TakeHead) -> anyhow::Result<()> {
    let mut b = HEAD_MAGIC.to_vec();
    b.extend_from_slice(&head.format.to_le_bytes());
    b.extend_from_slice(&head.print.to_le_bytes());
    b.extend_from_slice(&head.frames.to_le_bytes());
    b.extend_from_slice(&head.per_px.to_le_bytes());
    b.extend_from_slice(&head.bytes.to_le_bytes());
    write_whole(&head_path(dir), &b)
}

pub fn read_head(dir: &Path) -> anyhow::Result<TakeHead> {
    let path = head_path(dir);
    let b = std::fs::read(&path).with_context(|| format!("no {}", path.display()))?;
    ensure!(b.len() == 36 && b.starts_with(HEAD_MAGIC), "{} isn't a sand take's head", path.display());
    let u = |k: usize| u32::from_le_bytes(b[k..k + 4].try_into().expect("four bytes"));
    let w = |k: usize| u64::from_le_bytes(b[k..k + 8].try_into().expect("eight bytes"));
    Ok(TakeHead { format: u(8), print: w(12), frames: u(20), per_px: f32::from_bits(u(24)), bytes: w(28) })
}

/// Writes the looks of the grains born in `second` (serials `first` on); returns the bytes.
pub fn write_looks(dir: &Path, second: u32, first: u32, looks: &[GrainLook]) -> anyhow::Result<u64> {
    let mut raw = Vec::with_capacity(8 + looks.len() * 8);
    raw.extend_from_slice(&first.to_le_bytes());
    raw.extend_from_slice(&(looks.len() as u32).to_le_bytes());
    for l in looks {
        raw.extend_from_slice(&l.size.to_le_bytes());
        raw.push(l.kind);
        raw.push(l.shape);
        raw.extend_from_slice(&l.level.to_le_bytes());
    }
    let mut b = LOOKS_MAGIC.to_vec();
    b.extend_from_slice(&lz4_flex::compress_prepend_size(&raw));
    write_whole(&looks_path(dir, second), &b)?;
    Ok(b.len() as u64)
}

/// The looks of the grains born in `second`: the first serial and the looks.
pub fn read_looks(dir: &Path, second: u32) -> anyhow::Result<(u32, Vec<GrainLook>)> {
    let path = looks_path(dir, second);
    let b = std::fs::read(&path).with_context(|| format!("no {}", path.display()))?;
    ensure!(b.starts_with(LOOKS_MAGIC) && b.len() >= 12, "{} isn't a looks file", path.display());
    let size = u32::from_le_bytes(b[8..12].try_into().expect("four bytes"));
    ensure!(size <= 8 + 8 * (1 << 26), "{} is broken", path.display());
    let raw = lz4_flex::decompress_size_prepended(&b[8..]).context("a looks file is broken")?;
    ensure!(raw.len() >= 8, "{} is broken", path.display());
    let first = u32::from_le_bytes(raw[0..4].try_into().expect("four bytes"));
    let n = u32::from_le_bytes(raw[4..8].try_into().expect("four bytes")) as usize;
    ensure!(raw.len() == 8 + 8 * n, "{} is broken", path.display());
    let looks = raw[8..]
        .chunks_exact(8)
        .map(|c| GrainLook {
            size: f32::from_le_bytes(c[0..4].try_into().expect("four bytes")),
            kind: c[4],
            shape: c[5],
            level: u16::from_le_bytes([c[6], c[7]]),
        })
        .collect();
    Ok((first, looks))
}

/// Writes `state` as the restart point at frame `frame`; returns its bytes.
pub fn write_point(dir: &Path, frame: u32, state: &SandState) -> anyhow::Result<u64> {
    let mut b = POINT_MAGIC.to_vec();
    b.extend_from_slice(&lz4_flex::compress_prepend_size(&state.to_bytes()));
    write_whole(&point_path(dir, frame), &b)?;
    Ok(b.len() as u64)
}

pub fn read_point(dir: &Path, frame: u32) -> anyhow::Result<SandState> {
    let path = point_path(dir, frame);
    let b = std::fs::read(&path).with_context(|| format!("no {}", path.display()))?;
    ensure!(b.starts_with(POINT_MAGIC) && b.len() >= 12, "{} isn't a restart point", path.display());
    let size = u32::from_le_bytes(b[8..12].try_into().expect("four bytes"));
    ensure!(u64::from(size) <= super::codec::unpacks_to_at_most(b.len() - 8), "{} is broken", path.display());
    let raw = lz4_flex::decompress_size_prepended(&b[8..]).context("the restart point is broken")?;
    SandState::from_bytes(&raw)
}
