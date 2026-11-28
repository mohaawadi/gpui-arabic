//! Phase-1 spike: does GPUI render and edit Arabic (RTL, mixed text) well enough?
use gpui_kit::{
    component::{
        input::{Input, InputEvent, InputState, Textarea, TextareaState},
        label::Label,
    },
    *,
};

/// True when the first strong letter of `text` is right-to-left (Arabic, Hebrew, ...).
/// Digits, punctuation, spaces and emoji are neutral and skipped (UAX #9, rules P2/P3).
fn starts_rtl(text: &str) -> bool {
    for ch in text.chars() {
        let c = ch as u32;
        if matches!(c, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF) {
            return true;
        }
        if ch.is_alphabetic() {
            return false;
        }
    }
    false
}

struct Spike {
    single: Entity<InputState>,
    multi: Entity<TextareaState>,
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let single = cx.new(|cx| {
                InputState::new(window, cx)
                    .placeholder("اكتب ردّاً هنا")
                    .default_value("مرحبا! كيف أحمّل لعبة قفزون على iPhone؟")
            });
        // Re-render on every edit so the field's alignment follows its first strong letter.
        cx.subscribe_in(&single, window, |_, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })
        .detach();
        Self {
            single,
            multi: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .default_value("السلام عليكم،\nشكراً لتواصلكم مع KAFZOON (قفزون) 🎈\nاللعبة للأعمار 3-7 سنوات.")
            }),
        }
    }
}

impl Render for Spike {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rtl = starts_rtl(&self.single.read(cx).value());
        let field = Input::new(&self.single);
        let field = if rtl { field.text_right() } else { field.text_left() };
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
            .child(div().font_family("Baloo Bhaijaan 2").text_size(px(28.)).child("قفزون — بالونات الحروف · أَسَد رُوبُوت 🎈"))
            .child(div().font_family("Baloo Bhaijaan 2").text_size(px(28.)).child("قفزون قرد قمر فيل فأر"))
            .child(div().w(px(520.)).child(field))
            .child(div().w(px(520.)).h(px(140.)).child(Textarea::new(&self.multi)))
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);
        cx.text_system()
            .add_fonts(vec![std::borrow::Cow::Borrowed(include_bytes!("../../../assets/fonts/BalooBhaijaan2-Medium.ttf").as_slice())])
            .expect("font");
        // Baloo Bhaijaan 2 is the app font everywhere (labels, inputs, tables).
        gpui_kit::component::theme::Theme::global_mut(cx).font_family = "Baloo Bhaijaan 2".into();
        gpui_kit::open_window(
            WindowOptions::default(),
            cx,
            |window, cx| cx.new(|cx| Spike::new(window, cx)),
        )
        .expect("failed to open window");
        cx.activate(true);
    });
}
