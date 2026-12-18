//! Icons that Windows loads once and shares, and icons drawn here or shown for a file type, which are destroyed when
//! dropped, and their pixels.

use crate::error::{CallError, Named};
use crate::gdi::{Bitmap, Coverage, Pixels, Surface};
use glint_num::size_u32;
use std::ffi::{OsStr, c_void};
use std::path::Path;
use std::rc::Rc;
use windows::Win32::Graphics::Gdi::CreateBitmap;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_NORMAL, FILE_FLAGS_AND_ATTRIBUTES};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_OVERLAYINDEX, SHGFI_SYSICONINDEX, SHGFI_USEFILEATTRIBUTES,
    SHGetFileInfoW, SHGetImageList, SHIL_EXTRALARGE, SHIL_LARGE, SHIL_SMALL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetIconInfo, GetSystemMetrics, HICON, ICONINFO, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
    LR_SHARED, LoadIconW, LoadImageW, SM_CXSMICON, SM_CYSMICON,
};
use windows::core::{HSTRING, Owned, PCWSTR};

/// The longest side of an icon, in pixels.
const LARGEST_ICON: u32 = 256;

/// An icon that Windows loads once and keeps for the rest of the run, so it is never destroyed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SharedIcon(isize);

impl SharedIcon {
    /// Icon resource `id` of this program's file, at the size of a small icon.
    ///
    /// # Errors
    ///
    /// When the file has no such icon.
    pub fn small_resource(id: u16) -> Result<Self, CallError> {
        // SAFETY: no arguments. The handle of the program's own module is never released.
        let module = unsafe { GetModuleHandleW(None) }.named("GetModuleHandleW")?;
        // SAFETY: the resource's id stands in for its name, as Windows allows (MAKEINTRESOURCE). With LR_SHARED,
        // Windows keeps the icon, which is never destroyed.
        let icon = unsafe {
            LoadImageW(
                Some(module.into()),
                PCWSTR(std::ptr::without_provenance(usize::from(id))),
                IMAGE_ICON,
                GetSystemMetrics(SM_CXSMICON),
                GetSystemMetrics(SM_CYSMICON),
                LR_DEFAULTCOLOR | LR_SHARED,
            )
        }
        .named("LoadImageW")?;
        Ok(Self(icon.0 as isize))
    }

    /// Windows' stock icon for a program.
    ///
    /// # Errors
    ///
    /// When Windows won't load it.
    pub fn application() -> Result<Self, CallError> {
        // SAFETY: a stock icon, which Windows shares and never needs released.
        let icon = unsafe { LoadIconW(None, IDI_APPLICATION) }.named("LoadIconW")?;
        Ok(Self(icon.0 as isize))
    }

    /// The icon as windows-rs takes it.
    pub(crate) fn get(self) -> HICON {
        HICON(self.0 as *mut c_void)
    }
}

/// An icon's slot in Windows' shared System Image List, together with its optional 1-based overlay image index
/// (such as the shortcut arrow overlay).
///
/// Many files and shortcuts share the same slot (for example every folder shortcut returns the same yellow-folder
/// slot + shortcut arrow), so callers can extract pixels once per `(SystemIconId, size_bucket)` and reuse them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SystemIconId {
    /// Zero-based index into Windows' System Image List.
    pub index: i32,
    /// One-based overlay image index (0 when there is no overlay).
    pub overlay: u8,
}

impl SystemIconId {
    /// Resolves the System Image List slot and overlay index for the file or shortcut at `path`.
    /// `None` when Windows cannot read the item's shell icon index.
    #[must_use]
    pub fn of_path(path: &Path) -> Option<Self> {
        let mut info = SHFILEINFOW::default();
        // SAFETY: `path` lives in an `HSTRING` for the duration of the call and `info` is a local of the exact
        // struct size passed. With `SHGFI_SYSICONINDEX`, Windows returns a handle to the shared system image list
        // that the caller must not destroy (no `HICON` is allocated).
        let found = unsafe {
            SHGetFileInfoW(
                &HSTRING::from(path.as_os_str()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&raw mut info),
                size_u32::<SHFILEINFOW>(),
                SHGFI_SYSICONINDEX | SHGFI_OVERLAYINDEX,
            )
        };
        if found == 0 {
            return None;
        }
        let raw = info.iIcon.cast_unsigned();
        let index = (raw & 0x00FF_FFFF).cast_signed();
        let overlay = u8::try_from((raw >> 24) & 0xFF).unwrap_or(0);
        Some(Self { index, overlay })
    }

