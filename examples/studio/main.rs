#![forbid(unsafe_code)]

mod catalog;
mod foundations;
mod viewport;

use rune::{App, AppSpec, Cx, El, Playground, Stage, Story, col, text, tok};

const SIZE: (f32, f32) = (375.0, 667.0);
type Variant<S> = (&'static str, fn(&mut S));

struct Studio {
    playground: Playground<()>,
    preview: Option<String>,
    args: Vec<String>,
    standalone: Option<Box<dyn FnOnce()>>,
}

impl Studio {
    fn add<S: 'static>(
        &mut self,
        name: &'static str,
        init: fn() -> S,
        view: fn(&S, &mut Cx<S>) -> El,
        variants: &'static [Variant<S>],
    ) {
        let is_screen = name.starts_with("Screens/");
        if self.preview.as_deref() == Some(name) {
            let args = std::mem::take(&mut self.args);
            self.standalone = Some(Box::new(move || {
                let size = if is_screen {
                    viewport::PHONE_SIZE
                } else {
                    SIZE
                };
                let spec = AppSpec {
                    scenes: variants,
                    min_size: Some((280.0, 320.0)),
                    ..AppSpec::new(name, size, init, view)
                };
                App::new(spec).args(args).run();
            }));
            return;
        }

        let mut story = if is_screen {
            let explicit_size = self
                .args
                .iter()
                .any(|arg| arg == "--stage" || arg == "--size");
            viewport::screen_story(name, init, view, explicit_size)
        } else {
            Story::new(name, init, view).stage(Stage::Fill)
        };
        for &(label, apply) in variants {
            story = story.variant(label, apply);
        }
        self.playground = std::mem::take(&mut self.playground).story(story);
    }
}

fn home(_: &(), cx: &mut Cx<()>) -> El {
    let theme = tok::theme(cx.system_dark());
    col().w_full().h_full().center().fill(theme.bg).child(
        col()
            .role("button")
            .label("Open Design Studio")
            .focusable(true)
            .size(180.0, 44.0)
            .center()
            .radius(10.0)
            .fill(theme.control_off)
            .on_press(|_: &mut (), tx: &mut rune::Tx| tx.open_playground_at(catalog::DEFAULT, None))
            .child(text("Open Design Studio").color(theme.text)),
    )
}

fn main() -> Result<(), String> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let preview = if let Some(i) = args.iter().position(|arg| arg == "--preview") {
        args.remove(i);
        if args.get(i).is_none_or(|id| id.starts_with('-')) {
            return Err("Expected --preview Group/Name".into());
        }
        if args
            .iter()
            .any(|arg| arg == "--playground" || arg == "--preview")
        {
            return Err("Choose one preview or the playground".into());
        }
        Some(args.remove(i))
    } else {
        if !args.iter().any(|arg| arg == "--playground") {
            args.extend(["--playground".into(), catalog::DEFAULT.into()]);
        }
        None
    };

    let mut studio = Studio {
        playground: Playground::new().bar(false),
        preview,
        args,
        standalone: None,
    };
    foundations::register(&mut studio);
    catalog::register(&mut studio);
    if let Some(name) = studio.preview {
        let run = studio
            .standalone
            .ok_or_else(|| format!("Unknown preview: {name}"))?;
        run();
    } else {
        let spec = AppSpec::new("Design Studio", (1060.0, 800.0), || (), home);
        App::new(spec)
            .playground(studio.playground)
            .args(studio.args)
            .run();
    }
    Ok(())
}
