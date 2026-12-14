use crate::input::display_map::VisualStep;
use crate::input::InputModeKind;
use gpui::{App, Context, Pixels, Point, Window};
use sum_tree::Bias;

use crate::input::{
    InputBaseState, MoveDown, MoveEnd, MoveHome, MoveLeft, MovePageDown, MovePageUp, MoveRight,
    MoveToEnd, MoveToNextWord, MoveToPreviousWord, MoveToStart, MoveUp, RopeExt as _,
    cursor::CursorSelection,
};

/// Whether plain Up on the first visual row and Down on the last go to the start
/// and end of the text, as in macOS text views. Elsewhere the caret stays put.
pub(super) const PLAIN_MOVE_REACHES_EDGE: bool = cfg!(target_os = "macos");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveDirection {
    Up,
    Down,
}

impl<M: InputModeKind> InputBaseState<M> {
    /// Compute the column anchor for the given `offset`. Wrap/fold-aware.
    pub(super) fn preferred_column_for(&self, offset: usize) -> Option<(Pixels, usize)> {
        self.preferred_column_for_with_affinity(offset, false)
    }

    /// Like [`Self::preferred_column_for`], but resolves an offset on a soft wrap
    /// boundary to the row the caret is drawn on.
    pub(super) fn preferred_column_for_with_affinity(
        &self,
        offset: usize,
        line_end_affinity: bool,
    ) -> Option<(Pixels, usize)> {
        let last_layout = self.last_layout.as_ref()?;
        let point = self.text.offset_to_point(offset);
        let line = last_layout.line(point.row)?;
        let pos = line.position_for_index(point.column, last_layout, line_end_affinity)?;
        Some((pos.x, point.column))
    }

    /// The line-end affinity that applies to `sel`. Only the active cursor
    /// carries one; every other cursor sits at the start of its row.
    pub(super) fn line_end_affinity_for(&self, sel: &CursorSelection) -> bool {
        sel.id == self.active_selection().id && self.cursor_line_end_affinity
    }

    /// The line-end affinity for a cursor known only by its offset. Cursors never share an
    /// offset, so this is the active cursor's affinity when `offset` is where it sits.
    pub(super) fn line_end_affinity_at(&self, offset: usize) -> bool {
        offset == self.cursor() && self.cursor_line_end_affinity
    }

    /// Called after moving the cursor. Updates the active selection's
    /// `column_anchor` if we know where the cursor now is.
    pub(super) fn update_preferred_column(&mut self) {
        let anchor =
            self.preferred_column_for_with_affinity(self.cursor(), self.cursor_line_end_affinity);
        self.active_selection_mut().column_anchor = anchor;
    }

    /// Move the cursor to the given offset.
    ///
    /// The offset is the UTF-8 offset.
    ///
    /// Ensure the offset use self.next_boundary or self.previous_boundary to get the correct offset.
    pub(crate) fn move_to(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        cx: &mut Context<Self>,
    ) {
        self.move_to_with_affinity(offset, direction, false, cx);
    }

    /// Like [`Self::move_to`], but also carries the caret's line-end affinity.
    ///
    /// A soft wrap boundary is one offset shared by the end of one visual line and the start of
    /// the next, so the offset alone cannot say where to draw the caret. Callers that resolved
    /// the offset from a visual position -- a click, a drag, a vertical move -- already know
    /// which of the two rows the user meant, and pass it here. Taking it in the same call as the
    /// move is what keeps the two from drifting apart.
    pub(crate) fn move_to_with_affinity(
        &mut self,
        offset: usize,
        direction: Option<MoveDirection>,
        line_end_affinity: bool,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        self.selections.remove_all_but_active();
        let offset = self.cursor_boundary(offset, Bias::Left);
        self.cursor_line_end_affinity = line_end_affinity;
        self.set_cursor_to(offset);
        self.scroll_to(offset, direction, cx);
        self.pause_blink_cursor(cx);
        self.update_preferred_column();
        M::hide_context_menu(self, cx);
        M::clear_inline_completion(self, cx);
        cx.notify()
    }

