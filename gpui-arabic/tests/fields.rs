//! Fields in a window without a screen: an empty field starts on its placeholder's side, and
//! `hide_placeholder_on_focus` takes the placeholder away only while the field has the focus.
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{base::Root, prelude::*, px, size, Context, Entity, TestAppContext, TextAlign, Window};

struct Form {
    field: Entity<InputState>,
    other: Entity<InputState>,
}

impl Render for Form {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        gpui_kit::div()
            .size_full()
            .flex()
            .flex_col()
            .gap_4()
            .p_4()
            .child(gpui_arabic::aligned_input(&self.field, cx).id("field").w(px(300.)))
            .child(Input::new(&self.other).id("other").w(px(300.)))
    }
}

/// A window with a field (this placeholder, its placeholder hidden while it has the focus)
/// and another field to take the focus from it.
fn form(cx: &mut TestAppContext, placeholder: &'static str) -> (gpui_kit::WindowHandle<Root>, Entity<Form>) {
    cx.update(gpui_kit::init);
    let mut form = None;
    let window = cx.open_window(size(px(400.), px(200.)), |window, cx| {
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        gpui_arabic::hide_placeholder_on_focus(&field, window, cx);
        let other = cx.new(|cx| InputState::new(window, cx));
        let view = cx.new(|_| Form { field, other });
        form = Some(view.clone());
        Root::new(view, window, cx)
    });
    // Focus events come only to an active window.
    cx.update_window(window.into(), |_, window, _| window.activate_window()).unwrap();
    cx.run_until_parked();
    (window, form.unwrap())
}

/// Draws, then once more: focus events are sent with the frame after the focus moved, and
/// what they change shows in the frame after that.
fn draw(cx: &mut TestAppContext, window: gpui_kit::WindowHandle<Root>) {
    for _ in 0..2 {
        cx.update_window(window.into(), |_, window, cx| window.render_frame(cx)).unwrap();
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn an_arabic_placeholder_starts_at_the_right_and_hides_while_focused(cx: &mut TestAppContext) {
    let (window, form) = form(cx, "الصق رابطاً");
    let field = form.read_with(cx, |form, _| form.field.clone());
    let shown = |cx: &mut TestAppContext| {
        field.read_with(cx, |f, _| (f.presentation().placeholder().to_string(), f.presentation().text_align()))
    };
    draw(cx, window);
    // The keyboard is left to right here (no gpui_arabic::init): the hint still starts at the right.
    assert_eq!(shown(cx), ("الصق رابطاً".to_string(), TextAlign::Right));

    cx.update_window(window.into(), |_, window, cx| window.click("field", cx)).unwrap();
    draw(cx, window);
    // Focused and empty: no hint, the caret on the keyboard's side.
    assert_eq!(shown(cx), (String::new(), TextAlign::Left));

    cx.update_window(window.into(), |_, window, cx| window.input("https://youtu.be/x", cx)).unwrap();
    draw(cx, window);
    assert_eq!(shown(cx), (String::new(), TextAlign::Left));

    cx.update_window(window.into(), |_, window, cx| window.click("other", cx)).unwrap();
    draw(cx, window);
    // The focus left: the hint is back (shown again once the field is empty).
    assert_eq!(shown(cx).0, "الصق رابطاً");
}

#[gpui_kit::test]
fn a_latin_placeholder_starts_at_the_left(cx: &mut TestAppContext) {
    let (window, form) = form(cx, "Paste a link");
    let field = form.read_with(cx, |form, _| form.field.clone());
    draw(cx, window);
    assert_eq!(field.read_with(cx, |f, _| f.presentation().text_align()), TextAlign::Left);
}
