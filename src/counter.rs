use rune::{El, col, text, tok};

#[derive(Default)]
pub struct State {
    count: u64,
}

impl State {
    pub fn new(count: u64) -> Self {
        Self { count }
    }
}

pub fn view(state: &State, dark: bool) -> El {
    let theme = tok::theme(dark);
    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(theme.bg)
        .child(
            text(state.count.to_string())
                .font(tok::type_::TITLE)
                .color(theme.text),
        )
        .child(increment_button(
            theme,
            Some(|state: &mut State| state.count += 1),
        ))
}

pub fn increment_button<S: 'static>(theme: tok::Theme, on_press: Option<fn(&mut S)>) -> El {
    let button = col()
        .key("increment")
        .role("button")
        .label("Add one")
        .size(120.0, 44.0)
        .center()
        .radius(12.0);

    match on_press {
        Some(press) => button
            .focusable(true)
            .fill(theme.control_off)
            .on_press(press)
            .child(text("Add one").color(theme.text)),
        None => button
            .disabled(true)
            .fill(theme.control_track)
            .child(text("Add one").color(theme.text_secondary)),
    }
}
