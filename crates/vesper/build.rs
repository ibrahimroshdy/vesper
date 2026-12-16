//! Embeds the panel (`web/dist`, built by `npm run build` in `web/`) and the documentation
//! (`docs-site/dist`, built by `npm run build` in `docs-site/`) into the binary.
//!
//! Writes `$OUT_DIR/panel.rs` (`PANEL`) and `$OUT_DIR/docs.rs` (`DOCS`): each a table of (path,
//! content type, bytes) with every file under its `dist`, paths relative to it with `/`
//! separators, sorted. A missing `dist` gives an empty table, and the hub answers that part with
//! a one-line page saying it was not built.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=build.rs");
    embed(
        &manifest.join("../../web/dist"),
        "../../web/dist",
        "PANEL",
        "The panel's files, from `web/dist` at build time",
        &out.join("panel.rs"),
    );
    embed(
        &manifest.join("../../docs-site/dist"),
        "../../docs-site/dist",
        "DOCS",
        "The documentation's files, from `docs-site/dist` at build time",
        &out.join("docs.rs"),
    );
}

/// Write `dest`: `pub static NAME`, every file under `dist`.
fn embed(dist: &Path, watch: &str, name: &str, doc: &str, dest: &Path) {
    // A missing path counts as changed, so a binary built before the site picks it up on the
    // next build.
    println!("cargo:rerun-if-changed={watch}");
    let mut files = Vec::new();
    if dist.is_dir() {
        walk(dist, dist, &mut files);
    }
    files.sort();

    let mut out = format!(
        "/// {doc}: (path, content type, bytes).\n\
         pub static {name}: &[(&str, &str, &[u8])] = &[\n"
    );
    for (rel, abs) in &files {
        let abs = abs.canonicalize().unwrap_or_else(|_| abs.clone());
        writeln!(
            out,
            "    ({rel:?}, {:?}, include_bytes!({:?})),",
            content_type(rel),
            abs.display().to_string()
        )
        .unwrap();
    }
    out.push_str("];\n");
    std::fs::write(dest, out).unwrap();
}

/// Every file under `dir`, as (path relative to `root` with `/`, absolute path).
fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk(root, &p, out);
        } else if p.is_file() {
            let rel = p
                .strip_prefix(root)
                .unwrap()
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            out.push((rel, p));
        }
    }
}

fn content_type(path: &str) -> &'static str {
    let ext = path.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext.to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}
