//! Arabic text direction for the UI: a text reads right to left when its first strong
//! letter does (UAX #9, rules P2/P3). Digits, punctuation, spaces and emoji are neutral.

pub fn starts_rtl(text: &str) -> bool {
    for ch in text.chars() {
        let c = ch as u32;
        if matches!(c, 0x0660..=0x0669) {
            continue; // Arabic-Indic digits are neutral
        }
        if matches!(c, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) {
            return true;
        }
        if ch.is_alphabetic() {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::starts_rtl;

    #[test]
    fn first_strong_letter_decides() {
        assert!(starts_rtl("مرحبا world"));
        assert!(starts_rtl("123 مرحبا"));
        assert!(starts_rtl("😍 لعبة"));
        assert!(!starts_rtl("Hello مرحبا"));
        assert!(!starts_rtl("@abu_adam كم السعر"));
        assert!(!starts_rtl(""));
    }
}