    /// Compute the target offset when moving a cursor at `offset` vertically by
    /// `move_lines`, honoring the remembered `column_anchor`. Wrap/fold-aware.
    ///
    /// Returns the new offset together with the line-end affinity the caret
    /// should carry there.
    pub(super) fn vertical_target(
        &self,
        offset: usize,
        column_anchor: Option<(Pixels, usize)>,
        line_end_affinity: bool,
        move_lines: isize,
    ) -> (usize, bool) {
        let Some(last_layout) = &self.last_layout else {
            return (offset, line_end_affinity);
        };

        // Start from the row the caret is drawn on, not the row the raw offset falls in: on a
        // soft wrap boundary those are two different rows.
        let mut display_point = self
            .display_map
            .offset_to_wrap_display_point_with_affinity(offset, line_end_affinity);

        // Convert wrap row → display row (skips folded rows), move, then convert back
        let current_display_row = self
            .display_map
            .wrap_row_to_display_row(display_point.row)
            .unwrap_or_else(|| {
                self.display_map
                    .nearest_visible_display_row(display_point.row)
            });
        let max_display_row = self.display_map.display_row_count().saturating_sub(1);
        // A spacer row holds no text: the caret steps past it.
        let target_display_row = self.display_map.text_display_row(
            current_display_row
                .saturating_add_signed(move_lines)
                .min(max_display_row),
            move_lines > 0,
        );
        let target_wrap_row = self
            .display_map
            .display_row_to_wrap_row(target_display_row)
            .unwrap_or(display_point.row);

        display_point.row = target_wrap_row;
        display_point.column = 0;
        let mut new_offset = self.display_map.wrap_display_point_to_offset(display_point);

        let column_anchor = column_anchor
            .or_else(|| self.preferred_column_for_with_affinity(offset, line_end_affinity));
        let mut new_affinity = false;
        if let Some((preferred_x, column)) = column_anchor {
            // Get display point again to update local_row.
            let mut next_display_point = self.display_map.offset_to_wrap_display_point(new_offset);
            next_display_point.column = 0;
            let next_point = self
                .display_map
                .wrap_display_point_to_point(next_display_point);
            let line_start_offset = self.text.line_start_offset(next_point.row);

            // If in visible range, prefer to use position to get column.
            if let Some(line) = last_layout.line(next_point.row) {
                if let Some((x, line_end_affinity)) = line.closest_index_for_position(
                    Point {
                        x: preferred_x,
                        y: next_display_point.local_row * last_layout.line_height,
                    },
                    last_layout,
                ) {
                    new_offset = line_start_offset + x;
                    // Landing on a wrap boundary means the preferred column pointed past the
                    // last glyph of the target row, so the caret stays on that row.
                    new_affinity = line_end_affinity;
                }
            } else {
                // Not in visible range, use column directly.
                let max_line_len = self.text.slice_line(next_point.row).len();
                new_offset = line_start_offset + column.min(max_line_len);
            }
        }

        (new_offset, new_affinity)
    }

    /// Extend to the document edge when there is no further visual row. Plain
    /// movement does the same only on macOS (see `PLAIN_MOVE_REACHES_EDGE`), but
    /// selection must reach the remaining text on the first or last row everywhere.
    pub(super) fn vertical_selection_target(
        &self,
        offset: usize,
        column_anchor: Option<(Pixels, usize)>,
        line_end_affinity: bool,
        move_lines: isize,
    ) -> (usize, bool) {
        let target = self.vertical_target(offset, column_anchor, line_end_affinity, move_lines);
        self.document_edge_past(offset, line_end_affinity, target, move_lines)
            .map_or(target, |edge| (edge, false))
    }

