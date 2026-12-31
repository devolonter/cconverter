use super::*;

pub(super) static CLOCK: Icon = Icon {
    name: "history-clock",
    view: 24.,
    body: r#"<path d="M3 9A9.2 9.2 0 1 1 3.7 16M3 4.5V9H7.5M12 6.8V12.2L15.6 14.5" fill="none" stroke="currentColor" stroke-width="2.05" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

type Quote = (&'static str, Currency, Currency, Vec<Token>, &'static str);

pub(super) fn quotes() -> [Quote; 8] {
    use Token::{Amount, Op};
    let a = |value: &str| Amount(None, value.into());
    [
        (
            "14:32",
            USD,
            PLN,
            vec![
                a("250"),
                Op("+"),
                Amount(Some(EUR), "85".into()),
                Op("−"),
                Amount(Some(GBP), "24".into()),
            ],
            "1,221.25",
        ),
        (
            "12:18",
            EUR,
            PLN,
            vec![a("125"), Op("+"), Amount(Some(USD), "40".into())],
            "688.05",
        ),
        ("09:45", GBP, EUR, vec![a("75.50")], "88.82"),
        ("20:10", PLN, USD, vec![a("850")], "216.84"),
        (
            "18:26",
            USD,
            GBP,
            vec![a("120"), Op("+"), Amount(Some(EUR), "45".into())],
            "132.33",
        ),
        (
            "17:04",
            EUR,
            PLN,
            vec![a("320"), Op("−"), Amount(Some(GBP), "18".into())],
            "1,270.00",
        ),
        ("13:56", GBP, USD, vec![a("180")], "229.59"),
        ("11:12", EUR, PLN, vec![a("45")], "191.25"),
    ]
}

fn entry(index: usize, quote: Quote, p: &Palette, w: f32) -> El {
    let (time, from, to, tokens, value) = quote;
    let key = if index == 0 {
        "history-first".to_string()
    } else {
        format!("history-{index}")
    };
    let size = (w * 0.045).clamp(13., 18.);
    let mut expression = row().gap(1.).center_y();
    for token in &tokens {
        expression = match token {
            Token::Amount(code, n) => {
                let sym = code.unwrap_or(from).symbol;
                expression
                    .child(label(sym, size * 0.68, 550., p.accent).offset(0., -size * 0.095))
                    .child(number(n, size, p.ink, false))
            }
            Token::Op(op) => expression.child(row().w(size).center().child(label(
                op,
                size * 0.87,
                400.,
                p.muted,
            ))),
        }
    }
    button(&key, &format!("Restore {time}, {value} {}", to.code))
        .w_full()
        .h(69.)
        .px(6.)
        .radius(12.)
        .justify_between()
        .hover(p.ink.alpha(0.045))
        .press(p.ink.alpha(0.08))
        .press_scale(0.99)
        .focus_ring(2., -2., p.accent)
        .on_press(move |s: &mut Demo, tx: &mut Tx| {
            let previous = s.result();
            s.tokens.clone_from(&tokens);
            s.dates.clear_amounts();
            s.from = from;
            s.to = to;
            s.recalculated(previous);
            s.dismiss(tx);
            tx.scroll_into_view("caret");
        })
        .child(
            col()
                .gap(4.)
                .child(expression)
                .child(label(time, 12.5, 450., p.muted)),
        )
        .child(
            col()
                .gap(3.)
                .child(number(value, size + 2., p.result, true))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(label(to.code, 12.5, 550., p.muted)),
                ),
        )
}

pub(super) fn view(s: &Demo, p: &Palette, w: f32, top: f32, h: f32) -> El {
    let compact = h < 240.;
    let bar = row()
        .w_full()
        .center_y()
        .justify_between()
        .pl(6.)
        .child(label("History", 23., 650., p.ink))
        .child(
            button("close", "Close history")
                .size(36., 36.)
                .radius(18.)
                .fill(p.key)
                .focus_ring(2., -2., p.accent)
                .on_press(Demo::dismiss)
                .child(icon(&picker::CLOSE, 16.).color(p.ink)),
        );
    let mut list = col().key("history-list").grow(1.).w_full().min_h(0.);
    if s.history_empty {
        list = list
            .center()
            .gap(if compact { 4. } else { 8. })
            .pb(if compact { 0. } else { 58. })
            .child(icon(&CLOCK, if compact { 24. } else { 46. }).color(p.muted))
            .child(row().pt(if compact { 0. } else { 8. }).child(label(
                "No history yet",
                if compact { 14. } else { 19. },
                600.,
                p.ink,
            )))
            .child(label(
                "Your calculations will appear here.",
                if compact { 12. } else { 14. },
                400.,
                p.muted,
            ));
    } else {
        list = list.scroll(rune::ScrollSpec::default()).pb(14.);
        for (i, quote) in quotes().into_iter().enumerate() {
            if i == 0 || i == 3 {
                list = list.child(row().pl(6.).pt(if i == 0 { 4. } else { 18. }).pb(2.).child(
                    label(
                        if i == 0 { "Today" } else { "Yesterday" },
                        14.,
                        600.,
                        p.muted,
                    ),
                ));
            } else {
                list = list.child(
                    row()
                        .w_full()
                        .px(6.)
                        .child(rune::el().w_full().h(1.).fill(p.ink.alpha(0.09))),
                );
            }
            list = list.child(entry(i, quote, p, w));
        }
    }
    col()
        .absolute(0., top)
        .size(w, h)
        .key("history-panel")
        .transition(Transition::move_edge(rune::Edge::Bottom).fade_last(0.01))
        .transition_opacity_motion(
            Curve::tween(0.27, Easing::EASE_OUT),
            Curve::tween(0.21, Easing::EASE_IN),
        )
        .instant_changes()
        .transition_motion(
            Curve::tween(0.27, Easing::cubic(0.22, 0.80, 0.24, 1.)),
            Curve::tween(0.21, Easing::EASE_IN),
        )
        .role("dialog")
        .label("History")
        .modal_tx(true, Demo::dismiss)
        .px(16.)
        .pt(16.)
        .gap(14.)
        .corners([24., 24., 0., 0.])
        .fill(p.panel)
        .child(bar)
        .child(list)
}
