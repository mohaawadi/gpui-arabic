//! Clicks in a real window (macOS), through GPUI Kit's driver: `cargo run -p arabic-checks -- real`.
//!
//! This process starts itself again as the app (`real-window`, with `GPUI_KIT_DRIVER=stdin`): a
//! window with two Arabic fields, one aligned right, one left, and an English one. Then it
//! sweeps a click across each field from its right edge to its left; after each click it types
//! a marker, reads the field's text back through the driver to see where the caret was, and
//! deletes the marker. In Arabic text the caret must never go back toward the start as the
//! click moves left: from the start of the text at the right to its end at the left. The
//! English field is the control: there it goes from the end to the start.
//!
//! The driver sends the same mouse events a person's click makes, to the real window and its
//! real text system, so this tests the field's whole path from a click to the caret; the
//! layout check `click-arabic` asks the line layout alone. `REAL_DEBUG=1` prints where each
//! click put the caret.

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;
use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;

use crate::{Check, FONT, FONT_FAMILY};

/// The text of the Arabic fields: two words, so the sweep also crosses a space.
const TEXT: &str = "مرحبا بالعالم";
/// The text of the English field.
const ENGLISH: &str = "hello world";
/// What the sweep types to find the caret: neutral, so it does not change the text's direction.
const MARKER: char = '|';
/// The click moves this far between two clicks: more than the 4 px within which the driver
/// counts two quick clicks as a double-click (which selects a word); a letter is wider.
const STEP: f32 = 5.;
/// The field's inner margin, left out of the sweep: a click there does not move the caret, in
/// any text (GPUI Kit's field, not a question of direction).
const MARGIN: f32 = 14.;

// ---- the app ------------------------------------------------------------------------------

struct Fields {
    right: Entity<InputState>,
    left: Entity<InputState>,
    english: Entity<InputState>,
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_4()
            .gap_4()
            .flex()
            .flex_col()
            .font_family(FONT_FAMILY)
            .text_size(px(24.))
            .child(div().w(px(420.)).child(Input::new(&self.right).text_right()))
            .child(div().w(px(420.)).child(Input::new(&self.left).text_left()))
            .child(div().w(px(420.)).child(Input::new(&self.english)))
    }
}

/// The app the checks drive (`real-window`).
pub fn app() {
    application().run(|cx| {
        cx.text_system().add_fonts(vec![std::borrow::Cow::Borrowed(FONT)]).expect("font");
        gpui_kit::init(cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(480.), px(250.)), cx))),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| {
            let field = |text: &str, window: &mut Window, cx: &mut App| {
                let text = text.to_string();
                cx.new(|cx| InputState::new(window, cx).default_value(text))
            };
            let (right, left) = (field(TEXT, window, cx), field(TEXT, window, cx));
            let english = field(ENGLISH, window, cx);
            cx.new(|_| Fields { right, left, english })
        })
        .detach();
    });
}

// ---- the checks ---------------------------------------------------------------------------

/// The app, driven through its standard input and output.
struct Driver {
    child: Child,
    input: ChildStdin,
    replies: Receiver<String>,
}

impl Driver {
    fn start() -> Result<Self, String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut child = Command::new(exe)
            .arg("real-window")
            .env("GPUI_KIT_DRIVER", "stdin")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("starting the app: {e}"))?;
        let input = child.stdin.take().ok_or("no stdin")?;
        let output = child.stdout.take().ok_or("no stdout")?;
        let (send, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { child, input, replies })
    }

    /// Sends one command and returns its reply; an error when the driver refuses it.
    fn send(&mut self, command: &str) -> Result<Value, String> {
        writeln!(self.input, "{command}").map_err(|e| format!("{command}: {e}"))?;
        let line = match self.replies.recv_timeout(Duration::from_secs(30)) {
            Ok(line) => line,
            Err(RecvTimeoutError::Timeout) => return Err(format!("{command}: no reply in 30 s")),
            Err(RecvTimeoutError::Disconnected) => return Err(format!("{command}: the app quit")),
        };
        let reply: Value = serde_json::from_str(&line).map_err(|e| format!("{command}: {e}: {line}"))?;
        if reply["ok"] == true {
            Ok(reply)
        } else {
            Err(format!("{command}: {}", reply["error"]))
        }
    }
}

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = writeln!(self.input, "quit");
        std::thread::sleep(Duration::from_millis(200));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The checks of this mode, as (id, what the user sees, result).