    /// The start (moving up) or end (moving down) of the document when a vertical
    /// move from `offset` to `target` stays on the same visual row.
    fn document_edge_past(
        &self,
        offset: usize,
        line_end_affinity: bool,
        target: (usize, bool),
        move_lines: isize,
    ) -> Option<usize> {
        self.last_layout.as_ref()?;
        let row = |offset, affinity| {
            self.display_map
                .offset_to_wrap_display_point_with_affinity(offset, affinity)
                .row
        };
        (row(offset, line_end_affinity) == row(target.0, target.1))
            .then(|| if move_lines < 0 { 0 } else { self.text.len() })
    }

    /// Move every cursor through `f`, which maps each selection to a
    /// `(new_offset, column_anchor, line_end_affinity)`, collapsing each to a
    /// cursor. Overlapping cursors are merged, then the standard post-move
    /// sequence runs. Only the active cursor's affinity is kept, see
    /// [`Self::move_to_with_affinity`].
    pub(super) fn move_all_cursors(
        &mut self,
        f: impl Fn(&Self, &CursorSelection) -> (usize, Option<(Pixels, usize)>, bool),
        direction: Option<MoveDirection>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.undo_manager.break_transaction_coalescing();
        let mut active_affinity = false;
        let new_selections: Vec<CursorSelection> = self
            .selections
            .iter()
            .map(|sel| {
                let (offset, anchor, line_end_affinity) = f(self, sel);
                if sel.id == self.active_selection().id {
                    active_affinity = line_end_affinity;
                }
                let mut new_sel = *sel;
                new_sel.place_at(self.cursor_boundary(offset, Bias::Left), anchor);
                new_sel
            })
            .collect();
        self.selections.replace_all(new_selections);
        self.selections.merge_overlapping();

        self.cursor_line_end_affinity = active_affinity;
        self.scroll_to(self.cursor(), direction, cx);
        self.pause_blink_cursor(cx);
        M::hide_context_menu(self, cx);
        M::clear_inline_completion(self, cx);
        cx.notify();
    }

    /// Move every cursor vertically by `move_lines`.
    ///
    /// When `collapse` is set, a non-empty selection first collapses to just
    /// outside its start (up) or end (down) before moving, otherwise the cursor
    /// offset is used. When `reach_document_edge` is set, a move with no further
    /// visual row goes to the start or end of the document.
    fn move_vertical(
        &mut self,
        move_lines: isize,
        collapse: bool,
        reach_document_edge: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_single_line() {
            return;
        }
        self.pause_blink_cursor(cx);

        let direction = if move_lines < 0 {
            MoveDirection::Up
        } else {
            MoveDirection::Down
        };

        self.move_all_cursors(
            move |s, sel| {
                let (effective, anchor, affinity) = if sel.is_empty() || !collapse {
                    (
                        sel.cursor_offset(),
                        sel.column_anchor,
                        s.line_end_affinity_for(sel),
                    )
                } else if move_lines < 0 {
                    let e = s.previous_boundary(sel.start.saturating_sub(1));
                    (e, s.preferred_column_for(e), false)
                } else {
                    let e = s.next_boundary(sel.end.saturating_sub(1));
                    let affinity = s.line_end_affinity_at(e);
                    (
                        e,
                        s.preferred_column_for_with_affinity(e, affinity),
                        affinity,
                    )
                };
                let anchor =
                    anchor.or_else(|| s.preferred_column_for_with_affinity(effective, affinity));
                let target = s.vertical_target(effective, anchor, affinity, move_lines);
                let edge = if reach_document_edge {
                    s.document_edge_past(effective, affinity, target, move_lines)
                } else {
                    None
                };
                let (offset, affinity) = edge.map_or(target, |edge| (edge, false));
                (offset, anchor, affinity)
            },
            Some(direction),
            window,
            cx,
        );
    }

