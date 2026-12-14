use crate::input::InputModeKind;
use std::ops::Range;

use gpui::{Context, Window};
use ropey::Rope;
use sum_tree::Bias;

use super::{InputBaseState, RopeExt as _, cursor::CursorSelection};
use crate::text_boundary::word_range_from_chars;

/// Unique identifier for a cursor/selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
pub(super) struct CursorId(usize);

impl CursorId {
    pub(super) fn new(id: usize) -> Self {
        Self(id)
    }
}

/// Whether a double or triple click selected a word or a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SelectionUnitKind {
    Word,
    Line,
}

/// The word or line a double or triple click selected. A drag from the click
/// keeps it selected and extends the selection by whole units.
#[derive(Debug, Clone, Copy)]
pub(super) struct SelectionUnit {
    pub(super) range: CursorSelection,
    pub(super) kind: SelectionUnitKind,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// The direction of the paragraph around `offset` (its first strong letter, UAX #9 P2),
    /// or `None` when it has no right-to-left letter at all. (KAFZOON Studio patch.)
    pub(crate) fn paragraph_rtl_at(&self, offset: usize) -> Option<bool> {
        use unicode_bidi::{BidiClass, bidi_class};
        let start = TextSelector::line_range(&self.text, offset).start;
        let (mut first, mut has_rtl) = (None, false);
        for c in self.text.chars_at(start).take(10_000) {
            if c == '\n' {
                break;
            }
            match bidi_class(c) {
                BidiClass::R | BidiClass::AL => {
                    has_rtl = true;
                    first.get_or_insert(true);
                }
                BidiClass::L => {
                    first.get_or_insert(false);
                }
                _ => {}
            }
            if has_rtl && first.is_some() {
                break;
            }
        }
        has_rtl.then(|| first.unwrap_or(false))
    }

    /// Whether the caret sits in a right-to-left run: the strong letter right after it, or
    /// else right before it, or else the first strong letter of its paragraph. Left and
    /// Right arrows travel the other way there. (KAFZOON Studio patch.)
    pub(super) fn cursor_in_rtl_run(&self) -> bool {
        use crate::text_boundary::{Strength, char_strength};
        let offset = self.text.clip_offset(self.cursor(), Bias::Left);
        let decide = |c: char| match char_strength(c) {
            Strength::Rtl => Some(true),
            Strength::Ltr => Some(false),
            Strength::Neutral => None,
        };
        if let Some(rtl) = self.text.char_at(offset).and_then(decide) {
            return rtl;
        }
        if let Some(rtl) = self.text.chars_at(offset).reversed().next().and_then(decide) {
            return rtl;
        }
        let line_start = TextSelector::line_range(&self.text, offset).start;
        for c in self.text.chars_at(line_start).take(256) {
            if c == '\n' {
                break;
            }
            if let Some(rtl) = decide(c) {
                return rtl;
            }
        }
        false
    }

    /// Select the word at the given offset on double-click.
    ///
    /// The offset is the UTF-8 offset.
    pub(super) fn select_word(&mut self, offset: usize, _: &mut Window, cx: &mut Context<Self>) {
        // A masked value renders as one unbroken run of mask characters, so it
        // has no word boundaries to select by. Take all of it instead, rather
        // than let the selection highlight reveal where the words are.
        let range = if self.masked {
            0..self.text.len()
        } else {
            let Some(range) = TextSelector::word_range(&self.text, offset) else {
                return;
            };
            range
        };

        self.undo_manager.break_transaction_coalescing();
        self.selections.remove_all_but_active();
        self.set_selection(range.start, range.end);
        self.selected_unit = Some(SelectionUnit {
            range: *self.active_selection(),
            kind: SelectionUnitKind::Word,
        });
        cx.notify()
    }

    /// Select the line at the given offset on triple-click.
    ///
    /// The offset is the UTF-8 offset.
    pub(super) fn select_line(&mut self, offset: usize, _: &mut Window, cx: &mut Context<Self>) {
        let range = TextSelector::line_range(&self.text, offset);
        self.undo_manager.break_transaction_coalescing();
        self.selections.remove_all_but_active();
        self.set_selection(range.start, range.end);
        self.selected_unit = Some(SelectionUnit {
            range: *self.active_selection(),
            kind: SelectionUnitKind::Line,
        });
        cx.notify()
    }