    /// Resolves the System Image List slot for a file extension (such as `".json"` or `".txt"`, or `"file"` for
    /// extensionless files) from Windows' file type associations without touching disk.
    #[must_use]
    pub fn of_extension(ext: &OsStr) -> Option<Self> {
        let mut info = SHFILEINFOW::default();
        // SAFETY: `ext` lives in an `HSTRING` for the duration of the call and `info` is a local of the exact
        // struct size passed. With `SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES`, Windows queries only the type
        // association and returns a handle to the shared system image list (no `HICON` is allocated).
        let found = unsafe {
            SHGetFileInfoW(
                &HSTRING::from(ext),
                FILE_ATTRIBUTE_NORMAL,
                Some(&raw mut info),
                size_u32::<SHFILEINFOW>(),
                SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES,
            )
        };
        if found == 0 {
            return None;
        }
        Some(Self {
            index: info.iIcon,
            overlay: 0,
        })
    }
}

/// Which System Image List size bucket best serves icons up to `size` pixels (16, 32, or 48).
#[must_use]
pub const fn system_icon_bucket(size: u32) -> u32 {
    if size <= 16 {
        SHIL_SMALL
    } else if size <= 32 {
        SHIL_LARGE
    } else {
        SHIL_EXTRALARGE
    }
}

impl Icon {
    /// Extracts the icon for `id` from Windows' System Image List at the size bucket matching `size` (up to 48 px),
    /// compositing its overlay (such as the shortcut arrow) when present. `None` when Windows cannot provide it.
    #[must_use]
    pub fn from_system_list(id: SystemIconId, size: u32) -> Option<Self> {
        let bucket = system_icon_bucket(size).cast_signed();
        // SAFETY: `SHGetImageList` queries the shell's shared `IImageList` for a standard `SHIL_*` constant.
        let list: IImageList = unsafe { SHGetImageList(bucket) }.ok()?;
        // `INDEXTOOVERLAYMASK(overlay)` is `(overlay << 8)` in `commctrl.h`.
        let flags = ILD_TRANSPARENT.0 | (u32::from(id.overlay) << 8);
        // SAFETY: `list` is a live COM `IImageList`; `GetIcon` returns a newly created `HICON` that the caller owns
        // and must destroy with `DestroyIcon` (handled by `Owned<HICON>`).
        let icon = unsafe { list.GetIcon(id.index, flags) }.ok()?;
        if icon.is_invalid() {
            return None;
        }
        // SAFETY: `GetIcon` transferred ownership of `icon` to us and nothing else destroys it.
        Some(Self(Rc::new(unsafe { Owned::new(icon) })))
    }
}

/// An icon made here or shown for a file type, destroyed when the last copy is dropped.
#[derive(Clone, Debug)]
pub struct Icon(Rc<Owned<HICON>>);

impl Icon {
    /// An icon of one color, `color` (0xRRGGBB), as opaque in each pixel as `coverage` says.
    ///
    /// # Errors
    ///
    /// When GDI can't make the icon or its bitmaps.
    pub fn tinted(coverage: &Coverage, color: u32) -> Result<Self, CallError> {
        let [blue, green, red, _] = color.to_le_bytes();
        let size = i32::from(coverage.size());
        let mut colors = Surface::new(coverage.size())?;
        for (pixel, &alpha) in colors
            .pixels_mut()
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(coverage.alpha())
        {
            *pixel = [blue, green, red, alpha];
        }
        // SAFETY: plain values. Without bits the mask's pixels are undefined, and an icon with an alpha channel doesn't
        // read them.
        let mask = unsafe { CreateBitmap(size, size, 1, 1, None) };
        if mask.is_invalid() {
            return Err(CallError::last("CreateBitmap"));
        }
        // SAFETY: a bitmap just made, which nothing else owns or deletes.
        let mask = unsafe { Owned::new(mask) };
        let info = ICONINFO {
            fIcon: true.into(),
            hbmMask: *mask,
            hbmColor: colors.bitmap(),
            ..Default::default()
        };
        // SAFETY: the record and both bitmaps are alive for the call, which copies the bitmaps.
        let icon = unsafe { CreateIconIndirect(&raw const info) }.named("CreateIconIndirect")?;
        // SAFETY: an icon just made, which nothing else owns or destroys.
        Ok(Self(Rc::new(unsafe { Owned::new(icon) })))
    }

    /// The large icon File Explorer shows for files with the extension `extension`, such as `.docx`. `None` when
    /// Windows has none.
    #[must_use]
    pub fn of_file_type(extension: &OsStr) -> Option<Self> {
        let mut info = SHFILEINFOW::default();
        // SAFETY: the extension is a NUL-terminated `HSTRING` that lives until the call returns; `info` is a local of
        // the size passed.
        let found = unsafe {
            SHGetFileInfoW(
                &HSTRING::from(extension),
                FILE_ATTRIBUTE_NORMAL,
                Some(&raw mut info),
                size_u32::<SHFILEINFOW>(),
                SHGFI_ICON | SHGFI_LARGEICON | SHGFI_USEFILEATTRIBUTES,
            )
        };
        if found == 0 || info.hIcon.is_invalid() {
            return None;
        }
        // SAFETY: with `SHGFI_ICON` the icon is the caller's to destroy, and nothing else destroys it.
        Some(Self(Rc::new(unsafe { Owned::new(info.hIcon) })))
    }

