use crate::viewport;
use rune::{App, AppSpec, Playground};

mod converter;

pub const DEFAULT: &str = "Screens/Converter";

pub fn playground(explicit_size: bool) -> Playground<()> {
    Playground::new().bar(false).story(viewport::screen_story(
        DEFAULT,
        converter::Demo::initial,
        converter::view,
        explicit_size,
    ))
}

pub fn run_preview(name: &str, args: Vec<String>) -> Result<(), String> {
    if name != DEFAULT {
        return Err(format!("Unknown preview: {name}"));
    }
    let spec = AppSpec {
        min_size: Some((280.0, 320.0)),
        ..AppSpec::new(
            DEFAULT,
            viewport::PHONE_SIZE,
            converter::Demo::initial,
            converter::view,
        )
    };
    App::new(spec).args(args).run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use cconverter::counter::{self, State};
    use rune::{Cx, El, Env, Runtime, col, text, tok};

    const SIZE: (f32, f32) = (375.0, 667.0);

    #[derive(Default)]
    struct ButtonState {
        disabled: bool,
        presses: u64,
    }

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

    fn shows<S: 'static>(runtime: &Runtime<S>, content: &str) -> bool {
        runtime
            .elements()
            .iter()
            .any(|e| e.text.as_deref() == Some(content))
    }

    #[test]
    fn button_responds_to_clicks_only_when_enabled() {
        let env = Env {
            system_dark: true,
            scale: 2.0,
        };
        let mut enabled = Runtime::new(ButtonState::default(), button_view, SIZE, env);
        enabled.frame(0.0);
        assert!(shows(&enabled, "Presses: 0"));
        enabled.click("increment");
        assert!(shows(&enabled, "Presses: 1"));

        let state = ButtonState {
            disabled: true,
            ..ButtonState::default()
        };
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
    fn counters_render_their_initial_values_and_increment_independently() {
        let env = Env {
            system_dark: false,
            scale: 2.0,
        };
        let mut default = Runtime::new(State::default(), counter_view, SIZE, env);
        default.frame(0.0);
        assert!(shows(&default, "0"));

        let mut populated = Runtime::new(State::new(42), counter_view, SIZE, env);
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