    /// Whether Left and Right arrows are mirrored for the active caret: in a
    /// right-to-left paragraph Right moves back toward the start of the text.
    /// The paragraph direction comes from the first strongly directional
    /// character on the caret's line (Unicode bidi rules P2 and P3), so a line
    /// of numbers, dates or Latin words keeps the logical meaning even in a
    /// right-to-left layout. Deciding per line rather than per run keeps a
    /// repeated arrow moving across a run boundary instead of bouncing back.
    /// Source code stays left to right in any layout direction.
    pub(super) fn arrows_mirrored(&self, cx: &App) -> bool {
        if self.is_code_editor() {
            return false;
        }
        // KAFZOON Studio patch: the text under the caret decides too, so Arabic text is
        // mirrored and English text is not, in the same field, whatever the layout direction.
        (crate::LayoutDirection::global(cx).is_rtl()
            && self.line_is_rtl_at(self.active_selection().cursor_offset()))
            || self.cursor_in_rtl_run()
    }

    /// Where Left or Right (by one character, or with `word` by one word) takes the active
    /// caret on screen, in a line with right-to-left text. (KAFZOON Studio patch: logical moves
    /// jumped across, or got stuck at, the edges of an English word inside Arabic text.)
    ///
    /// - `None`: does not apply (the caret's line has no right-to-left text, several carets,
    ///   a code editor, a masked field); the logical move runs instead.
    /// - `Some(None)`: at the start or end of the text, nowhere to go.
    /// - `Some(Some(target))`: the new place.
    ///
    /// One character: the far edge of the cluster passed over. One word: spaces and
    /// punctuation are skipped, then one word is passed, to its far edge in the arrow's
    /// direction. At the end of a visual row the caret goes on to the next row in reading
    /// order.
    pub(super) fn visual_target(&self, to_right: bool, word: bool) -> Option<Option<VisualTarget>> {
        if self.is_code_editor() || self.masked || !self.selections.is_single() {
            return None;
        }
        let start = self.cursor();
        let (mut offset, mut upstream) = (start, self.bidi_affinity_at(start));
        let mut line_end_affinity = self.cursor_line_end_affinity;
        let (mut moved, mut in_word) = (false, false);
        for _ in 0..=self.text.len() {
            let (line_start, step) = match self.visual_step(offset, upstream, line_end_affinity, to_right) {
                Some(found) => found,
                None if moved => break,
                None => return None,
            };
            let VisualStep::Move(local, side) = step else {
                if moved {
                    break;
                }
                return Some(self.row_edge_target(line_start, step, to_right));
            };
            let next = line_start + local;
            if word {
                // The character passed over: before the new place when the caret sits after it.
                let passed = if side {
                    self.text.chars_at(next).reversed().next()
                } else {
                    self.text.char_at(next)
                };
                let is_word = passed.is_some_and(crate::text_boundary::is_word_char);
                if in_word && !is_word {
                    break;
                }
                in_word |= is_word;
            }
            (offset, upstream, line_end_affinity, moved) = (next, Some(side), false, true);
            if !word {
                break;
            }
        }
        Some(Some(VisualTarget { offset, upstream, line_end_affinity: false }))
    }

    /// Past the left or right end of a visual row: the next row in reading order (past the
    /// newline at the end of a paragraph), or nowhere at the start or end of the text.
    fn row_edge_target(&self, line_start: usize, edge: VisualStep, to_right: bool) -> Option<VisualTarget> {
        let VisualStep::Edge { row_start, row_end, first_row, last_row, para_rtl } = edge else {
            return None;
        };
        let (row_start, row_end) = (line_start + row_start, line_start + row_end);
        let target = |offset, line_end_affinity| VisualTarget { offset, upstream: None, line_end_affinity };
        if to_right != para_rtl {
            if row_end >= self.text.len() {
                None
            } else if last_row {
                Some(target(self.next_boundary(row_end), false))
            } else {
                Some(target(row_end, false))
            }
        } else if row_start == 0 {
            None
        } else if first_row {
            Some(target(self.previous_boundary(row_start), false))
        } else {
            Some(target(row_start, true))
        }
    }