    /// The icon's pixels: its colors with their alpha, or for an old icon without alpha, with its mask's. `None` when
    /// GDI can't read them, or for an icon larger than 256 pixels.
    #[must_use]
    pub fn pixels(&self) -> Option<Pixels> {
        let mut info = ICONINFO::default();
        // SAFETY: the icon is this value's, alive while it is borrowed, and `info` is a local the call writes.
        unsafe { GetIconInfo(self.get(), &raw mut info) }.ok()?;
        // SAFETY: GetIconInfo made both bitmaps for the caller to delete, and nothing else deletes them.
        let (color, mask) = unsafe { (Bitmap::from_raw(info.hbmColor), Bitmap::from_raw(info.hbmMask)) };
        let colors = color.pixels(LARGEST_ICON)?;
        let mask = colors
            .bgra
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 0)
            .then(|| mask.pixels(LARGEST_ICON))
            .flatten()
            .filter(|mask| (mask.width, mask.height) == (colors.width, colors.height));
        Some(with_mask(colors, mask.as_ref()))
    }

    /// The icon as windows-rs takes it.
    pub(crate) fn get(&self) -> HICON {
        **self.0
    }
}

/// `colors` with their alpha, or where `mask` is given, opaque where the mask is black and clear elsewhere.
fn with_mask(mut colors: Pixels, mask: Option<&Pixels>) -> Pixels {
    if let Some(mask) = mask {
        let masks = mask.bgra.as_chunks::<4>().0;
        for (pixel, masked) in colors.bgra.as_chunks_mut::<4>().0.iter_mut().zip(masks) {
            pixel[3] = if masked[0] == 0 { 255 } else { 0 };
        }
    }
    colors
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stock_icon_loads_and_a_missing_resource_does_not() {
        let stock = SharedIcon::application().expect("Windows' stock icon");
        assert_eq!(SharedIcon::application().ok(), Some(stock), "shared, so loaded once");
        // A test program has no icon resources.
        assert!(SharedIcon::small_resource(1).is_err());
    }

    #[test]
    fn a_glyph_becomes_an_icon_of_its_size() {
        let coverage = crate::gdi::tests::square(16);
        let icon = Icon::tinted(&coverage, 0x0012_3456).expect("an icon");
        assert!(!icon.get().is_invalid());
        let pixels = icon.pixels().expect("the icon's pixels");
        assert_eq!((pixels.width, pixels.height), (16, 16));
        let expected: Vec<u8> = coverage
            .alpha()
            .iter()
            .flat_map(|&alpha| [0x56, 0x34, 0x12, alpha])
            .collect();
        assert_eq!(pixels.bgra, expected);
    }

    #[test]
    fn a_mask_makes_an_icon_without_alpha_opaque_where_it_is_black() {
        let colors = Pixels {
            width: 2,
            height: 1,
            bgra: vec![1, 2, 3, 0, 4, 5, 6, 0],
        };
        let mask = Pixels {
            width: 2,
            height: 1,
            bgra: vec![0, 0, 0, 0, 255, 255, 255, 0],
        };
        assert_eq!(with_mask(colors.clone(), Some(&mask)).bgra, [1, 2, 3, 255, 4, 5, 6, 0]);
        assert_eq!(with_mask(colors.clone(), None), colors);
    }

    #[test]
    fn a_file_type_has_the_icon_file_explorer_shows() {
        let icon = Icon::of_file_type(OsStr::new(".txt")).expect("a text file's icon");
        let pixels = icon.pixels().expect("its pixels");
        assert!(pixels.width == pixels.height && (16..=256).contains(&pixels.width));
        assert!(
            pixels.bgra.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
            "it shows something"
        );
    }

    #[test]
    fn system_image_list_returns_reusable_icon_id_and_pixels() {
        let _apartment = crate::com::Sta::enter().expect("STA apartment");
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let explorer = Path::new(&root).join("explorer.exe");
        let id = SystemIconId::of_path(&explorer).expect("explorer.exe system icon id");
        assert_eq!(SystemIconId::of_path(&explorer), Some(id), "stable icon index");
        let icon = Icon::from_system_list(id, 32).expect("icon from system image list");
        let pixels = icon.pixels().expect("icon pixels");
        assert!(pixels.width == pixels.height && (16..=64).contains(&pixels.width));
        assert!(
            pixels.bgra.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
            "extracted icon is visible"
        );
        let txt_id = SystemIconId::of_extension(OsStr::new(".txt")).expect(".txt system icon id");
        let txt_icon = Icon::from_system_list(txt_id, 32).expect(".txt icon from system image list");
        let txt_pixels = txt_icon.pixels().expect(".txt icon pixels");
        assert!(txt_pixels.width == txt_pixels.height && (16..=64).contains(&txt_pixels.width));
        assert!(
            txt_pixels.bgra.as_chunks::<4>().0.iter().any(|pixel| pixel[3] != 0),
            "extracted extension icon is visible"
        );
    }
}
