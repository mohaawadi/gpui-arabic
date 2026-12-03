use std::ops::Range;

/// Letters, marks and digits of the right-to-left scripts (Arabic with its vowel marks, Hebrew),
/// which belong inside words. Arabic punctuation (، ؛ ؟) is left out. (KAFZOON Studio patch:
/// without it each Arabic letter counted as its own "word".)
pub(crate) fn is_rtl_word_char(c: char) -> bool {
    matches!(
        c,
        '\u{0590}'..='\u{05FF}'
            | '\u{0610}'..='\u{061A}'
            | '\u{0620}'..='\u{0669}'
            | '\u{066E}'..='\u{06D3}'
            | '\u{06D5}'..='\u{06FF}'
            | '\u{0750}'..='\u{077F}'
            | '\u{08A0}'..='\u{08FF}'
            | '\u{FB1D}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFF}'
    )
}

/// Direction of a character for deciding which way the caret travels (UAX #9 strength).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Strength {
    Rtl,
    Ltr,
    Neutral,
}

/// Letters of right-to-left scripts are strong RTL, other letters strong LTR; digits,
/// spaces, punctuation and emoji are neutral. (KAFZOON Studio patch.)
pub(crate) fn char_strength(c: char) -> Strength {
    if matches!(c, '\u{0660}'..='\u{0669}') {
        Strength::Neutral // Arabic-Indic digits
    } else if is_rtl_word_char(c) {
        Strength::Rtl
    } else if c.is_alphabetic() {
        Strength::Ltr
    } else {
        Strength::Neutral
    }
}

/// Whether `c` belongs inside a word (letters, digits, `_`, Arabic and Hebrew letters and
/// marks). (KAFZOON Studio patch: for word moves on screen.)
pub(crate) fn is_word_char(c: char) -> bool {
    matches!(CharacterKind::from(c), CharacterKind::Word)
}

#[derive(Clone, Copy)]
enum CharacterKind {
    Word,
    Whitespace,
    Newline,
    Other,
}

impl From<char> for CharacterKind {
    fn from(character: char) -> Self {
        if character == '_'
            || character.is_ascii_alphanumeric()
            || is_rtl_word_char(character)
            || matches!(character, '\u{00C0}'..='\u{024F}' | '\u{0400}'..='\u{04FF}' | '\u{1E00}'..='\u{1EFF}' | '\u{0300}'..='\u{036F}')
        {
            Self::Word
        } else if matches!(character, '\n' | '\r') {
            Self::Newline
        } else if character.is_whitespace() {
            Self::Whitespace
        } else {
            Self::Other
        }
    }
}

pub(crate) fn word_range_from_chars(
    offset: usize,
    character: char,
    previous: impl Iterator<Item = char>,
    following: impl Iterator<Item = char>,
) -> Range<usize> {
    let kind = CharacterKind::from(character);
    let connects = |next| {
        matches!(
            (kind, CharacterKind::from(next)),
            (CharacterKind::Word, CharacterKind::Word)
                | (CharacterKind::Whitespace, CharacterKind::Whitespace)
        )
    };
    let start = previous
        .take(128)
        .take_while(|character| connects(*character))
        .fold(offset, |offset, character| offset - character.len_utf8());
    let end = following
        .take(128)
        .take_while(|character| connects(*character))
        .fold(offset + character.len_utf8(), |offset, character| {
            offset + character.len_utf8()
        });
    start..end
}

pub(crate) fn word_range_at(text: &str, offset: usize) -> Option<Range<usize>> {
    let offset = clip_offset_left(text, offset);
    let character = text[offset..].chars().next()?;
    let end = offset + character.len_utf8();
    Some(word_range_from_chars(
        offset,
        character,
        text[..offset].chars().rev(),
        text[end..].chars(),
    ))
}

pub(crate) fn line_range_at(text: &str, offset: usize) -> Range<usize> {
    let offset = clip_offset_left(text, offset);
    let start = text[..offset].rfind('\n').map_or(0, |newline| newline + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |newline| offset + newline);
    start..end
}

fn clip_offset_left(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

#[cfg(test)]
mod arabic_tests {
    use super::word_range_at;

    #[test]
    fn arabic_word_is_selected_whole_with_marks() {
        let text = "مرحبا! كيف أحمّل لعبة قفزون على iPhone؟";
        let word = |at: &str| {
            let i = text.find(at).unwrap();
            let r = word_range_at(text, i).unwrap();
            text[r].to_string()
        };
        assert_eq!(word("مرحبا"), "مرحبا");
        assert_eq!(word("أحمّل"), "أحمّل");
        assert_eq!(word("قفزون"), "قفزون");
        assert_eq!(word("iPhone"), "iPhone");
        // Mid-word, and on the shadda itself.
        let mid = text.find("أحمّل").unwrap() + "أحم".len();
        assert_eq!(&text[word_range_at(text, mid).unwrap()], "أحمّل");
        // The Arabic question mark is punctuation, not part of the word before it.
        let q = text.find('؟').unwrap();
        assert_eq!(&text[word_range_at(text, q).unwrap()], "؟");
    }
}
