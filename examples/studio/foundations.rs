use crate::Studio;
use rune::{
    Cx, El, col, el, row, text,
    tok::{self, type_},
};

pub fn register(studio: &mut Studio) {
    studio.add("Foundations/Colors", || (), colors, &[]);
    studio.add("Foundations/Typography", || (), typography, &[]);
}

fn colors(_: &(), cx: &mut Cx<()>) -> El {
    let theme = tok::theme(cx.system_dark());
    let mut list = col().gap(16.0);
    for (name, color) in [
        ("Background", theme.bg),
        ("Card", theme.card),
        ("Text", theme.text),
        ("Secondary", theme.text_secondary),
        ("Control", theme.control_off),
        ("Separator", theme.separator),
    ] {
        list = list.child(
            row()
                .center_y()
                .gap(12.0)
                .child(
                    el().size(32.0, 32.0)
                        .radius(8.0)
                        .fill(color)
                        .border(1.0, theme.text_secondary),
                )
                .child(text(name).font(type_::BODY).color(theme.text).w(94.0))
                .child(
                    text(color.hex())
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                ),
        );
    }
    col().w_full().h_full().fill(theme.bg).center().child(list)
}

fn typography(_: &(), cx: &mut Cx<()>) -> El {
    let theme = tok::theme(cx.system_dark());
    let mut list = col().gap(24.0);
    for (name, style) in [
        ("Title", type_::TITLE),
        ("Body", type_::BODY),
        ("Label", type_::LABEL),
        ("Section", type_::SECTION),
    ] {
        list = list.child(
            col()
                .gap(6.0)
                .child(
                    text(format!("{name}  ·  {} pt  ·  {}", style.size, style.weight))
                        .font(type_::LABEL)
                        .color(theme.text_secondary),
                )
                .child(
                    text("Exchange rate   1,234.56")
                        .font(style)
                        .color(theme.text),
                ),
        );
    }
    col().w_full().h_full().fill(theme.bg).center().child(list)
}
