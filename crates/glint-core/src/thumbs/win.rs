//! The calls into Windows behind thumbnails: the workers' COM apartments, the thumbnail cache, thumbnail handlers and
//! Windows' PDF renderer.

use super::{Outcome, Pixels, from_smaller_size, own, straighten_alpha};
use glint_model::num::{nearest_f32, saturating_u32};
use glint_model::paths::into_text;
use glint_win::CallError;
use glint_win::icon::{Icon, SystemIconId, system_icon_bucket};
use glint_win::pdf::PageRenderer;
use glint_win::shell::{PictureKind, ShellItem, ThumbnailCache, associations};
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ffi::OsStr;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use windows::Win32::Foundation::{E_FAIL, STG_E_FILENOTFOUND};
use windows::Win32::System::Registry::KEY_QUERY_VALUE;
use windows::Win32::UI::Shell::{WTS_E_EXTRACTIONPENDING, WTS_E_EXTRACTIONTIMEDOUT, WTS_E_SURROGATEUNAVAILABLE};
use windows::core::{HRESULT, HSTRING};
use windows_registry::{CURRENT_USER, Type};

/// `E_PENDING`, which the `windows` crate has only among the URL moniker API's (`Win32_System_Com_Urlmon`), which
/// Glint has no other use for.
const E_PENDING: HRESULT = HRESULT(0x8000_000A_u32.cast_signed());
/// Not in the thumbnail cache (`STG_E_FILENOTFOUND`), or being made elsewhere (`WTS_E_EXTRACTIONPENDING`,
/// `E_PENDING`).
const NOT_CACHED: [HRESULT; 3] = [STG_E_FILENOTFOUND, WTS_E_EXTRACTIONPENDING, E_PENDING];
/// Worth trying again later: the handler timed out (`WTS_E_EXTRACTIONTIMEDOUT`) or its surrogate
/// process wasn't there (`WTS_E_SURROGATEUNAVAILABLE`).
const TRANSIENT: [HRESULT; 2] = [WTS_E_EXTRACTIONTIMEDOUT, WTS_E_SURROGATEUNAVAILABLE];
/// `IThumbnailProvider`, the key a file type's thumbnail handler is registered under.
const THUMBNAIL_PROVIDER: &str = "{e357fccd-a995-4576-b01f-234630154e96}";
/// Windows' own Photo Thumbnail Provider (PhotoMetadataHandler.dll, decoding with WIC): JPEG, GIF,
/// TIFF, WebP, HEIC, camera RAW…
const PHOTO_PROVIDER: &str = "{C7657C4A-9F68-40fa-A4DF-96BC08EB3551}";
/// What Windows' own codecs decode. WebP, HEIC, AVIF and RAW decoders are add-ons (from the Store,
/// or a camera maker or codec pack), so those stay in the isolated process.
const BUILT_IN: [&str; 14] = [
    ".jpg", ".jpeg", ".jpe", ".jfif", ".png", ".gif", ".tif", ".tiff", ".bmp", ".dib", ".ico", ".jxr", ".wdp", ".hdp",
];

/// Each worker thread is a single-threaded COM apartment, as thumbnail handlers expect; the ones
/// that decode files run below normal priority, so the window stays responsive. They wait for work
/// without a message loop, which an apartment can do when nothing calls into it from outside: every
/// object here is made, used and let go on its own thread, COM pumps messages itself during calls
/// out (to the isolated process), and without OLE1 DDE there's no window for broadcasts to reach.
pub(crate) fn init_thread(makes: bool) {
    glint_win::com::sta();
    if makes {
        let _ = glint_win::thread::below_normal_priority();
    }
}

/// Lookups (in the cache only: nothing is made) of a program and of a photo Windows ships, for what
/// the first ones load, per process and per thread: the thumbnail cache, and what photos need. A
/// first screenful from the cache comes about a third sooner for it.
pub(crate) fn warm_up() {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    for file in ["explorer.exe", r"Web\Wallpaper\Windows\img0.jpg"] {
        let _ = from_shell(Path::new(&format!(r"{windows}\{file}")), 32, true);
    }
}

