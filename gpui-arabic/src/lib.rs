//! Arabic and other right-to-left text in GPUI Kit apps.
//!
//! The fixes inside GPUI itself (caret, selection, clicks, wrapping, marks, arrows, word
//! moves) are in the patched crates of this repository (`gpui-pre`, `gpui-pre-apple`,
//! `gpui-base`). An app puts them in place with `[patch.crates-io]` in its own `Cargo.toml`
//! (see the README); this crate cannot do that for it. What it adds on top:
//!
//! - [`init`]: follow the chosen keyboard, so a line with no letter yet (empty, digits,
//!   emoji) typed with the Arabic keyboard starts at the right.
//! - [`first_strong`], [`starts_rtl`], [`field_is_rtl`]: the direction of a text.
//! - [`text_block`], [`aligned_input`], [`TextDirectionExt::text_dir`]: paragraphs and
//!   fields aligned to their own text.
//! - [`keyboard`]: the language of the chosen keyboard (macOS).

mod direction;
pub mod keyboard;

pub use direction::{first_strong, starts_rtl};

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;
use std::time::Duration;

/// How often [`init`] checks the keyboard: switching it sends the app no event.
const KEYBOARD_CHECK: Duration = Duration::from_millis(400);

/// Call once at startup, after `gpui_kit::init`. Reads the chosen keyboard now and then a
/// few times a second; when its direction changes, the windows redraw. Text areas start a
/// paragraph with no letter yet on the keyboard's side, and [`keyboard_rtl`],
/// [`field_is_rtl`] and [`aligned_input`] follow it.
pub fn init(cx: &mut App) {
    base::set_neutral_paragraph_rtl(keyboard::keyboard_is_rtl(), cx);
    if cfg!(not(target_os = "macos")) {
        return; // no keyboard detection elsewhere yet: it stays left to right
    }
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(KEYBOARD_CHECK).await;
        // On the main thread, where this future runs (the Text Input Sources API wants it).
        // Redraws only when the direction changed.
        cx.update(|cx| base::set_neutral_paragraph_rtl(keyboard::keyboard_is_rtl(), cx));
    })
    .detach();
}

/// Whether the chosen keyboard types a right-to-left language, as last seen by [`init`]
/// (without `init`: false).
pub fn keyboard_rtl(cx: &App) -> bool {
    base::neutral_paragraph_is_rtl(cx)
}

/// The side a field with this text should start on, as in Apple's own fields: the
/// direction of its first strong letter; while it has none (empty, digits, emoji), the
/// direction of the chosen keyboard.
pub fn field_is_rtl(text: &str, cx: &App) -> bool {
    first_strong(text).unwrap_or_else(|| keyboard_rtl(cx))
}

/// Text alignment by direction, for any element: right for right-to-left.
pub trait TextDirectionExt: Styled + Sized {
    fn text_dir(self, rtl: bool) -> Self {
        if rtl {
            self.text_right()
        } else {
            self.text_left()
        }
    }
}

impl<E: Styled> TextDirectionExt for E {}

/// A full-width paragraph aligned to its own direction: right when its first strong letter is
/// right to left; otherwise it keeps the alignment it inherits (left unless a parent changed it).
pub fn text_block(text: impl AsRef<str>) -> Div {
    let text = text.as_ref();
    let block = div().w_full().child(text.to_string());
    if starts_rtl(text) { block.text_right() } else { block }
}

/// A single-line input aligned to what is typed in it (see [`field_is_rtl`]). For the
/// alignment to follow the typing, re-render the view on `InputEvent::Change`.
pub fn aligned_input(state: &Entity<InputState>, cx: &App) -> Input {
    let rtl = field_is_rtl(&state.read(cx).value(), cx);
    Input::new(state).text_dir(rtl)
}
