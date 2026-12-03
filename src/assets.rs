//! Custom `victory://` asset protocol serving the launcher UI and artwork.
//!
//! Artwork in `photo to use/` is loaded from disk first so the user can swap
//! images live without recompiling, falling back to compile-time embedded bytes
//! so `victory-launcher.exe` also runs completely standalone.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use wry::http::{
    Request, Response, StatusCode,
    header::{CACHE_CONTROL, CONTENT_TYPE},
};

const EMBED_HTML: &[u8] = include_bytes!("../ui/index.html");
const EMBED_CSS: &[u8] = include_bytes!("../ui/styles.css");
const EMBED_JS: &[u8] = include_bytes!("../ui/app.js");
const EMBED_BG: &[u8] = include_bytes!("../photo to use/game-background.jpg");
const EMBED_ICON: &[u8] = include_bytes!("../photo to use/GTA-VI-ICON.webp");
pub const EMBED_BANNER: &[u8] = include_bytes!("../photo to use/intro-banner.jpg");
const EMBED_ART_01: &[u8] = include_bytes!("../assets/showcase/artwork-01.jpg");
const EMBED_ART_02: &[u8] = include_bytes!("../assets/showcase/artwork-02.jpg");
const EMBED_ART_03: &[u8] = include_bytes!("../assets/showcase/artwork-03.jpg");
const EMBED_ART_04: &[u8] = include_bytes!("../assets/showcase/artwork-04.jpg");
const EMBED_ART_05: &[u8] = include_bytes!("../assets/showcase/artwork-05.jpg");

#[derive(Clone)]
pub struct AssetRoots {
    pub launcher_root: PathBuf,
    pub dev_reload: bool,
}

impl AssetRoots {
    pub fn discover() -> Self {
        let launcher_root = find_launcher_root();
        let dev_reload = std::env::var_os("VICTORY_LAUNCHER_DEV").is_some_and(|v| v == "1");
        Self {
            launcher_root,
            dev_reload,
        }
    }

    pub fn photos_dir(&self) -> PathBuf {
        self.launcher_root.join("photo to use")
    }
}

pub fn find_launcher_root() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(4) {
            candidates.push(ancestor.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(3) {
            candidates.push(ancestor.to_path_buf());
        }
    }
    for dir in candidates {
        if dir.join("photo to use").is_dir() {
            return dir;
        }
        let nested = dir.join("launcher");
        if nested.join("photo to use").is_dir() {
            return nested;
        }
    }
    crate::bundle::runtime_dir()
}

pub fn handle_request(roots: &AssetRoots, request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let raw_path = request.uri().path();
    let path = raw_path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };

    let resolved: Option<(Cow<'static, [u8]>, &'static str)> = match path {
        "index.html" => Some((load_ui(roots, "index.html", EMBED_HTML), "text/html; charset=utf-8")),
        "styles.css" => Some((load_ui(roots, "styles.css", EMBED_CSS), "text/css; charset=utf-8")),
        "app.js" => Some((load_ui(roots, "app.js", EMBED_JS), "application/javascript; charset=utf-8")),
        "assets/game-background.jpg" => Some((
            load_photo(roots, "game-background.jpg", EMBED_BG),
            "image/jpeg",
        )),
        "assets/GTA-VI-ICON.webp" => Some((
            load_photo(roots, "GTA-VI-ICON.webp", EMBED_ICON),
            "image/webp",
        )),
        "assets/intro-banner.jpg" => Some((
            load_photo(roots, "intro-banner.jpg", EMBED_BANNER),
            "image/jpeg",
        )),
        "assets/showcase/artwork-01.jpg" => Some((Cow::Borrowed(EMBED_ART_01), "image/jpeg")),
        "assets/showcase/artwork-02.jpg" => Some((Cow::Borrowed(EMBED_ART_02), "image/jpeg")),
        "assets/showcase/artwork-03.jpg" => Some((Cow::Borrowed(EMBED_ART_03), "image/jpeg")),
        "assets/showcase/artwork-04.jpg" => Some((Cow::Borrowed(EMBED_ART_04), "image/jpeg")),
        "assets/showcase/artwork-05.jpg" => Some((Cow::Borrowed(EMBED_ART_05), "image/jpeg")),
        other if other.starts_with("assets/") => {
            let file_name = other.trim_start_matches("assets/");
            load_extra_photo(roots, file_name)
        }
        _ => None,
    };

    match resolved {
        Some((body, mime)) => Response::builder()
            .status(StatusCode::OK)
            .header(CONTENT_TYPE, mime)
            .header(CACHE_CONTROL, "no-store")
            .body(body)
            .expect("valid asset HTTP response"),
        None => Response::builder()
            .status(StatusCode::NOT_FOUND)
            .header(CONTENT_TYPE, "text/plain; charset=utf-8")
            .body(Cow::Borrowed(b"Not Found" as &[u8]))
            .expect("valid 404 HTTP response"),
    }
}

fn load_ui(roots: &AssetRoots, name: &str, embedded: &'static [u8]) -> Cow<'static, [u8]> {
    if roots.dev_reload {
        if let Ok(bytes) = std::fs::read(roots.launcher_root.join("ui").join(name)) {
            return Cow::Owned(bytes);
        }
    }
    Cow::Borrowed(embedded)
}

fn load_photo(roots: &AssetRoots, name: &str, embedded: &'static [u8]) -> Cow<'static, [u8]> {
    if let Ok(bytes) = std::fs::read(roots.photos_dir().join(name)) {
        return Cow::Owned(bytes);
    }
    Cow::Borrowed(embedded)
}

fn load_extra_photo(roots: &AssetRoots, file_name: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
    // Reject path traversal outside `photo to use/`.
    if file_name.contains("..") || file_name.contains('/') || file_name.contains('\\') {
        return None;
    }
    let full = roots.photos_dir().join(file_name);
    let bytes = std::fs::read(&full).ok()?;
    let mime = mime_for_path(&full)?;
    Some((Cow::Owned(bytes), mime))
}

fn mime_for_path(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" => Some("image/jpeg"),
        "png" => Some("image/png"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        _ => None,
    }
}