pub(crate) fn outcome(path: &Path, size: u32, lookup: bool, icon_only: bool) -> Outcome {
    let started = Instant::now();
    let ms = || nearest_f32(started.elapsed().as_secs_f64() * 1000.0);
    // Per-instance shell icons (shortcuts, executables, icon files) and explicit icon-only asks (list view
    // regular files or list thumbnails disabled) resolve straight from the deduplicated System Image List cache.
    if icon_only || is_per_instance_shell_icon(path) {
        return match cached_shell_icon(path, size) {
            Some(pixels) => Outcome::Found {
                pixels,
                ms: ms(),
                is_icon: true,
            },
            None => Outcome::Nothing { lasting: true },
        };
    }
    let dir = path.is_dir();
    if !dir && size <= 48 && !is_picture_or_video_path(path) {
        return match cached_shell_icon(path, size) {
            Some(pixels) => Outcome::Found {
                pixels,
                ms: ms(),
                is_icon: true,
            },
            None => Outcome::Nothing { lasting: true },
        };
    }
    // A type Windows has no thumbnail handler for, and Glint makes its own of: nothing is cached to
    // look up, so it's made with the rest, on the threads that make.
    if !dir
        && let Some(own) = own_thumbnail(path)
    {
        if lookup {
            return Outcome::NotCached;
        }
        let made = match own {
            Own::PdfPage => pdf_page(path, size).ok(),
            Own::Photoshop => own::photoshop(path, size).ok(),
            Own::PostScript => own::postscript(path, size).ok(),
        };
        return match made {
            Some(pixels) => Outcome::Found {
                pixels,
                ms: ms(),
                is_icon: false,
            },
            None => match cached_shell_icon(path, size) {
                Some(pixels) => Outcome::Found {
                    pixels,
                    ms: ms(),
                    is_icon: true,
                },
                None => Outcome::Nothing { lasting: true },
            },
        };
    }
    let made = if lookup {
        from_shell(path, size, true)
    } else if !dir && photo_provider(path) {
        made_here(path, size)
    } else {
        from_shell(path, size, false)
    };
    match made {
        Ok(pixels) if lookup && from_smaller_size(pixels.width, pixels.height, size) => Outcome::Smaller {
            pixels,
            ms: ms(),
            is_icon: dir,
        },
        Ok(pixels) => Outcome::Found {
            pixels,
            ms: ms(),
            is_icon: dir,
        },
        Err(e) if lookup && NOT_CACHED.contains(&e.code()) => Outcome::NotCached,
        Err(e) => {
            // Files and folders without a Windows thumbnail (code, text, config, archives, empty folders, or
            // junctions/symlinks) fall back to their deduplicated Windows shell icon so grid and list views
            // show authentic Windows icons everywhere.
            if !TRANSIENT.contains(&e.code())
                && path.exists()
                && let Some(pixels) = cached_shell_icon(path, size)
            {
                return Outcome::Found {
                    pixels,
                    ms: ms(),
                    is_icon: true,
                };
            }
            Outcome::Nothing {
                lasting: !TRANSIENT.contains(&e.code()),
            }
        }
    }
}

/// The longest side of a thumbnail that is read back, in pixels.
const MAX_SIDE: u32 = 4096;

/// Why Windows gave no thumbnail.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Failed {
    #[error(transparent)]
    Call(#[from] CallError),
    #[error("Windows gave no pixels that could be read")]
    NoPixels,
}

impl Failed {
    /// Windows' error code, and `E_FAIL` for no pixels.
    fn code(&self) -> HRESULT {
        match self {
            Self::Call(error) => error.code(),
            Self::NoPixels => E_FAIL,
        }
    }
}