    /// One step on screen from a caret at `offset` (with its side at a direction boundary):
    /// the start of its buffer line and the step, local to that line. `None` when its line has
    /// no right-to-left text or is not laid out.
    fn visual_step(
        &self,
        offset: usize,
        upstream: Option<bool>,
        line_end_affinity: bool,
        to_right: bool,
    ) -> Option<(usize, VisualStep)> {
        let last_layout = self.last_layout.as_ref()?;
        let row = self.text.offset_to_point(offset).row;
        let vi = last_layout.visible_buffer_lines.iter().position(|&l| l == row)?;
        let line_start = last_layout.visible_line_byte_offsets[vi];
        let step = last_layout.lines[vi].visual_neighbor(
            offset - line_start,
            line_end_affinity,
            upstream,
            to_right,
        )?;
        Some((line_start, step))
    }

    /// Left / Right / Alt+Left / Alt+Right on screen (see [`Self::visual_target`]) for a lone
    /// caret. Returns false where that does not apply: the logical move runs then.
    fn move_visually(
        &mut self,
        to_right: bool,
        word: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.active_selection().is_empty() {
            return false;
        }
        match self.visual_target(to_right, word) {
            None => false,
            Some(None) => {
                cx.propagate();
                true
            }
            Some(Some(target)) => {
                self.move_to_with_affinity(target.offset, None, target.line_end_affinity, cx);
                self.cursor_bidi_affinity = target.upstream.map(|side| (self.cursor(), side));
                true
            }
        }
    }

    /// Whether the line containing `offset` is a right-to-left paragraph.
    fn line_is_rtl_at(&self, offset: usize) -> bool {
        use unicode_bidi::{BidiClass, bidi_class};
        let offset = offset.min(self.text.len());
        let row = self.text.offset_to_point(offset).row;
        let start = self.text.line_start_offset(row);
        let end = self.text.line_end_offset(row).max(offset);
        self.text
            .slice(start..end)
            .to_string()
            .chars()
            .find_map(|c| match bidi_class(c) {
                BidiClass::R | BidiClass::AL => Some(true),
                BidiClass::L => Some(false),
                _ => None,
            })
            .unwrap_or(false)
    }

    pub(super) fn left(&mut self, _: &MoveLeft, window: &mut Window, cx: &mut Context<Self>) {
        if self.move_visually(false, false, cx) {
            return;
        }
        if self.arrows_mirrored(cx) {
            self.move_forward(window, cx);
        } else {
            self.move_backward(window, cx);
        }
    }

    pub(super) fn right(&mut self, _: &MoveRight, window: &mut Window, cx: &mut Context<Self>) {
        if self.move_visually(true, false, cx) {
            return;
        }
        if self.arrows_mirrored(cx) {
            self.move_backward(window, cx);
        } else {
            self.move_forward(window, cx);
        }
    }

    /// Moves every caret one character toward the start of the text.
    fn move_backward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // With a lone cursor at the very start there is nowhere to move.
        // Propagate the keystroke so an ancestor (e.g. a navigable command
        // palette) can act on it. This is harmless when nothing is bound there.
        // With multiple cursors the others can still move, so only the
        // single-cursor case propagates.
        if self.selections.is_single() && self.active_selection().is_empty() && self.cursor() == 0 {
            cx.propagate();
            return;
        }