    /// Moves `offset` past the unit a double or triple click selected out to
    /// the far edge of the word or line there, so a drag extends by whole units.
    pub(super) fn snap_to_selected_unit(&self, offset: usize) -> usize {
        let Some(selected) = self.selected_unit else {
            return offset;
        };
        let forward = offset > selected.range.end;
        if !forward && offset >= selected.range.start {
            return offset;
        }
        match selected.kind {
            SelectionUnitKind::Word => {
                // Going forward, the pointer has passed the character before it.
                let at = if forward {
                    self.text.clip_offset(offset - 1, Bias::Left)
                } else {
                    offset
                };
                TextSelector::word_range(&self.text, at)
                    .map_or(offset, |word| if forward { word.end } else { word.start })
            }
            SelectionUnitKind::Line => {
                let line = TextSelector::line_range(&self.text, offset);
                if forward { line.end } else { line.start }
            }
        }
    }
}

struct TextSelector;
impl TextSelector {
    /// Select a line in the given text at the specified offset.
    ///
    /// The offset is the UTF-8 offset.
    ///
    /// Returns the start and end offsets of the selected line.
    pub(crate) fn line_range(text: &Rope, offset: usize) -> Range<usize> {
        let offset = text.clip_offset(offset, Bias::Left);
        let row = text.offset_to_point(offset).row;
        let start = text.line_start_offset(row);
        let end = text.line_end_offset(row);

        start..end
    }

    /// Select a word in the given text at the specified offset.
    ///
    /// The offset is the UTF-8 offset.
    ///
    /// Returns the start and end offsets of the selected word.
    pub(crate) fn word_range(text: &Rope, offset: usize) -> Option<Range<usize>> {
        let mut offset = text.clip_offset(offset, Bias::Left);
        if offset == text.len() {
            // A click past the last character, as on a Latin word or number that
            // ends a right-to-left paragraph, selects the word ending there.
            let last = text
                .chars_at(offset)
                .reversed()
                .next()
                .filter(|c| !matches!(c, '\n' | '\r'))?;
            offset -= last.len_utf8();
        }
        let char = text.char_at(offset)?;

        let end = offset + char.len_utf8();
        let prev_chars = text.chars_at(offset).reversed().take(128);
        let next_chars = text.chars_at(end).take(128);
        Some(word_range_from_chars(offset, char, prev_chars, next_chars))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ropey::Rope;

    #[test]
    fn test_word_range() {
        use indoc::indoc;

        let rope = Rope::from(indoc! {
            r#"
            test text:
            abcde 中文🎉 test
            hello[()]
            test_connector ____
            Rope
            rök
            grande île
            "#
        });

        let tests = vec![
            (0, 0, Some("test")),
            (0, 4, Some(" ")),
            (1, 0, Some("abcde")),
            (1, 4, Some("abcde")),
            (1, 5, Some(" ")),
            (1, 6, Some("中")),
            (1, 9, Some("文")),
            (1, 13, Some("🎉")),
            (1, 20, Some("test")),
            (2, 5, Some("[")),
            (2, 6, Some("(")),
            (2, 7, Some(")")),
            (2, 8, Some("]")),
            (3, 5, Some("test_connector")),
            (3, 14, Some(" ")),
            (3, 16, Some("____")),
            (4, 0, Some("Rope")),
            (5, 0, Some("rök")),
            (6, 8, Some("île")),
        ];

        for (line, column, expected) in tests {
            let line_start_offset = rope.line_start_offset(line);
            let offset = line_start_offset + column;
            let range = TextSelector::word_range(&rope, offset);

            let actual = range.map(|r| rope.slice(r).to_string());
            let expect = expected.map(|s| s.to_string());
            assert_eq!(actual, expect, "line {}, column {}", line, column);
        }
    }

    #[test]
    fn test_word_range_rtl() {
        for &(text, clicked, expected) in crate::text_boundary::tests::RTL_WORD_CASES {
            let rope = Rope::from(text);
            let offset = clicked.map_or(text.len(), |clicked| text.find(clicked).unwrap());
            let actual = TextSelector::word_range(&rope, offset).map(|r| rope.slice(r).to_string());
            assert_eq!(actual.as_deref(), expected, "{text:?} at {offset}");
        }
    }

    #[test]
    fn test_line_range() {
        let rope = Rope::from("first line\nsecond line\nthird");
        let tests = vec![
            (0, 0, "first line"),
            (0, 5, "first line"),
            (1, 3, "second line"),
            (2, 1, "third"),
        ];

        for (line, column, expected) in tests {
            let line_start_offset = rope.line_start_offset(line);
            let offset = line_start_offset + column;
            let range = TextSelector::line_range(&rope, offset);

            let actual = rope.slice(range).to_string();
            assert_eq!(actual, expected, "line {}, column {}", line, column);
        }
    }
}
