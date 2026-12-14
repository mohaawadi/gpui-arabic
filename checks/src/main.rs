//! Arabic behaviour checks for GPUI: real text shaping and a test window, nothing on screen.
//! Each check prints one line, `CHECK <id> pass|fail <detail>`; the exit code is 0 when all pass.
//!
//! The text system: CoreText on macOS; with `cosmic` (and on any other system) cosmic-text, the
//! one of Linux and the browser, which orders a right-to-left line's glyphs differently. Its ids
//! are printed `cosmic:<id>`.
//!
//! `../upgrade.sh` builds this twice: against the crates as published (has upstream fixed
//! Arabic?) and with this repository's patches (all must pass). So it uses only API the
//! published crates have too, and describes what a user sees, not how the patches do it.
//!
//! With `real` (macOS) the checks click in a real window instead, through GPUI Kit's driver
//! (`real.rs`); their ids are printed `real:<id>`.
//!
//! `cargo run -p arabic-checks`, `cargo run -p arabic-checks -- cosmic`,
//! `cargo run -p arabic-checks -- real`

use gpui_kit::component::input::{Input, InputState, Position};
use gpui_kit::*;
use std::{borrow::Cow, sync::Arc};

#[cfg(target_os = "macos")]
mod real;

/// The font that showed the mark bug (tanween drawn inside the alef).
const FONT: &[u8] = include_bytes!("../../example/assets/fonts/BalooBhaijaan2-Medium.ttf");
const FONT_FAMILY: &str = "Baloo Bhaijaan 2";

/// The sentence the arrows got stuck in (Arabic with digits and English words inside).
const MIXED: &str = "ولدي الصغير لديه ٢ macbook air 2 و bike 2";

type Check = Result<(), String>;

fn main() {
    let cosmic = match std::env::args().nth(1).as_deref() {
        None => !cfg!(target_os = "macos"),
        Some("cosmic") => true,
        #[cfg(target_os = "macos")]
        Some("real") => report("real:", &real::checks()),
        #[cfg(target_os = "macos")]
        Some("real-window") => {
            real::app();
            return;
        }
        Some(other) => panic!("unknown mode {other:?}: none (CoreText on macOS), `cosmic` or `real` (macOS)"),
    };
    let mut cx = TestAppContext::build_with_text_system(TestDispatcher::new(0), None, text_system(cosmic));
    cx.update(|cx| {
        // Before init, which looks for a monospace font: with no system fonts (cosmic) this
        // one is the fallback.
        cx.text_system().add_fonts(vec![Cow::Borrowed(FONT)]).expect("font");
        gpui_kit::init(cx);
        if cosmic {
            // No system fonts there: every text in the font of the checks.
            let theme = gpui_kit::component::theme::Theme::global_mut(cx);
            theme.font_family = FONT_FAMILY.into();
            theme.mono_font_family = FONT_FAMILY.into();
        }
    });

    // (id, what the user sees)
    let checks: Vec<(&str, &str, Check)> = vec![
        ("caret-arabic", "caret moves leftward through Arabic text", text(&mut cx, caret_arabic)),
        ("click-arabic", "a click in Arabic text puts the caret where clicked", text(&mut cx, click_arabic)),
        ("digits-in-arabic", "caret between two digits inside Arabic text", text(&mut cx, digits_in_arabic)),
        ("mark-with-letter", "no caret stop between a letter and its shadda", text(&mut cx, mark_with_letter)),
        ("mark-height", "tanween drawn above the alef, not inside it", text(&mut cx, mark_height)),
        ("trailing-space-rtl", "a typed space after Arabic text sits on its left", text(&mut cx, trailing_space)),
        ("arrows-mixed", "Left/Right move the caret that way on screen in mixed text", arrows_mixed(&mut cx)),
        ("word-move-arabic", "Alt+Right passes one Arabic word on screen", word_move(&mut cx)),
        ("double-click-word", "a double-click selects the whole Arabic word", double_click_word(&mut cx)),
        ("shift-select-arabic", "Shift+Left selects letters in reading order", shift_select(&mut cx)),
    ];

    report(if cosmic { "cosmic:" } else { "" }, &checks);
}

/// Prints one line per check and exits: 0 when all pass.
fn report(prefix: &str, checks: &[(&str, &str, Check)]) -> ! {
    let mut failed = 0;
    for (id, what, result) in checks {
        match result {
            Ok(()) => println!("CHECK {prefix}{id} pass {what}"),
            Err(why) => {
                failed += 1;
                println!("CHECK {prefix}{id} fail {what}: {why}");
            }
        }
    }
    std::process::exit(if failed == 0 { 0 } else { 1 });
}

