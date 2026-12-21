use crate::Variant;
use cconverter::counter::{self, State};
use rune::{Cx, El, col, text, tok};

mod converter;

pub const DEFAULT: &str = "Screens/Converter";

#[derive(Default)]
struct ButtonState {
    disabled: bool,
    presses: u64,
}

const BUTTON_VARIANTS: &[Variant<ButtonState>] = &[
    ("Default", |state| *state = ButtonState::default()),
    ("Disabled", |state| {
        *state = ButtonState {
            disabled: true,
            ..ButtonState::default()
        }
    }),
];

const COUNTER_VARIANTS: &[Variant<State>] = &[
    ("Default", |state| *state = State::default()),
    ("Populated", |state| *state = State::new(42)),
];

fn button_view(state: &ButtonState, cx: &mut Cx<ButtonState>) -> El {
    let theme = tok::theme(cx.system_dark());
    let on_press: Option<fn(&mut ButtonState)> = if state.disabled {
        None
    } else {
        Some(|state| state.presses += 1)
    };

    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(theme.bg)
        .child(counter::increment_button(theme, on_press))
        .child(text(format!("Presses: {}", state.presses)).color(theme.text_secondary))
}

fn counter_view(state: &State, cx: &mut Cx<State>) -> El {
    counter::view(state, cx.system_dark())
}

pub fn register(studio: &mut crate::Studio) {
    studio.add(
        "Components/Button",
        ButtonState::default,
        button_view,
        BUTTON_VARIANTS,
    );
    studio.add(
        "Screens/Counter",
        State::default,
        counter_view,
        COUNTER_VARIANTS,
    );
    converter::register(studio);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    const SIZE: (f32, f32) = (375.0, 667.0);

    fn shows<S: 'static>(runtime: &Runtime<S>, content: &str) -> bool {
        runtime
            .elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(content))
    }

    #[test]
    fn button_preview_is_interactive_and_disabled_variant_ignores_clicks() {
        let env = Env {
            system_dark: true,
            scale: 2.0,
        };
        let mut state = ButtonState::default();
        BUTTON_VARIANTS[0].1(&mut state);
        let mut enabled = Runtime::new(state, button_view, SIZE, env);
        enabled.frame(0.0);
        assert!(shows(&enabled, "Presses: 0"));
        enabled.click("increment");
        assert!(shows(&enabled, "Presses: 1"));

        let mut state = ButtonState::default();
        BUTTON_VARIANTS[1].1(&mut state);
        let mut disabled = Runtime::new(state, button_view, SIZE, env);
        disabled.frame(0.0);
        let button = disabled
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("increment"))
            .unwrap();
        assert!(button.disabled);
        assert!(!button.focusable);
        disabled.click("increment");
        assert!(shows(&disabled, "Presses: 0"));
        assert!(shows(&enabled, "Presses: 1"));
    }

    #[test]
    fn counter_variants_render_their_own_initial_values_and_increment_independently() {
        let env = Env {
            system_dark: false,
            scale: 2.0,
        };
        let mut state = State::default();
        COUNTER_VARIANTS[0].1(&mut state);
        let mut default = Runtime::new(state, counter_view, SIZE, env);
        default.frame(0.0);
        assert!(shows(&default, "0"));

        let mut state = State::default();
        COUNTER_VARIANTS[1].1(&mut state);
        let mut populated = Runtime::new(state, counter_view, SIZE, env);
        populated.frame(0.0);
        assert!(shows(&populated, "42"));

        default.click("increment");
        assert!(shows(&default, "1"));
        assert!(shows(&populated, "42"));
        populated.click("increment");
        assert!(shows(&populated, "43"));

        let mut fresh = Runtime::new(State::default(), counter_view, SIZE, env);
        fresh.frame(0.0);
        assert!(shows(&fresh, "0"));
    }

    #[test]
    fn previews_follow_the_selected_appearance() {
        let env = Env {
            system_dark: false,
            scale: 2.0,
        };
        let mut button = Runtime::new(ButtonState::default(), button_view, SIZE, env);
        let mut counter = Runtime::new(State::default(), counter_view, SIZE, env);
        button.frame(0.0);
        counter.frame(0.0);
        assert_eq!(button.elements()[0].fill, tok::theme(false).bg);
        assert_eq!(counter.elements()[0].fill, tok::theme(false).bg);

        button.set_system_dark(true);
        counter.set_system_dark(true);
        button.frame(1.0 / 60.0);
        counter.frame(1.0 / 60.0);
        button.settle_all();
        counter.settle_all();
        button.frame(2.0 / 60.0);
        counter.frame(2.0 / 60.0);
        assert_eq!(button.elements()[0].fill, tok::theme(true).bg);
        assert_eq!(counter.elements()[0].fill, tok::theme(true).bg);
    }
}