/// The item's thumbnail through `IShellItemImageFactory`, at most `size` pixels on each side: only
/// from Windows' thumbnail cache with `cached_only` (a millisecond or two, at a smaller size when
/// that's all the cache has), otherwise made by the file type's thumbnail handler where Windows runs
/// it (an isolated process, usually, which makes about 50 a second however many ask), and cached.
/// Never an icon: the UI has its own for those.
///
/// # Errors
///
/// When Windows can't open the item or make or read its thumbnail.
pub(crate) fn from_shell(path: &Path, size: u32, cached_only: bool) -> Result<Pixels, Failed> {
    let kind = if cached_only {
        PictureKind::THUMBNAIL_ONLY | PictureKind::IN_CACHE_ONLY
    } else {
        PictureKind::THUMBNAIL_ONLY
    };
    // Thumbnails are asked for at 1024 pixels at most.
    let edge = u16::try_from(size).unwrap_or(u16::MAX);
    let bitmap = ShellItem::from_path(path)?.picture(edge, kind)?;
    finish(bitmap.pixels(MAX_SIDE), false)
}

/// A photo's thumbnail made on this thread by Windows' own photo provider (`WTS_EXTRACTINPROC`), and
/// cached by Windows as if Explorer had made it. One thread makes as many a second as the
/// isolated process does; each thread more adds as many again.
///
/// # Errors
///
/// When Windows can't open the item or its photo provider can't make a thumbnail.
pub(crate) fn made_here(path: &Path, size: u32) -> Result<Pixels, Failed> {
    thread_local! {
        /// Each thread's own, as COM objects stay on the thread that made them; `None` where COM can't make one.
        static CACHE: OnceCell<Option<ThumbnailCache>> = const { OnceCell::new() };
    }
    let Some(cache) = CACHE.with(|c| c.get_or_init(|| ThumbnailCache::new().ok()).clone()) else {
        return from_shell(path, size, false);
    };
    let item = ShellItem::from_path(path)?;
    let thumbnail = cache.thumbnail(&item, size)?.ok_or(Failed::NoPixels)?;
    let opaque = thumbnail.opaque();
    finish(thumbnail.pixels(MAX_SIDE), opaque)
}

/// Whether files like `path` get their thumbnails from Windows' photo provider and its built-in
/// codecs, which is safe to run in this process. Every other handler (Office's, a cloud drive's, a
/// codec pack's) runs where Windows puts it. Asked once per extension: by the extension's
/// associations, and by the app the person chose to open it with, which could bring a handler of
/// its own.
pub(crate) fn photo_provider(path: &Path) -> bool {
    // Process-wide because the answer for an extension holds for the whole run.
    static KNOWN: [OnceLock<bool>; BUILT_IN.len()] = [const { OnceLock::new() }; BUILT_IN.len()];
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let Some(idx) = BUILT_IN
        .iter()
        .position(|e| e.trim_start_matches('.').eq_ignore_ascii_case(ext))
    else {
        return false;
    };
    *KNOWN[idx].get_or_init(|| {
        let dot_ext = BUILT_IN[idx];
        handler(dot_ext).is_some_and(|h| h.eq_ignore_ascii_case(PHOTO_PROVIDER))
            && user_choice(dot_ext)
                .and_then(|prog_id| handler(&prog_id))
                .is_none_or(|h| h.eq_ignore_ascii_case(PHOTO_PROVIDER))
    })
}

/// How Glint makes the thumbnail of a file itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Own {
    /// The first page of a PDF, which an Illustrator drawing has inside.
    PdfPage,
    /// The picture all the layers of a Photoshop document make.
    Photoshop,
    /// The small picture saved in an EPS drawing.
    PostScript,
}

/// What Glint makes thumbnails of itself, where Windows has no handler for them.
const OWN: [(&str, Own); 5] = [
    (".pdf", Own::PdfPage),
    (".ai", Own::PdfPage),
    (".psd", Own::Photoshop),
    (".psb", Own::Photoshop),
    (".eps", Own::PostScript),
];

