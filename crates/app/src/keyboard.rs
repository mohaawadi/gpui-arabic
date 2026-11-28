//! The keyboard language the user has chosen (macOS: the current keyboard input source).
//!
//! An empty field, or one with only digits, symbols or emoji, has no letter to tell its
//! direction; then the keyboard does, as in Apple's own text fields: choose the Arabic
//! keyboard and the caret moves to the right before anything is typed.
//!
//! Call on the main thread (the Text Input Sources API wants it).

/// Languages written right to left (primary subtags): Arabic, Hebrew, Persian, Urdu, Yiddish,
/// Pashto, Sindhi, Uyghur, Central Kurdish, Dhivehi.
const RTL_LANGUAGES: &[&str] = &["ar", "he", "fa", "ur", "yi", "ps", "sd", "ug", "ckb", "dv"];

pub fn is_rtl_language(tag: &str) -> bool {
    let primary = tag.split(['-', '_']).next().unwrap_or(tag).to_ascii_lowercase();
    RTL_LANGUAGES.contains(&primary.as_str())
}

/// Whether the keyboard chosen now types a right-to-left language.
pub fn keyboard_is_rtl() -> bool {
    language().is_some_and(|tag| is_rtl_language(&tag))
}

/// The first language of the current keyboard input source, e.g. `ar`, `de`, `en`.
pub fn language() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        mac::language()
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::{c_char, c_void, CStr};

    type CFTypeRef = *const c_void;
    type CFIndex = isize;

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        fn TISCopyCurrentKeyboardInputSource() -> CFTypeRef;
        fn TISGetInputSourceProperty(source: CFTypeRef, key: CFTypeRef) -> CFTypeRef;
        static kTISPropertyInputSourceLanguages: CFTypeRef;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFArrayGetCount(array: CFTypeRef) -> CFIndex;
        fn CFArrayGetValueAtIndex(array: CFTypeRef, index: CFIndex) -> CFTypeRef;
        fn CFStringGetCString(
            string: CFTypeRef,
            buffer: *mut c_char,
            size: CFIndex,
            encoding: u32,
        ) -> u8;
        fn CFRelease(object: CFTypeRef);
    }

    const UTF8: u32 = 0x0800_0100; // kCFStringEncodingUTF8

    pub fn language() -> Option<String> {
        // SAFETY: plain CoreFoundation / Text Input Sources calls. The source is "Copy"
        // (we own it and release it); the property and the array item are "Get" (borrowed).
        unsafe {
            let source = TISCopyCurrentKeyboardInputSource();
            if source.is_null() {
                return None;
            }
            let languages = TISGetInputSourceProperty(source, kTISPropertyInputSourceLanguages);
            let mut result = None;
            if !languages.is_null() && CFArrayGetCount(languages) > 0 {
                let first = CFArrayGetValueAtIndex(languages, 0);
                let mut buffer = [0 as c_char; 64];
                if !first.is_null()
                    && CFStringGetCString(first, buffer.as_mut_ptr(), buffer.len() as CFIndex, UTF8)
                        != 0
                {
                    result = Some(CStr::from_ptr(buffer.as_ptr()).to_string_lossy().into_owned());
                }
            }
            CFRelease(source);
            result
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_rtl_language;

    #[test]
    fn right_to_left_languages() {
        assert!(is_rtl_language("ar"));
        assert!(is_rtl_language("ar-SA"));
        assert!(is_rtl_language("fa_IR"));
        assert!(is_rtl_language("he"));
        assert!(!is_rtl_language("de"));
        assert!(!is_rtl_language("en-US"));
        assert!(!is_rtl_language("ku")); // Kurmanji is written in Latin letters
    }
}

#[cfg(test)]
mod probe {
    #[test]
    #[ignore]
    fn print_current_keyboard_language() {
        println!("keyboard language: {:?}, rtl: {}", super::language(), super::keyboard_is_rtl());
    }
}