        self.move_all_cursors(
            |s, sel| {
                let offset = if sel.is_empty() {
                    s.previous_boundary(sel.cursor_offset())
                } else {
                    sel.start
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
        // Moving back over a character: the caret sits before it. (KAFZOON Studio patch.)
        self.cursor_bidi_affinity = Some((self.cursor(), false));
    }

    /// Moves every caret one character toward the end of the text.
    fn move_forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Mirror `move_backward`: a lone cursor at the end of the text has nowhere to
        // move, so let the keystroke bubble to an ancestor.
        if self.selections.is_single()
            && self.active_selection().is_empty()
            && self.cursor() == self.text.len()
        {
            cx.propagate();
            return;
        }

        self.move_all_cursors(
            |s, sel| {
                let offset = if sel.is_empty() {
                    s.next_boundary(sel.cursor_offset())
                } else {
                    sel.end
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
        // Moving forward over a character: the caret sits after it. (KAFZOON Studio patch.)
        self.cursor_bidi_affinity = Some((self.cursor(), true));
    }

    pub(super) fn up(&mut self, action: &MoveUp, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        self.move_vertical(-1, true, PLAIN_MOVE_REACHES_EDGE, window, cx);
    }

    pub(super) fn down(&mut self, action: &MoveDown, window: &mut Window, cx: &mut Context<Self>) {
        if M::handle_context_menu_action(self, Box::new(action.clone()), window, cx) {
            return;
        }

        self.move_vertical(1, true, PLAIN_MOVE_REACHES_EDGE, window, cx);
    }

    pub(super) fn page_up(&mut self, _: &MovePageUp, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_single_line() {
            return;
        }

        let Some(last_layout) = &self.last_layout else {
            return;
        };

        let display_lines = (self.input_bounds.size.height / last_layout.line_height) as isize;
        self.move_vertical(-display_lines, false, false, window, cx);
    }

    pub(super) fn page_down(
        &mut self,
        _: &MovePageDown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_single_line() {
            return;
        }

        let Some(last_layout) = &self.last_layout else {
            return;
        };

        let display_lines = (self.input_bounds.size.height / last_layout.line_height) as isize;
        self.move_vertical(display_lines, false, false, window, cx);
    }

    pub(super) fn home(&mut self, _: &MoveHome, window: &mut Window, cx: &mut Context<Self>) {
        self.move_all_cursors(
            |s, sel| {
                let offset = s.start_of_line_at(sel.cursor_offset(), s.line_end_affinity_for(sel));
                (offset, s.preferred_column_for(offset), false)
            },
            Some(MoveDirection::Up),
            window,
            cx,
        );
    }

    pub(super) fn end(&mut self, _: &MoveEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.move_all_cursors(
            |s, sel| {
                let offset = s.end_of_line_at(sel.cursor_offset(), s.line_end_affinity_for(sel));
                // The caret belongs at the end of the visual row it is on.
                (offset, s.preferred_column_for(offset), true)
            },
            Some(MoveDirection::Down),
            window,
            cx,
        );
    }

    pub(super) fn move_to_start(
        &mut self,
        _: &MoveToStart,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.move_to(0, None, cx);
    }

    pub(super) fn move_to_end(&mut self, _: &MoveToEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), None, cx);
    }

    pub(super) fn move_to_previous_word(
        &mut self,
        _: &MoveToPreviousWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.move_visually(false, true, cx) {
            return;
        }
        let mirrored = self.arrows_mirrored(cx);
        self.move_all_cursors(
            move |s, sel| {
                let offset = if mirrored {
                    s.next_end_of_word_at(sel.cursor_offset())
                } else {
                    s.previous_start_of_word_at(sel.cursor_offset())
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
    }

    pub(super) fn move_to_next_word(
        &mut self,
        _: &MoveToNextWord,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.move_visually(true, true, cx) {
            return;
        }
        let mirrored = self.arrows_mirrored(cx);
        self.move_all_cursors(
            move |s, sel| {
                let offset = if mirrored {
                    s.previous_start_of_word_at(sel.cursor_offset())
                } else {
                    s.next_end_of_word_at(sel.cursor_offset())
                };
                (offset, s.preferred_column_for(offset), false)
            },
            None,
            window,
            cx,
        );
    }
}

/// Where an arrow key takes the caret on screen, see [`InputBaseState::visual_target`].
/// (KAFZOON Studio patch.)
pub(super) struct VisualTarget {
    pub(super) offset: usize,
    /// The caret's side at a direction boundary, see `cursor_bidi_affinity`.
    pub(super) upstream: Option<bool>,
    pub(super) line_end_affinity: bool,
}
