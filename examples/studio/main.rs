#![forbid(unsafe_code)]

mod catalog;
mod viewport;

use rune::{App, AppSpec, Cx, El, col, text, tok};

const SIZE: (f32, f32) = (375.0, 667.0);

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
    if let Some(i) = args.iter().position(|arg| arg == "--preview") {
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
        let name = args.remove(i);
        if name != catalog::DEFAULT {
            return Err(format!("Unknown preview: {name}"));
        }
        catalog::run_preview(args);
        return Ok(());
    }

    if !args.iter().any(|arg| arg == "--playground") {
        args.extend(["--playground".into(), catalog::DEFAULT.into()]);
    }
    let explicit_size = args.iter().any(|arg| arg == "--stage" || arg == "--size");
    let spec = AppSpec::new("Design Studio", (1060.0, 800.0), || (), home);
    App::new(spec)
        .playground(catalog::playground(explicit_size))
        .args(args)
        .run();
    Ok(())
}