/// How Glint makes the thumbnail of files like `path`, if it does: a type in `OWN` with no thumbnail
/// handler, for its extension or for the app chosen to open it (Acrobat's, say, wins). Asked once
/// per extension.
pub(crate) fn own_thumbnail(path: &Path) -> Option<Own> {
    // Process-wide because the answer for an extension holds for the whole run.
    static KNOWN: [OnceLock<bool>; OWN.len()] = [const { OnceLock::new() }; OWN.len()];
    let ext = path.extension()?.to_str()?;
    let ((dot_ext, own), known) = OWN
        .iter()
        .zip(&KNOWN)
        .find(|((e, _), _)| e.trim_start_matches('.').eq_ignore_ascii_case(ext))?;
    known
        .get_or_init(|| {
            handler(dot_ext).is_none() && user_choice(dot_ext).and_then(|prog_id| handler(&prog_id)).is_none()
        })
        .then_some(*own)
}

/// A PDF's first page, `size` pixels on its long side, drawn by Windows' own PDF reader (Windows.Data.Pdf, Edge's) on a
/// thread of the multithreaded apartment, where its async calls are waited for. A PDF that needs a password to open has
/// none.
///
/// # Errors
///
/// When the file isn't a PDF Windows can open, or its first page can't be drawn.
pub(crate) fn pdf_page(path: &Path, size: u32) -> windows::core::Result<Pixels> {
    use windows::Data::Pdf::PdfDocument;
    use windows::Storage::StorageFile;
    let path = HSTRING::from(path.as_os_str());
    std::thread::scope(|scope| {
        scope
            .spawn(|| -> windows::core::Result<Pixels> {
                glint_win::com::mta();
                let file = StorageFile::GetFileFromPathAsync(&path)?.join()?;
                let page = PdfDocument::LoadFromFileAsync(&file)?.join()?.GetPage(0)?;
                let drawn = page.Size()?;
                let scale = nearest_f32(size) / drawn.Width.max(drawn.Height).max(1.0);
                let pixels = |side: f32| saturating_u32((side * scale).round()).max(1);
                let (width, height) = (pixels(drawn.Width), pixels(drawn.Height));
                let bgra = PageRenderer::new()?.draw(&page, width, height)?;
                Ok(Pixels { width, height, bgra })
            })
            .join()
            .unwrap_or_else(|_| Err(E_FAIL.into()))
    })
}

/// The thumbnail handler registered for `assoc` (an extension or a `ProgID`), as a CLSID string.
fn handler(assoc: &str) -> Option<String> {
    associations::shell_extension(OsStr::new(assoc), THUMBNAIL_PROVIDER)
}

/// The `ProgID` of the app chosen in Windows' "Open with" for `ext`, if one was.
fn user_choice(ext: &str) -> Option<String> {
    let key = CURRENT_USER
        .options()
        .access(KEY_QUERY_VALUE.0)
        .open(format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\{ext}\UserChoice"
        ))
        .ok()?;
    if key.get_type("ProgId").ok()? != Type::String {
        return None;
    }
    // A `ProgID` names registry keys, which are text here.
    let text = into_text(key.get_hstring("ProgId").ok()?.to_os_string());
    (!text.is_empty()).then_some(text)
}

/// Maximum unique `(SystemIconId, bucket)` bitmaps kept in the deduplicated shell icon cache.
const MAX_SYSTEM_ICONS: usize = 512;

/// Maximum unique extension -> `SystemIconId` mappings kept in the extension lookup cache.
const MAX_EXT_ICONS: usize = 1024;

/// Whether `path`'s Windows shell icon varies per file on disk (requiring a per-path lookup) rather than being
/// shared by all files with the same extension.
fn is_per_instance_shell_icon(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "lnk" | "url" | "exe" | "ico" | "cur" | "ani" | "scr" | "msi"
        )
    })
}

/// Whether `path` has a picture or video extension that may carry a thumbnail at list icon sizes.
fn is_picture_or_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| glint_model::file_types::is_picture_or_video_ext(&ext.to_ascii_lowercase()))
}

