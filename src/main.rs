#![forbid(unsafe_code)]

use cconverter::counter::{self, State};
use rune::{AppSpec, Cx, El};

const SIZE: (f32, f32) = (375.0, 667.0);

fn view(state: &State, _: &mut Cx<State>) -> El {
    counter::view(state, true)
}

fn main() {
    rune::run(AppSpec::new("Counter", SIZE, State::default, view));
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime, tok};

    #[test]
    fn pressing_add_one_increments_the_count() {
        let env = Env {
            system_dark: false,
            scale: 2.0,
        };
        let mut runtime = Runtime::new(State::default(), view, SIZE, env);
        runtime.frame(0.0);
        let elements = runtime.elements();
        assert_eq!(elements[0].fill, tok::theme(true).bg);
        assert!(elements.iter().any(|e| e.text.as_deref() == Some("0")));
        let (x, y) = runtime.find("increment").unwrap();
        runtime.pointer_down(x, y);
        runtime.pointer_up(x, y);
        runtime.frame(1.0 / 60.0);
        assert!(
            runtime
                .elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("1"))
        );
    }
}
