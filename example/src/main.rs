//! A window to try Arabic in GPUI with this repository's patches: labels with marks, a
//! single-line field that aligns to what is typed (or to the keyboard while it has no
//! letter), a text area, mixed Arabic / English text for the arrows and the selection.
//! `cargo run -p gpui-arabic-example`; in the browser: `example/web/serve.sh`.
#![cfg_attr(target_family = "wasm", no_main)]

use gpui_kit::{
    component::{
        input::{InputEvent, InputState, Textarea, TextareaState},
        label::Label,
    },
    *,
};

struct Example {
    single: Entity<InputState>,
    mixed: Entity<InputState>,
    multi: Entity<TextareaState>,
}

impl Example {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = |text: &str, window: &mut Window, cx: &mut Context<Self>| {
            let state = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("اكتب هنا")
                    .default_value(text.to_string())
            });
            // Re-render on every edit so the field's alignment follows its first strong letter.
            cx.subscribe_in(&state, window, |_, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            })
            .detach();
            state
        };
        Self {
            single: field("مرحبا! كيف أحمّل لعبة قفزون على iPhone؟", window, cx),
            mixed: field("ولدي الصغير لديه ٢ macbook air 2 و bike 2", window, cx),
            multi: cx.new(|cx| {
                TextareaState::new(window, cx).default_value(
                    "السلام عليكم،\nشكراً لتواصلكم مع KAFZOON (قفزون) 🎈\nاللعبة للأعمار 3-7 سنوات.",
                )
            }),
        }
    }
}

impl Render for Example {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keyboard = if gpui_arabic::keyboard_rtl(cx) { "عربية (من اليمين)" } else { "left to right" };
        div()
            .size_full()
            .p_6()
            .gap_4()
            .flex()
            .flex_col()
            .child(Label::new("قفزون — اختبار العربية"))
            .child(Label::new("أ ب ت ث ج ح خ د ذ ر ز س ش ص ض ط ظ ع غ ف ق ك ل م ن هـ و ي"))
            .child(Label::new("بالونات الحروف · Letter Bubbles · 3-7 سنوات 🎈"))
            .child(Label::new("حَرَكَات: أَسَد، رُوبُوت، صَارُوخ، غَيْمَة"))
            .child(div().text_size(px(28.)).child("قفزون — بالونات الحروف · أَسَد رُوبُوت 🎈"))
            .child(div().w(px(520.)).child(gpui_arabic::text_block(format!("لوحة المفاتيح: {keyboard}"))))
            .child(div().w(px(520.)).child(gpui_arabic::aligned_input(&self.single, cx)))
            .child(div().w(px(520.)).child(gpui_arabic::aligned_input(&self.mixed, cx)))
            .child(div().w(px(520.)).h(px(140.)).child(Textarea::new(&self.multi)))
    }
}

#[cfg(not(target_family = "wasm"))]
fn main() {
    run();
}

/// In the browser the page's script calls this once the module is loaded.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    gpui_kit::platform::web_init(); // panics and logs to the browser console
    run();
}

fn run() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        gpui_arabic::init(cx);
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(
                include_bytes!("../assets/fonts/BalooBhaijaan2-Medium.ttf").as_slice(),
            )])
            .expect("font");
        // An Arabic font with marks placed by the font (tanween, shadda) for the whole window.
        gpui_kit::component::theme::Theme::global_mut(cx).font_family = "Baloo Bhaijaan 2".into();
        // Opening a window is asynchronous since gpui-kit 0.13.
        let window = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| Example::new(window, cx))
        });
        cx.spawn(async move |_| {
            window.await.expect("failed to open window");
        })
        .detach();
        cx.activate(true);
    });
}
