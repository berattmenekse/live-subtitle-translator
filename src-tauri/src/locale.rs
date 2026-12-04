//! The Windows display language, used to pick sensible defaults on first run.
//!
//! Only read locally through the Windows API; it is never sent anywhere.

use windows::Win32::Globalization::{
    GetUserDefaultLocaleName, GetUserPreferredUILanguages, MUI_LANGUAGE_NAME,
};
use windows::core::PWSTR;

/// The user's preferred display language as a BCP 47 tag, such as "tr-TR".
/// Falls back to the regional format when the display language is unknown.
pub fn system_language() -> Option<String> {
    preferred_ui_language().or_else(default_locale)
}

fn preferred_ui_language() -> Option<String> {
    unsafe {
        let (mut count, mut len) = (0u32, 0u32);
        GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut len).ok()?;
        if len == 0 {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
        .ok()?;
        // A list of NUL separated names; the first one is the language in use.
        let first: Vec<u16> = buf.into_iter().take_while(|&c| c != 0).collect();
        (!first.is_empty()).then(|| String::from_utf16_lossy(&first))
    }
}

fn default_locale() -> Option<String> {
    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    // The returned length counts the terminating NUL.
    (len > 1).then(|| String::from_utf16_lossy(&buf[..len as usize - 1]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_a_language_tag_from_windows() {
        let tag = super::system_language().expect("Windows reports a display language");
        println!("system language: {tag}");
        assert!(tag.len() >= 2);
    }
}
