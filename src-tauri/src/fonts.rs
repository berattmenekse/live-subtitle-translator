use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteLocalizedStrings,
};
use windows::core::{BOOL, w};

/// Prefix that marks a user added font in `OverlayStyle::font_family`.
pub const CUSTOM_PREFIX: &str = "custom:";

/// Font files the user may add. WOFF/WOFF2 work too because the fonts are
/// loaded by the WebView, not installed into Windows.
const EXTENSIONS: [&str; 4] = ["ttf", "otf", "woff", "woff2"];

/// Font files are loaded fully into memory by the overlay, so very large
/// files (full CJK fonts can exceed 50 MB) are refused.
const MAX_FONT_BYTES: u64 = 30 * 1024 * 1024;

/// Returns the family names of all installed fonts, sorted and without
/// duplicates. Uses DirectWrite, the same font list Windows apps show.
pub fn system_families() -> Vec<String> {
    let mut families = unsafe { read_system_families() }.unwrap_or_default();
    families.sort_by_key(|name| name.to_lowercase());
    families.dedup();
    families
}

unsafe fn read_system_families() -> windows::core::Result<Vec<String>> {
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let mut collection: Option<IDWriteFontCollection> = None;
        factory.GetSystemFontCollection(&mut collection, false)?;
        let Some(collection) = collection else {
            return Ok(Vec::new());
        };
        let mut families = Vec::with_capacity(collection.GetFontFamilyCount() as usize);
        for index in 0..collection.GetFontFamilyCount() {
            let family = collection.GetFontFamily(index)?;
            if let Some(name) = english_name(&family.GetFamilyNames()?)
                // Names starting with "@" are rotated variants for vertical
                // East Asian text and are not useful in a font list.
                && !name.starts_with('@')
            {
                families.push(name);
            }
        }
        Ok(families)
    }
}

/// Family names are localized; the English name is what CSS understands.
unsafe fn english_name(names: &IDWriteLocalizedStrings) -> Option<String> {
    unsafe {
        let mut index = 0u32;
        let mut exists = BOOL(0);
        names.FindLocaleName(w!("en-us"), &mut index, &mut exists).ok()?;
        if !exists.as_bool() {
            index = 0;
        }
        let len = names.GetStringLength(index).ok()? as usize;
        let mut buf = vec![0u16; len + 1];
        names.GetString(index, &mut buf).ok()?;
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

/// A font the user added from a file.
#[derive(Clone, Debug, Serialize)]
pub struct CustomFont {
    /// Stored file name, also the id used in `custom:<file>`.
    pub file: String,
    /// Display name: the file name without extension.
    pub name: String,
}

pub fn list_custom(fonts_dir: &Path) -> Vec<CustomFont> {
    let Ok(entries) = fs::read_dir(fonts_dir) else {
        return Vec::new();
    };
    let mut fonts: Vec<CustomFont> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|file| has_font_extension(Path::new(file)))
        .map(|file| CustomFont {
            name: Path::new(&file)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| file.clone()),
            file,
        })
        .collect();
    fonts.sort_by_key(|f| f.name.to_lowercase());
    fonts
}

/// Copies a font file into the app's font folder and returns its entry.
pub fn add_custom(fonts_dir: &Path, source: &Path) -> Result<CustomFont, String> {
    if !has_font_extension(source) {
        return Err("error:font_type".into());
    }
    let size = fs::metadata(source).map_err(|e| e.to_string())?.len();
    if size > MAX_FONT_BYTES {
        return Err("error:font_too_large".into());
    }
    let file = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("error:font_type")?
        .to_owned();
    fs::create_dir_all(fonts_dir).map_err(|e| e.to_string())?;
    fs::copy(source, fonts_dir.join(&file)).map_err(|e| e.to_string())?;
    list_custom(fonts_dir)
        .into_iter()
        .find(|f| f.file == file)
        .ok_or_else(|| "error:font_type".into())
}

pub fn remove_custom(fonts_dir: &Path, file: &str) -> Result<(), String> {
    fs::remove_file(custom_path(fonts_dir, file)?).map_err(|e| e.to_string())
}

pub fn read_custom(fonts_dir: &Path, file: &str) -> Result<Vec<u8>, String> {
    fs::read(custom_path(fonts_dir, file)?).map_err(|e| e.to_string())
}

/// Resolves a stored font name to its path. Only bare file names inside the
/// font folder are accepted, so the page can never read other files.
fn custom_path(fonts_dir: &Path, file: &str) -> Result<PathBuf, String> {
    let path = Path::new(file);
    let is_bare_name = path.file_name().is_some_and(|name| name == path.as_os_str());
    if !is_bare_name || !has_font_extension(path) {
        return Err("error:font_type".into());
    }
    Ok(fonts_dir.join(file))
}

fn has_font_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| EXTENSIONS.iter().any(|known| known.eq_ignore_ascii_case(ext)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_installed_fonts() {
        let families = system_families();
        assert!(families.iter().any(|f| f == "Segoe UI"), "{families:?}");
    }

    #[test]
    fn rejects_paths_outside_the_font_folder() {
        let dir = Path::new("C:/fonts");
        assert!(custom_path(dir, "..\\secret.ttf").is_err());
        assert!(custom_path(dir, "C:/Windows/win.ini").is_err());
        assert!(custom_path(dir, "nice.txt").is_err());
        assert!(custom_path(dir, "Nice Font.ttf").is_ok());
    }
}
