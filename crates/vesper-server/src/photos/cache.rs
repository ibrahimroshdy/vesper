//! The prepared pictures on disk (decision D47): one JPEG a photo and screen size, under
//! `DATA_DIR/photos/cache`, at most `cacheMb` of them. The least recently shown go first. The
//! cache is only a cache: deleting the folder costs nothing but preparing again.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

/// Safe to share. Its lock covers the bookkeeping and the renames and removals that go with
/// it (so a picture written again is never removed by an eviction racing it), never the reading
/// or writing of a picture; how much it holds is read without it (each screen's poll reads it).
/// Every call that touches the disk runs on a blocking thread.
pub struct DiskCache {
    dir: PathBuf,
    cap: u64,
    used: AtomicU64,
    index: Mutex<Index>,
    /// Numbers the half-written files, so two writes of one picture never share one.
    writes: AtomicU64,
}

#[derive(Default)]
struct Index {
    /// File name: (bytes, last use; higher is more recent).
    entries: HashMap<String, (u64, u64)>,
    tick: u64,
    used: u64,
}

fn ok_name(name: &str) -> bool {
    name.len() <= 80
        && name.ends_with(".jpg")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

impl Index {
    fn drop_entry(&mut self, name: &str) {
        if let Some((size, _)) = self.entries.remove(name) {
            self.used -= size;
        }
    }

    /// Take the least recently used out until the cache fits `cap` (never `keep`): the names
    /// whose files are to be removed.
    fn evict(&mut self, cap: u64, keep: Option<&str>) -> Vec<String> {
        let mut gone = Vec::new();
        while self.used > cap {
            let Some(oldest) = self
                .entries
                .iter()
                .filter(|(n, _)| Some(n.as_str()) != keep)
                .min_by_key(|(_, (_, t))| *t)
                .map(|(n, _)| n.clone())
            else {
                break;
            };
            self.drop_entry(&oldest);
            gone.push(oldest);
        }
        gone
    }
}

impl DiskCache {
    /// Open (or make) the cache folder and take stock of what is there, oldest use first by the
    /// files' times; anything over `cap` is removed at once.
    pub fn open(dir: &Path, cap: u64) -> std::io::Result<DiskCache> {
        std::fs::create_dir_all(dir)?;
        let mut found: Vec<(String, u64, SystemTime)> = Vec::new();
        for e in std::fs::read_dir(dir)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            let md = e.metadata()?;
            if !md.is_file() {
                continue;
            }
            if !ok_name(&name) {
                // A half-written file from a stop mid-write.
                if name.ends_with(".tmp") {
                    let _ = std::fs::remove_file(e.path());
                }
                continue;
            }
            found.push((
                name,
                md.len(),
                md.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            ));
        }
        found.sort_by_key(|(_, _, t)| *t);
        let mut ix = Index::default();
        for (name, size, _) in found {
            ix.tick += 1;
            ix.used += size;
            let t = ix.tick;
            ix.entries.insert(name, (size, t));
        }
        for name in ix.evict(cap, None) {
            let _ = std::fs::remove_file(dir.join(name));
        }
        Ok(DiskCache {
            dir: dir.to_path_buf(),
            cap,
            used: AtomicU64::new(ix.used),
            index: Mutex::new(ix),
            writes: AtomicU64::new(0),
        })
    }

    fn index(&self) -> std::sync::MutexGuard<'_, Index> {
        self.index.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Bytes kept now.
    pub fn used(&self) -> u64 {
        self.used.load(Ordering::Relaxed)
    }

    pub fn cap(&self) -> u64 {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.index().entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The picture, if kept; marks it just used.
    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        if !ok_name(name) || !self.index().entries.contains_key(name) {
            return None;
        }
        let path = self.dir.join(name);
        match std::fs::read(&path) {
            Ok(b) => {
                {
                    let mut ix = self.index();
                    ix.tick += 1;
                    let t = ix.tick;
                    if let Some(e) = ix.entries.get_mut(name) {
                        e.1 = t;
                    }
                }
                // Its time on disk too, so the order survives a restart.
                if let Ok(f) = std::fs::File::options().write(true).open(&path) {
                    let _ = f.set_modified(SystemTime::now());
                }
                Some(b)
            }
            Err(_) => {
                // Gone from under it (removed by hand, or evicted just now): prepared again on
                // the next ask. Unless it was written again meanwhile.
                let mut ix = self.index();
                if !path.exists() {
                    ix.drop_entry(name);
                    self.used.store(ix.used, Ordering::Relaxed);
                }
                None
            }
        }
    }

    /// Keep `bytes` as `name` (written whole, then renamed into place), then remove the least
    /// recently used until the cache fits its cap again. A picture bigger than the whole cap is
    /// not kept.
    pub fn put(&self, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        if !ok_name(name) || bytes.len() as u64 > self.cap {
            return Ok(());
        }
        let n = self.writes.fetch_add(1, Ordering::Relaxed);
        let tmp = self.dir.join(format!("{name}.{n}.tmp"));
        if let Err(e) = std::fs::write(&tmp, bytes) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        let mut ix = self.index();
        if let Err(e) = std::fs::rename(&tmp, self.dir.join(name)) {
            drop(ix);
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        ix.drop_entry(name);
        ix.tick += 1;
        ix.used += bytes.len() as u64;
        let t = ix.tick;
        ix.entries.insert(name.to_owned(), (bytes.len() as u64, t));
        for g in ix.evict(self.cap, Some(name)) {
            let _ = std::fs::remove_file(self.dir.join(g));
        }
        self.used.store(ix.used, Ordering::Relaxed);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("vesper-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_cache_keeps_to_its_cap_dropping_the_least_recently_used() {
        let d = dir("lru");
        let c = DiskCache::open(&d, 300).unwrap();
        c.put("a.jpg", &[1; 100]).unwrap();
        c.put("b.jpg", &[2; 100]).unwrap();
        c.put("c.jpg", &[3; 100]).unwrap();
        assert_eq!(c.used(), 300);
        // `a` is shown again, so `b` is now the least recently used.
        assert_eq!(c.get("a.jpg").unwrap(), vec![1; 100]);
        c.put("d.jpg", &[4; 100]).unwrap();
        assert_eq!(c.used(), 300);
        assert!(c.get("b.jpg").is_none(), "b went");
        assert!(!d.join("b.jpg").exists(), "and its file");
        assert!(c.get("a.jpg").is_some() && c.get("c.jpg").is_some() && c.get("d.jpg").is_some());
        // Too big for the cap: not kept, nothing thrown out for it.
        c.put("huge.jpg", &[9; 400]).unwrap();
        assert!(c.get("huge.jpg").is_none());
        assert_eq!(c.len(), 3);
        // A restart finds what is there.
        drop(c);
        let again = DiskCache::open(&d, 300).unwrap();
        assert_eq!(again.used(), 300);
        assert!(again.get("d.jpg").is_some());
        // A smaller cap trims at once.
        drop(again);
        let small = DiskCache::open(&d, 150).unwrap();
        assert!(small.used() <= 150);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn screens_share_the_cache_and_what_it_holds_is_read_without_waiting_on_its_files() {
        let d = dir("shared");
        let c = std::sync::Arc::new(DiskCache::open(&d, 2000).unwrap());
        let threads: Vec<_> = (0..8u8)
            .map(|t| {
                let c = c.clone();
                std::thread::spawn(move || {
                    for i in 0..40u8 {
                        let name = format!("{t}-{}.jpg", i % 12);
                        c.put(&name, &[t; 100]).unwrap();
                        let _ = c.used();
                        if let Some(b) = c.get(&name) {
                            assert_eq!(b, vec![t; 100]);
                        }
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        // What it says it holds is what is on disk, within the cap, with no half-written file
        // left.
        let on_disk: u64 = std::fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap())
            .inspect(|e| assert!(!e.file_name().to_string_lossy().ends_with(".tmp")))
            .map(|e| e.metadata().unwrap().len())
            .sum();
        assert!(c.used() <= 2000, "{}", c.used());
        assert_eq!(c.used(), on_disk);
        assert_eq!(c.used(), c.len() as u64 * 100);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn names_are_ours_only() {
        let d = dir("names");
        let c = DiskCache::open(&d, 1000).unwrap();
        c.put("../escape.jpg", &[1; 10]).unwrap();
        c.put("x.png", &[1; 10]).unwrap();
        assert_eq!(c.len(), 0);
        assert!(c.is_empty());
        assert!(c.get("../escape.jpg").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
