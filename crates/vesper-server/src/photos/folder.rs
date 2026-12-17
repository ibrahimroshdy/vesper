//! Photos from a folder (decision D42): every JPEG, PNG and WebP under it, in folders inside
//! folders, hidden files and folders left out, links to folders not followed. The hub only reads
//! it. Each picture's header is read once (and again when its size or time changes) for its
//! pixels, the way it is turned and the day it was taken; one over the pixel limit, or not a
//! picture inside, is counted as skipped.

use super::picture::{self, Probe, Refused};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The most pictures one folder may bring.
pub const FILES_MAX: usize = 100_000;
/// Folders inside folders, at most this deep.
const DEPTH_MAX: usize = 32;
/// The largest file read.
pub const FILE_MAX_BYTES: u64 = 64 * 1024 * 1024;
/// How much of a file a header is read from first.
const HEAD_BYTES: u64 = 64 * 1024;

/// One picture in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Its path under the folder, with `/` between parts.
    pub rel: String,
    pub taken: Option<String>,
    /// Changes when the file does (its size and time), so a changed file is prepared again.
    pub version: String,
}

pub struct Folder {
    root: PathBuf,
    /// What each file's header said, by path, with the size and time it was read at.
    seen: HashMap<PathBuf, (u64, SystemTime, Result<Probe, String>)>,
}

fn is_picture_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp"]
        .iter()
        .any(|e| lower.ends_with(e))
}

/// Read up to `n` bytes from the start of `path`.
fn head(path: &Path, n: u64) -> std::io::Result<Vec<u8>> {
    let mut out = Vec::new();
    std::fs::File::open(path)?.take(n).read_to_end(&mut out)?;
    Ok(out)
}

/// What a file is: its header first, more of it when the header runs past that, the whole file
/// for a WebP whose chunks are spread through it.
fn probe_file(path: &Path, size: u64) -> Result<Probe, String> {
    if size > FILE_MAX_BYTES {
        return Err(format!("a file over {} MB", FILE_MAX_BYTES / 1024 / 1024));
    }
    let mut n = HEAD_BYTES.min(size);
    loop {
        let bytes = head(path, n).map_err(|e| format!("cannot read it: {}", e.kind()))?;
        let whole = n >= size;
        match picture::probe(&bytes) {
            Ok(p) => return Ok(p),
            Err(Refused::Short) if !whole => {}
            Err(Refused::Unreadable(_))
                if !whole && picture::sniff(&bytes) == Some(picture::Format::WebP) => {}
            Err(e) => return Err(e.to_string()),
        }
        n = if n < 1024 * 1024 { 1024 * 1024 } else { size }.min(size);
    }
}

impl Folder {
    pub fn new(root: &str) -> Folder {
        Folder {
            root: PathBuf::from(root),
            seen: HashMap::new(),
        }
    }

    /// Every picture under the folder, by path, and how many were skipped. `Err` when the
    /// folder itself cannot be read (unmounted, gone): the last list is kept.
    pub fn list(&mut self) -> Result<(Vec<File>, u32), String> {
        let md = std::fs::metadata(&self.root)
            .map_err(|e| format!("cannot read the folder: {}", e.kind()))?;
        if !md.is_dir() {
            return Err("the folder is not a folder".into());
        }
        let mut found: Vec<(PathBuf, String, u64, SystemTime)> = Vec::new();
        let mut stack = vec![(self.root.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                if dir == self.root {
                    return Err("cannot read the folder".into());
                }
                continue;
            };
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(ft) = e.file_type() else { continue };
                let path = e.path();
                if ft.is_dir() {
                    if depth + 1 < DEPTH_MAX {
                        stack.push((path, depth + 1));
                    }
                    continue;
                }
                if !is_picture_name(&name) {
                    continue;
                }
                // A link to a file is read as the file; a link to a folder is not followed.
                let Ok(md) = std::fs::metadata(&path) else {
                    continue;
                };
                if !md.is_file() {
                    continue;
                }
                let Ok(rel) = path.strip_prefix(&self.root) else {
                    continue;
                };
                let rel = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                found.push((
                    path,
                    rel,
                    md.len(),
                    md.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                ));
                if found.len() >= FILES_MAX {
                    break;
                }
            }
            if found.len() >= FILES_MAX {
                break;
            }
        }
        found.sort_by(|a, b| a.1.cmp(&b.1));
        let mut files = Vec::with_capacity(found.len());
        let mut skipped = 0u32;
        let mut keep: HashMap<PathBuf, (u64, SystemTime, Result<Probe, String>)> =
            HashMap::with_capacity(found.len());
        for (path, rel, size, mtime) in found {
            let probe = match self.seen.remove(&path) {
                Some((s, t, p)) if s == size && t == mtime => p,
                _ => probe_file(&path, size),
            };
            match &probe {
                Ok(p) => files.push(File {
                    rel,
                    taken: p.exif.taken.clone(),
                    version: format!(
                        "{size}-{}",
                        mtime
                            .duration_since(SystemTime::UNIX_EPOCH)
                            .map(|d| d.as_nanos())
                            .unwrap_or(0)
                    ),
                }),
                Err(_) => skipped += 1,
            }
            keep.insert(path, (size, mtime, probe));
        }
        self.seen = keep;
        Ok((files, skipped))
    }

    /// The folder itself: reading a picture needs only this, never the listing's state, so a
    /// listing that is reading headers holds no picture up.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

