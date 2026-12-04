//! The direction of a text: it reads right to left when its first strong
//! letter does (UAX #9, rules P2/P3). Digits, punctuation, spaces and emoji are neutral.

/// The direction of the first strong letter: `Some(true)` right to left, `Some(false)` left
/// to right, `None` when the text has no letter at all (empty, digits, symbols, emoji).
pub fn first_strong(text: &str) -> Option<bool> {
    for ch in text.chars() {
        let c = ch as u32;
        if matches!(c, 0x0660..=0x0669 | 0x06F0..=0x06F9) {
            continue; // Arabic-Indic digits are neutral
        }
        if matches!(c, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) && ch.is_alphabetic() {
            return Some(true);
        }
        if ch.is_alphabetic() {
            return Some(false);
        }
    }
    None
}

/// True when the first strong letter is right to left; false for a text with no letter.
pub fn starts_rtl(text: &str) -> bool {
    first_strong(text).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{first_strong, starts_rtl};

    #[test]
    fn first_strong_letter_decides() {
        assert!(starts_rtl("مرحبا world"));
        assert!(starts_rtl("123 مرحبا"));
        assert!(starts_rtl("😍 لعبة"));
        assert!(!starts_rtl("Hello مرحبا"));
        assert!(!starts_rtl("@abu_adam كم السعر"));
        assert!(!starts_rtl(""));
        assert_eq!(first_strong(""), None);
        assert_eq!(first_strong("123 ؟ 😍"), None);
        assert_eq!(first_strong("م"), Some(true));
    }
}