pub fn checks() -> Vec<(&'static str, &'static str, Check)> {
    const RIGHT: (&str, &str) =
        ("click-sweep-right", "clicks across a right-aligned Arabic field put the caret where clicked");
    const LEFT: (&str, &str) =
        ("click-sweep-left", "clicks across a left-aligned Arabic field put the caret where clicked");
    let mut driver = match Driver::start() {
        Ok(driver) => driver,
        Err(why) => return [RIGHT, LEFT].map(|(id, what)| (id, what, Err(why.clone()))).into(),
    };
    // The English field first: when its clicks go wrong, the sweep itself does, and the
    // Arabic results mean nothing. Not a check of its own: it passes without the patches too,
    // and upgrade.sh would take it for a fix that is upstream.
    if let Err(why) = sweep(&mut driver, 2) {
        let why = format!("the English control fails, so the sweep does: {why}");
        return [RIGHT, LEFT].map(|(id, what)| (id, what, Err(why.clone()))).into();
    }
    vec![
        (RIGHT.0, RIGHT.1, sweep(&mut driver, 0)),
        (LEFT.0, LEFT.1, sweep(&mut driver, 1)),
    ]
}

/// The field `nth` (0, 1: Arabic, aligned right, left; 2: English): its bounds and its text.
fn field(driver: &mut Driver, nth: usize) -> Result<(f32, f32, f32, String), String> {
    let reply = driver.send(&format!("find role:textinput nth={nth}"))?;
    let element = &reply["elements"][0];
    let bounds = &element["bounds"];
    let number = |key: &str| bounds[key].as_f64().map(|v| v as f32).ok_or(format!("no {key} in {bounds}"));
    let value = element["value"].as_str().ok_or(format!("no value in {element}"))?.to_string();
    Ok((number("x")?, number("x")? + number("width")?, number("y")? + number("height")? / 2., value))
}

/// Clicks across field `nth` from right to left; returns the caret's character index after
/// each click, as (x, index).
fn caret_after_clicks(driver: &mut Driver, nth: usize) -> Result<Vec<(f32, usize)>, String> {
    let (left, right, y, value) = field(driver, nth)?;
    if value != text(nth) {
        return Err(format!("the field holds {value:?}"));
    }
    let mut found = Vec::new();
    let mut x = right - MARGIN;
    while x > left + MARGIN {
        driver.send(&format!("click {x} {y}"))?;
        driver.send(&format!("type {MARKER}"))?;
        let (_, _, _, value) = field(driver, nth)?;
        let index = value
            .chars()
            .position(|c| c == MARKER)
            .ok_or(format!("a click at x {x}, then typing: {value:?}"))?;
        driver.send("key backspace")?;
        found.push((x, index));
        x -= STEP;
    }
    Ok(found)
}

/// The text field `nth` holds.
fn text(nth: usize) -> &'static str {
    if nth == 2 { ENGLISH } else { TEXT }
}

fn sweep(driver: &mut Driver, nth: usize) -> Check {
    let mut found = caret_after_clicks(driver, nth)?;
    if std::env::var_os("REAL_DEBUG").is_some() {
        eprintln!("field {nth}: {found:?}");
    }
    let letters = text(nth).chars().count();
    // English reads the other way: as the click moves left, the caret moves toward the start.
    // Counted from the end, it must then behave like the Arabic: 0 at the right, rising.
    if nth == 2 {
        for f in &mut found {
            f.1 = letters - f.1;
        }
    }
    let backward: Vec<String> = found
        .windows(2)
        .filter(|pair| pair[1].1 < pair[0].1)
        .map(|pair| format!("x {} -> {}, x {} -> {}", pair[0].0, pair[0].1, pair[1].0, pair[1].1))
        .collect();
    let (first, last) = (found.first().map(|f| f.1), found.last().map(|f| f.1));
    let mut reached: Vec<usize> = found.iter().map(|f| f.1).collect();
    reached.dedup();
    if !backward.is_empty() {
        return Err(format!("the caret went back toward the start as the click moved left: {}", backward.join("; ")));
    }
    // The text's left end can touch the field's margin, which the sweep leaves out: the
    // leftmost click may land on the last letter rather than past it.
    if first != Some(0) || last.is_none_or(|last| last + 1 < letters) {
        return Err(format!(
            "rightmost click: caret {first:?} from the start of the text at the right (must be 0); leftmost: {last:?} (must be at least {})",
            letters - 1
        ));
    }
    if reached.len() <= letters / 2 {
        return Err(format!("the clicks reached only the caret places {reached:?}"));
    }
    Ok(())
}
