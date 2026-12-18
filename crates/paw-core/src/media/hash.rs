//! Content hashes of files: BLAKE3, the name of a source (see
//! `bench/media.md` for why this hash and the numbers behind the limits).
//!
//! Two ways to make the same hash: [`file`] for a file on disk (a big file
//! is memory-mapped and hashed on all cores, a window at a time), and
//! [`Incremental`] for bytes that pass by while something else reads or
//! writes them (an import that decodes, a recording that writes). The
//! tests have `bytes` for bytes in memory.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]

use std::fs::File;
use std::io::{self, Write};
use std::path::Path;

pub(crate) use blake3::Hash;

use crate::model::SourceHash;

/// From this size a file is memory-mapped and hashed on the rayon pool.
/// Under it, one thread reads as fast as the disk and the page cache give
/// (a 53 MB file was no faster on 8 threads: bench/media.md).
pub(crate) const PARALLEL_MIN: u64 = 64 << 20;

/// The bytes of a mapped file that are hashed before their pages are
/// given back: the map of a long recording is never resident whole.
const WINDOW: usize = 64 << 20;

/// The hash of the bytes of the file at `path`.
pub fn file(path: &Path) -> io::Result<Hash> {
    file_from(path, PARALLEL_MIN)
}

/// The name of the source in the file at `path`: the hash of its bytes.
pub(crate) fn source(path: &Path) -> io::Result<SourceHash> {
    file(path).map(SourceHash::from)
}

/// As [`file`], with the size from which the file is hashed on all cores.
fn file_from(path: &Path, parallel_min: u64) -> io::Result<Hash> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut hasher = blake3::Hasher::new();
    if size >= parallel_min && size > 0 {
        hash_mapped(&mut hasher, &file, WINDOW)?;
    } else {
        hasher.update_reader(file)?;
    }
    Ok(hasher.finalize())
}

/// Hash `file` through a memory map on the rayon pool, `window` bytes at a
/// time, and give back the pages of each window once it is hashed.
fn hash_mapped(hasher: &mut blake3::Hasher, file: &File, window: usize) -> io::Result<()> {
    // SAFETY: the map is read-only, and a file that changes while it is hashed gives a wrong hash, as a read does.
    let map = unsafe { memmap2::Mmap::map(file)? };
    for start in (0..map.len()).step_by(window) {
        let end = (start + window).min(map.len());
        hasher.update_rayon(&map[start..end]);
        // SAFETY: nothing of the map is borrowed past this window, and a page given back reads the file again.
        let _ = unsafe { map.unchecked_advise_range(memmap2::UncheckedAdvice::DontNeed, start, end - start) };
    }
    Ok(())
}

/// The hash of `data`.
pub(crate) fn bytes(data: &[u8]) -> Hash {
    blake3::hash(data)
}

/// A hash made as the bytes arrive, in pieces of any size. It gives the
/// hash that [`file`] gives for the same bytes.
#[derive(Clone, Default)]
pub(crate) struct Incremental {
    hasher: blake3::Hasher,
}

impl Incremental {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn update(&mut self, data: &[u8]) {
        self.hasher.update(data);
    }

    /// The hash of the bytes so far. More bytes can follow.
    pub(crate) fn finish(&self) -> Hash {
        self.hasher.finalize()
    }
}

/// Bytes written through it go on to `inner` and into the hash.
pub(crate) struct Hashing<W> {
    inner: W,
    hash: Incremental,
}

impl<W: Write> Hashing<W> {
    pub(crate) fn new(inner: W) -> Self {
        Self { inner, hash: Incremental::new() }
    }

    pub(crate) fn finish(self) -> (W, Hash) {
        let hash = self.hash.finish();
        (self.inner, hash)
    }
}

impl<W: Write> Write for Hashing<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incremental_hash_equals_the_whole_file_hash() {
        // The pieces have odd sizes that cross BLAKE3's chunk and block edges.
        let data: Vec<u8> = (0..1_234_567usize)
            .map(|i| (i * 31 % 251) as u8)
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.bin");
        std::fs::write(&path, &data).unwrap();
        let mut hash = Incremental::new();
        for piece in data.chunks(1000 + 7) {
            hash.update(piece);
        }
        // Both ways of reading a file: one thread, and mmap on the rayon pool.
        assert_eq!(hash.finish(), file(&path).unwrap());
        assert_eq!(hash.finish(), file_from(&path, 0).unwrap());
    }

    /// The most resident memory of the process since the last reset, in MB.
    #[cfg(target_os = "linux")]
    fn resident_peak_mb() -> usize {
        let status = std::fs::read_to_string("/proc/self/status").unwrap();
        let line = status.lines().find(|l| l.starts_with("VmHWM:")).expect("VmHWM in the status");
        line.split_whitespace().nth(1).unwrap().parse::<usize>().unwrap() / 1024
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_big_file_is_hashed_with_one_window_of_it_resident() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("big.bin");
        let data: Vec<u8> = (0..32usize << 20).map(|i| (i * 31 % 251) as u8).collect();
        std::fs::write(&path, &data).unwrap();
        let whole = bytes(&data);
        drop(data);
        std::fs::write("/proc/self/clear_refs", "5").unwrap();
        let before = resident_peak_mb();
        let mut hasher = blake3::Hasher::new();
        hash_mapped(&mut hasher, &File::open(&path).unwrap(), 1 << 20).unwrap();
        let peak = resident_peak_mb();
        assert_eq!(hasher.finalize(), whole);
        assert!(peak < before + 16, "a 32 MB file in windows of 1 MB: {before} MB, then a peak of {peak} MB");
    }
}
