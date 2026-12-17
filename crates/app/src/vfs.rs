//! Files, wherever the game runs. On the desktop this is the real filesystem. In a browser
//! (wasm) the painted art is fetched once at start ([`preload_art`]) and read from memory,
//! sound is fetched when first wanted, and saves and settings live in the page's localStorage.

use std::io;
use std::path::{Path, PathBuf};

/// Seconds since the Unix epoch, now. `std::time::SystemTime` panics in a browser.
pub fn unix_now() -> f64 {
    macroquad::miniquad::date::now()
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    pub fn read_to_string(path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }

    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)
    }

    /// Writes `bytes` to `path` only if no file is there yet.
    pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
        use std::io::Write;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::OpenOptions::new().write(true).create_new(true).open(path)?.write_all(bytes)
    }

    pub fn remove_file(path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    pub fn exists(path: &Path) -> bool {
        path.exists()
    }

    /// The files directly in `dir`, each with when it was last written (seconds since the
    /// epoch). A missing directory has none.
    pub fn list(dir: &Path) -> Vec<(PathBuf, f64)> {
        let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
        entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .map(|p| {
                let modified = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0.0, |d| d.as_secs_f64());
                (p, modified)
            })
            .collect()
    }

    pub async fn read_async(path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    // localStorage, through `web/realm_storage.js`.
    extern "C" {
        fn realm_store_len(key: *const u8, key_len: usize) -> i32;
        fn realm_store_get(key: *const u8, key_len: usize, out: *mut u8, out_len: usize);
        fn realm_store_set(key: *const u8, key_len: usize, value: *const u8, value_len: usize) -> i32;
        fn realm_store_remove(key: *const u8, key_len: usize);
        fn realm_store_keys_len() -> usize;
        fn realm_store_keys(out: *mut u8, out_len: usize);
    }

    thread_local! {
        /// Fetched art, by path.
        static FILES: RefCell<HashMap<PathBuf, Vec<u8>>> = RefCell::new(HashMap::new());
    }

    const FILE: &str = "realmforge:file:";
    const TIME: &str = "realmforge:time:";

    fn key(prefix: &str, path: &Path) -> String {
        format!("{prefix}{}", path.to_string_lossy())
    }

    fn get(key: &str) -> Option<Vec<u8>> {
        // SAFETY: the JS side reads `key_len` bytes from `key` and writes at most `out_len`.
        unsafe {
            let len = realm_store_len(key.as_ptr(), key.len());
            if len < 0 {
                return None;
            }
            let mut out = vec![0u8; len as usize];
            realm_store_get(key.as_ptr(), key.len(), out.as_mut_ptr(), out.len());
            Some(out)
        }
    }

    fn set(key: &str, value: &[u8]) -> io::Result<()> {
        // SAFETY: as in `get`.
        let ok = unsafe { realm_store_set(key.as_ptr(), key.len(), value.as_ptr(), value.len()) };
        if ok == 1 {
            Ok(())
        } else {
            Err(io::Error::other("the browser's storage is full or turned off"))
        }
    }

    fn keys() -> Vec<String> {
        // SAFETY: as in `get`.
        let text = unsafe {
            let len = realm_store_keys_len();
            let mut out = vec![0u8; len];
            realm_store_keys(out.as_mut_ptr(), out.len());
            out
        };
        String::from_utf8_lossy(&text).split('\n').filter(|k| !k.is_empty()).map(str::to_owned).collect()
    }

    pub fn put(path: PathBuf, bytes: Vec<u8>) {
        FILES.with(|f| f.borrow_mut().insert(path, bytes));
    }

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        if let Some(bytes) = FILES.with(|f| f.borrow().get(path).cloned()) {
            return Ok(bytes);
        }
        get(&key(FILE, path)).ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    }

    pub fn read_to_string(path: &Path) -> io::Result<String> {
        String::from_utf8(read(path)?).map_err(io::Error::other)
    }

    pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        set(&key(FILE, path), bytes)?;
        set(&key(TIME, path), super::unix_now().to_string().as_bytes())
    }

    pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
        if exists(path) {
            return Err(io::Error::from(io::ErrorKind::AlreadyExists));
        }
        write(path, bytes)
    }

    pub fn remove_file(path: &Path) -> io::Result<()> {
        // SAFETY: as in `get`.
        unsafe {
            let k = key(FILE, path);
            realm_store_remove(k.as_ptr(), k.len());
            let k = key(TIME, path);
            realm_store_remove(k.as_ptr(), k.len());
        }
        Ok(())
    }

    pub fn exists(path: &Path) -> bool {
        FILES.with(|f| f.borrow().contains_key(path)) || get(&key(FILE, path)).is_some()
    }

    pub fn list(dir: &Path) -> Vec<(PathBuf, f64)> {
        keys()
            .into_iter()
            .filter_map(|k| k.strip_prefix(FILE).map(PathBuf::from))
            .filter(|p| p.parent() == Some(dir))
            .map(|p| {
                let time = get(&key(TIME, &p))
                    .and_then(|t| String::from_utf8(t).ok())
                    .and_then(|t| t.parse().ok())
                    .unwrap_or(0.0);
                (p, time)
            })
            .collect()
    }

    pub async fn read_async(path: &Path) -> io::Result<Vec<u8>> {
        macroquad::file::load_file(&path.to_string_lossy())
            .await
            .map_err(|e| io::Error::other(e.to_string()))
    }
}