/// CoreText (macOS), or cosmic-text with no system fonts, as in the browser.
fn text_system(cosmic: bool) -> Arc<dyn PlatformTextSystem> {
    #[cfg(target_os = "macos")]
    if !cosmic {
        return Arc::new(gpui_platform_apple::AppleTextSystem::new());
    }
    let _ = cosmic;
    Arc::new(Cosmic(gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts(FONT_FAMILY)))
}

/// cosmic-text as in the browser: a family it does not have (the theme's monospace font, the
/// window's default) becomes the font of the checks, as the browser gives it one of its own.
struct Cosmic(gpui_renderer_wgpu::CosmicTextSystem);

impl PlatformTextSystem for Cosmic {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        self.0.add_fonts(fonts)
    }
    fn all_font_names(&self) -> Vec<String> {
        self.0.all_font_names()
    }
    fn font_id(&self, descriptor: &Font) -> Result<FontId> {
        self.0.font_id(descriptor).or_else(|_| self.0.font_id(&font(FONT_FAMILY)))
    }
    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.0.font_metrics(font_id)
    }
    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        self.0.typographic_bounds(font_id, glyph_id)
    }
    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.0.advance(font_id, glyph_id)
    }
    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.0.glyph_for_char(font_id, ch)
    }
    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.0.glyph_raster_bounds(params)
    }
    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.0.rasterize_glyph(params, raster_bounds)
    }
    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        self.0.layout_line(text, font_size, runs)
    }
    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.0.recommended_rendering_mode(font_id, font_size)
    }
}

// ---- text layout (gpui, gpui_platform_apple) -----------------------------------------------

/// Runs a layout check in a test window, where the text system lives.
fn text(cx: &mut TestAppContext, check: fn(&mut Window) -> Check) -> Check {
    let window = cx.open_window(size(px(600.), px(200.)), |_, _| EmptyView);
    window.update(cx, |_, window, _| check(window)).map_err(|e| e.to_string())?
}

fn shape(window: &mut Window, text: &str, family: Option<&str>) -> ShapedLine {
    let mut style = window.text_style();
    if let Some(family) = family {
        style.font_family = family.to_string().into();
    }
    let runs = [style.to_run(text.len())];
    window.text_system().shape_line(text.to_string().into(), px(20.), &runs, None)
}

/// Byte offsets of every character boundary, 0 ..= len.
fn boundaries(text: &str) -> Vec<usize> {
    text.char_indices().map(|(i, _)| i).chain([text.len()]).collect()
}

fn xs(line: &ShapedLine, text: &str) -> Vec<f32> {
    boundaries(text).into_iter().map(|i| round(line.x_for_index(i))).collect()
}

fn round(x: Pixels) -> f32 {
    (f32::from(x) * 10.).round() / 10.
}

fn caret_arabic(window: &mut Window) -> Check {
    let text = "مرحبا";
    let xs = xs(&shape(window, text, None), text);
    if xs.windows(2).all(|p| p[1] < p[0]) {
        Ok(())
    } else {
        Err(format!("caret x at each letter boundary, start to end: {xs:?} (must fall)"))
    }
}

fn click_arabic(window: &mut Window) -> Check {
    let text = "مرحبا بالعالم";
    let line = shape(window, text, None);
    let wrong: Vec<String> = boundaries(text)
        .into_iter()
        .filter_map(|i| {
            let got = line.closest_index_for_x(line.x_for_index(i));
            (got != i).then(|| format!("{i}->{got}"))
        })
        .collect();
    let right_edge = line.closest_index_for_x(line.width - px(0.5));
    if wrong.is_empty() && right_edge == 0 {
        Ok(())
    } else {
        Err(format!("click at the caret's x of index -> index: {wrong:?}; right edge -> {right_edge} (must be 0)"))
    }
}

fn digits_in_arabic(window: &mut Window) -> Check {
    let text = "العدد 12 هنا";
    let one = text.find('1').unwrap();
    let line = shape(window, text, None);
    let (a, b, c) = (
        round(line.x_for_index(one)),
        round(line.x_for_index(one + 1)),
        round(line.x_for_index(one + 2)),
    );
    if a < b && b < c {
        Ok(())
    } else {
        Err(format!("caret x before 1, between, after 2: {a}, {b}, {c} (must rise)"))
    }
}

fn mark_with_letter(window: &mut Window) -> Check {
    let text = "أمّي"; // alef hamza, meem, shadda, yeh
    let between = text.find('\u{651}').unwrap(); // after the meem, before its shadda
    let line = shape(window, text, None);
    let width = f32::from(line.width);
    let mut x = 0.;
    while x <= width {
        if line.closest_index_for_x(px(x)) == between {
            return Err(format!("a click at x {x:.2} puts the caret between the meem and its shadda"));
        }
        x += 0.25;
    }
    if round(line.x_for_index(between)) != round(line.x_for_index(between + 2)) {
        return Err("the caret has its own place between the meem and its shadda".into());
    }
    Ok(())
}