/// Resolves the `SystemIconId` for `path`: per-path on disk for directories, drives, shortcuts, executables,
/// and icon files, and cached by lowercased extension with zero disk I/O for all other regular files.
fn system_icon_id_for(path: &Path) -> Option<SystemIconId> {
    if is_per_instance_shell_icon(path) || path.is_dir() {
        return SystemIconId::of_path(path);
    }
    static EXT_IDS: OnceLock<Mutex<HashMap<String, Option<SystemIconId>>>> = OnceLock::new();
    let key = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let map = EXT_IDS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = map.lock()
        && let Some(hit) = guard.get(&key)
    {
        return *hit;
    }
    let query = if key.is_empty() {
        "file".to_string()
    } else {
        format!(".{key}")
    };
    let id = SystemIconId::of_extension(OsStr::new(&query));
    if let Ok(mut guard) = map.lock() {
        if guard.len() >= MAX_EXT_ICONS {
            guard.clear();
        }
        guard.insert(key, id);
    }
    id
}

/// Resolves `path`'s Windows shell icon, deduplicated across all files and shortcuts that share the same System
/// Image List slot and overlay (for example every `.json` file or every folder shortcut shares one bitmap).
fn cached_shell_icon(path: &Path, size: u32) -> Option<Pixels> {
    static CACHE: OnceLock<Mutex<HashMap<(SystemIconId, u32), Pixels>>> = OnceLock::new();
    let id = system_icon_id_for(path)?;
    let bucket = if size <= 48 {
        system_icon_bucket(size)
    } else {
        size.clamp(49, 256)
    };
    let key = (id, bucket);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(hit) = guard.get(&key)
    {
        return Some(hit.clone());
    }
    let pixels = extract_shell_icon(path, id, size)?;
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= MAX_SYSTEM_ICONS {
            guard.clear();
        }
        guard.insert(key, pixels.clone());
    }
    Some(pixels)
}

/// Extracts straight-alpha BGRA pixels for `id` at `size`: System Image List up to 48 px (crisp native icons
/// with overlay arrow, zero jumbo corner padding), or `IShellItemImageFactory` (`ICON_ONLY`) for larger grid tiles.
fn extract_shell_icon(path: &Path, id: SystemIconId, size: u32) -> Option<Pixels> {
    if size <= 48 {
        let raw = Icon::from_system_list(id, size)?.pixels()?;
        return Some(Pixels {
            width: u32::try_from(raw.width).ok()?,
            height: u32::try_from(raw.height).ok()?,
            bgra: raw.bgra,
        });
    }
    let edge = u16::try_from(size.min(256)).unwrap_or(256);
    if let Ok(item) = ShellItem::from_path(path)
        && let Ok(bitmap) = item.picture(edge, PictureKind::ICON_ONLY)
        && let Ok(pixels) = finish(bitmap.pixels(MAX_SIDE), false)
    {
        return Some(pixels);
    }
    let raw = Icon::from_system_list(id, 48)?.pixels()?;
    Some(Pixels {
        width: u32::try_from(raw.width).ok()?,
        height: u32::try_from(raw.height).ok()?,
        bgra: raw.bgra,
    })
}

/// Pixels read from a bitmap Windows gave, as straight-alpha BGRA (`opaque` when they're known to have no alpha).
///
/// # Errors
///
/// When there are none.
fn finish(read: Option<glint_win::gdi::Pixels>, opaque: bool) -> Result<Pixels, Failed> {
    let mut read = read.ok_or(Failed::NoPixels)?;
    let (Ok(width), Ok(height)) = (u32::try_from(read.width), u32::try_from(read.height)) else {
        return Err(Failed::NoPixels);
    };
    if opaque {
        read.bgra.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    } else {
        straighten_alpha(&mut read.bgra);
    }
    Ok(Pixels {
        width,
        height,
        bgra: read.bgra,
    })
}