/// Why a listed file was not read.
#[derive(Debug, PartialEq, Eq)]
pub enum Unread {
    /// Not one to show, whenever it is asked for.
    Bad(String),
    /// Only this file: deleted, or not ours to read.
    File(String),
    /// The whole folder: a share that dropped out, or the empty mount point it leaves.
    Folder(String),
}

/// The bytes of a listed file (`rel` from [`Folder::list`]) under `root`.
pub fn read(root: &Path, rel: &str) -> Result<Vec<u8>, Unread> {
    if rel
        .split('/')
        .any(|p| p == ".." || p.is_empty() || p.starts_with('.'))
    {
        return Err(Unread::Bad("not a listed file".into()));
    }
    let unread = |e: std::io::Error| {
        let there = std::fs::read_dir(root).is_ok_and(|mut d| matches!(d.next(), Some(Ok(_))));
        if there {
            Unread::File(format!("cannot read it: {}", e.kind()))
        } else {
            Unread::Folder(format!("the folder is not there: {}", e.kind()))
        }
    };
    let path = root.join(rel);
    let md = std::fs::metadata(&path).map_err(unread)?;
    if md.len() > FILE_MAX_BYTES {
        return Err(Unread::Bad("the file grew too big".into()));
    }
    std::fs::read(&path).map_err(unread)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photos::picture::tests::halves;

    pub(crate) fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vesper-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn every_picture_inside_is_listed_hidden_and_other_files_left_out() {
        let d = temp("list");
        let jpg = halves(32, 16, 6, Some("2024:05:12 13:45:00"));
        std::fs::create_dir_all(d.join("2024/May")).unwrap();
        std::fs::create_dir_all(d.join(".thumbs")).unwrap();
        std::fs::write(d.join("a.jpg"), &jpg).unwrap();
        std::fs::write(d.join("2024/May/b.JPEG"), &jpg).unwrap();
        std::fs::write(d.join(".hidden.jpg"), &jpg).unwrap();
        std::fs::write(d.join(".thumbs/c.jpg"), &jpg).unwrap();
        std::fs::write(d.join("notes.txt"), b"not a picture").unwrap();
        // Named like a picture, but not one inside.
        std::fs::write(d.join("broken.jpg"), b"not a picture either").unwrap();
        let mut f = Folder::new(d.to_str().unwrap());
        let (files, skipped) = f.list().unwrap();
        assert_eq!(
            files.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(),
            ["2024/May/b.JPEG", "a.jpg"]
        );
        assert_eq!(files[0].taken.as_deref(), Some("2024-05-12"));
        assert_eq!(skipped, 1);
        assert_eq!(read(f.root(), "a.jpg").unwrap(), jpg);
        assert!(read(&d, "../a.jpg").is_err() && read(&d, ".hidden.jpg").is_err());
        // A second listing reads no header again, and a changed file is read again.
        let before = files[1].version.clone();
        std::fs::write(d.join("a.jpg"), halves(48, 16, 1, None)).unwrap();
        let (files, _) = f.list().unwrap();
        assert_ne!(files[1].version, before);
        // The folder going away is an error; the caller keeps the last list.
        std::fs::remove_dir_all(&d).unwrap();
        assert!(f.list().is_err());
    }

    #[test]
    fn a_picture_over_the_pixel_limit_is_skipped_not_listed() {
        let d = temp("big");
        let mut j = halves(16, 16, 1, None);
        let sof = j.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
        j[sof + 5..sof + 7].copy_from_slice(&6000u16.to_be_bytes());
        j[sof + 7..sof + 9].copy_from_slice(&9000u16.to_be_bytes());
        std::fs::write(d.join("huge.jpg"), &j).unwrap();
        std::fs::write(d.join("fine.jpg"), halves(16, 16, 1, None)).unwrap();
        let (files, skipped) = Folder::new(d.to_str().unwrap()).list().unwrap();
        assert_eq!(files.len(), 1);
        assert_eq!(skipped, 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