fn mark_height(window: &mut Window) -> Check {
    let text = "اً"; // alef, fathatan
    let line = shape(window, text, Some(FONT_FAMILY));
    let glyphs: Vec<_> = line.runs.iter().flat_map(|r| r.glyphs.iter()).collect();
    // Told apart by glyph id, not index: cosmic-text gives a mark its letter's index.
    let alone = shape(window, "ا", Some(FONT_FAMILY));
    let alef_id = alone.runs.iter().flat_map(|r| r.glyphs.iter()).next().ok_or("no alef glyph")?.id;
    let alef = glyphs.iter().find(|g| g.id == alef_id).ok_or("no alef glyph")?;
    let mark = glyphs.iter().find(|g| g.id != alef_id).ok_or("no tanween glyph")?;
    // Screen y grows downward: a mark the font raises must have a smaller y than its letter.
    if mark.position.y < alef.position.y {
        Ok(())
    } else {
        Err(format!(
            "tanween y {} vs alef y {} (the font raises it: must be smaller)",
            round(mark.position.y),
            round(alef.position.y)
        ))
    }
}

fn trailing_space(window: &mut Window) -> Check {
    let text = "مرحبا ";
    let line = shape(window, text, None);
    let min_x = line
        .runs
        .iter()
        .flat_map(|r| r.glyphs.iter())
        .map(|g| f32::from(g.position.x))
        .fold(f32::INFINITY, f32::min);
    let after_space = round(line.x_for_index(text.len()));
    let before_space = round(line.x_for_index(text.len() - 1));
    if min_x >= -0.01 && after_space < before_space {
        Ok(())
    } else {
        Err(format!(
            "leftmost glyph x {min_x:.1} (must be >= 0); caret before/after the space {before_space}/{after_space} (after must be left)"
        ))
    }
}

// ---- input fields (gpui-base, on top of the layout) ---------------------------------------

struct Field(Entity<InputState>);

impl Render for Field {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(Input::new(&self.0))
    }
}