pub use imp::*;

/// In a browser, fetches every picture the art manifest at `root` lists, all at once, drawing
/// a progress bar meanwhile. On the desktop the art is read from disk as it is first drawn.
#[cfg(target_arch = "wasm32")]
pub async fn preload_art(root: &Path, manifest: &str) {
    use macroquad::prelude::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, Waker};

    let manifest_path = root.join(manifest);
    let Ok(text) = read_async(&manifest_path).await else { return };
    let files: Vec<PathBuf> = crate::art::manifest_files(&String::from_utf8_lossy(&text))
        .into_iter()
        .map(|f| root.join(f))
        .collect();
    imp::put(manifest_path, text);

    type Load = Pin<Box<dyn Future<Output = io::Result<Vec<u8>>>>>;
    let mut loads: Vec<Option<(PathBuf, Load)>> = files
        .into_iter()
        .map(|p| {
            let url = p.to_string_lossy().into_owned();
            let load: Load = Box::pin(async move {
                macroquad::file::load_file(&url).await.map_err(|e| io::Error::other(e.to_string()))
            });
            Some((p, load))
        })
        .collect();
    let total = loads.len().max(1);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        for slot in loads.iter_mut() {
            if let Some((path, load)) = slot {
                if let Poll::Ready(result) = load.as_mut().poll(&mut cx) {
                    match result {
                        Ok(bytes) => imp::put(path.clone(), bytes),
                        Err(e) => {
                            macroquad::logging::warn!("art: {}: {e}", path.display());
                        }
                    }
                    *slot = None;
                }
            }
        }
        let left = loads.iter().filter(|l| l.is_some()).count();
        if left == 0 {
            break;
        }
        let done = (total - left) as f32 / total as f32;
        clear_background(Color::from_rgba(18, 16, 14, 255));
        let (w, h) = (screen_width(), screen_height());
        let bar = vec2(w * 0.4, 10.0);
        let at = vec2((w - bar.x) / 2.0, h * 0.55);
        draw_text("Realmforge", w / 2.0 - 110.0, h * 0.45, 56.0, Color::from_rgba(226, 196, 140, 255));
        draw_rectangle(at.x, at.y, bar.x, bar.y, Color::from_rgba(60, 52, 44, 255));
        draw_rectangle(at.x, at.y, bar.x * done, bar.y, Color::from_rgba(226, 196, 140, 255));
        next_frame().await;
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn preload_art(_root: &Path, _manifest: &str) {}