/// A focused single-line field holding `text`, its caret at character `caret`.
fn field(cx: &mut TestAppContext, text: &str, caret: usize) -> (WindowHandle<Field>, Entity<InputState>) {
    let value = text.to_string();
    let window = cx.open_window(size(px(800.), px(80.)), move |window, cx| {
        Field(cx.new(|cx| InputState::new(window, cx).default_value(value)))
    });
    let state = window.update(cx, |field, _, _| field.0.clone()).unwrap();
    let utf16: usize = text.chars().take(caret).map(char::len_utf16).sum();
    cx.update_window(window.into(), |_, window, cx| {
        state.update(cx, |s, cx| s.set_cursor_position(Position::new(0, utf16 as u32), window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    (window, state)
}

fn press(cx: &mut TestAppContext, window: WindowHandle<Field>, keys: &str) {
    cx.simulate_keystrokes(window.into(), keys);
    cx.run_until_parked();
}

/// (caret byte offset, caret x on screen) after laying the window out.
fn caret(cx: &mut TestAppContext, window: WindowHandle<Field>, state: &Entity<InputState>) -> (usize, f32) {
    // Not `window.update`: that takes the root view, which drawing needs.
    cx.update_window(window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            let (cursor, value) = state.read_with(cx, |s, _| (s.cursor(), s.value().to_string()));
            let utf16: usize = value[..cursor].chars().map(char::len_utf16).sum();
            let x = state.update(cx, |s, cx| {
                s.bounds_for_range(utf16..utf16, Bounds::default(), window, cx)
                    .map(|b| round(b.origin.x))
            });
            (cursor, x.unwrap_or(f32::NAN))
        })
    .unwrap()
}

/// Presses `key` until the caret stops; every step must move it that way on screen. Returns
/// the number of steps and where it stopped. (At a boundary between directions, or inside a
/// ligature, two offsets share one place on screen: offsets are not counted, places are.)
fn walk(cx: &mut TestAppContext, window: WindowHandle<Field>, state: &Entity<InputState>, key: &str, to_right: bool) -> Result<(usize, f32), String> {
    let (mut at, mut x) = caret(cx, window, state);
    let mut steps = 0;
    for _ in 0..MIXED.len() * 2 {
        press(cx, window, key);
        let (next_at, next_x) = caret(cx, window, state);
        if next_at == at && next_x == x {
            return Ok((steps, x)); // stopped: the end of the line that way
        }
        if (next_x > x) != to_right || next_x == x {
            return Err(format!("{key} after {steps} steps: caret {at}->{next_at}, x {x}->{next_x}"));
        }
        (at, x, steps) = (next_at, next_x, steps + 1);
    }
    Err(format!("{key} never stopped"))
}

/// The caret's x at every character boundary of the field, as the field places it.
fn caret_places(cx: &mut TestAppContext, window: WindowHandle<Field>, state: &Entity<InputState>) -> Vec<f32> {
    cx.update_window(window.into(), |_, window, cx| {
        window.draw(cx).clear(cx);
        let mut utf16 = vec![0];
        for ch in MIXED.chars() {
            utf16.push(utf16.last().unwrap() + ch.len_utf16());
        }
        utf16
            .into_iter()
            .filter_map(|u| {
                state.update(cx, |s, cx| s.bounds_for_range(u..u, Bounds::default(), window, cx))
            })
            .map(|b| round(b.origin.x))
            .collect()
    })
    .unwrap()
}

fn arrows_mixed(cx: &mut TestAppContext) -> Check {
    let (window, state) = field(cx, MIXED, MIXED.chars().count());
    let places = caret_places(cx, window, &state);
    let left_edge = places.iter().copied().fold(f32::INFINITY, f32::min);
    let right_edge = places.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    // To the left edge, then all the way right, then all the way back.
    let (_, x) = walk(cx, window, &state, "left", false)?;
    if (x - left_edge).abs() > 1. {
        return Err(format!("Left stopped at x {x}, the line's left edge is {left_edge}"));
    }
    let (steps, x) = walk(cx, window, &state, "right", true)?;
    if (x - right_edge).abs() > 1. {
        return Err(format!("Right stopped at x {x}, the line's right edge is {right_edge}"));
    }
    let chars = MIXED.chars().count();
    if steps * 10 < chars * 9 {
        return Err(format!("Right crossed the line in {steps} steps for {chars} characters"));
    }
    let (_, x) = walk(cx, window, &state, "left", false)?;
    if (x - left_edge).abs() > 1. {
        return Err(format!("Left (back) stopped at x {x}, the line's left edge is {left_edge}"));
    }
    Ok(())
}

fn word_move(cx: &mut TestAppContext) -> Check {
    let text = "مرحبا بالعالم الجميل";
    let (window, state) = field(cx, text, text.chars().count());
    // The word move is Alt+Right on macOS, Ctrl+Right elsewhere (gpui-base's key bindings).
    press(cx, window, if cfg!(target_os = "macos") { "alt-right" } else { "ctrl-right" });
    let (at, _) = caret(cx, window, &state);
    let expected = text.find("الجميل").unwrap();
    if at == expected {
        Ok(())
    } else {
        Err(format!("from the end, Alt+Right put the caret at byte {at} (the last word starts at {expected})"))
    }
}

fn double_click_word(cx: &mut TestAppContext) -> Check {
    // One word only, clicked in its middle: wherever the click lands, the word is the answer.
    let text = "بالعالم";
    let (window, state) = field(cx, text, 0);
    let bounds: Vec<Bounds<Pixels>> = cx
        .update_window(window.into(), |_, window, cx| {
            window.draw(cx).clear(cx);
            [0, text.encode_utf16().count()]
                .into_iter()
                .filter_map(|u| state.update(cx, |s, cx| s.bounds_for_range(u..u, Bounds::default(), window, cx)))
                .collect()
        })
        .unwrap();
    let [start, end] = bounds[..] else { return Err("no caret bounds".into()) };
    let position = point(
        (start.origin.x + end.origin.x) / 2.,
        start.origin.y + start.size.height / 2.,
    );
    let mut vcx = VisualTestContext::from_window(window.into(), cx);
    for click_count in [1, 2] {
        let button = MouseButton::Left;
        vcx.simulate_event(MouseDownEvent { button, position, click_count, ..Default::default() });
        vcx.simulate_event(MouseUpEvent { button, position, click_count, ..Default::default() });
    }
    let selected = state.read_with(cx, |s, _| s.selected_range());
    if selected == (0..text.len()) {
        Ok(())
    } else {
        Err(format!("a double-click in «{text}» selected bytes {selected:?} (must be 0..{})", text.len()))
    }
}

fn shift_select(cx: &mut TestAppContext) -> Check {
    let text = "مرحبا بالعالم";
    let (window, state) = field(cx, text, 0);
    press(cx, window, "shift-left shift-left shift-left");
    let selected = state.read_with(cx, |s, _| s.selected_range());
    let expected = 0..text.char_indices().nth(3).unwrap().0;
    if selected == expected {
        Ok(())
    } else {
        Err(format!("three Shift+Left from the start selected {selected:?} (must be {expected:?})"))
    }
}
