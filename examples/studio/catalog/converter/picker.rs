use super::*;
use std::time::Duration;

const DATE_HOLD_DELAY: Duration = Duration::from_millis(500);
const DATE_HOLD_SLOP: f32 = 10.0;
const TOUCH_HOLD_SLOP: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct CurrencyCard {
    currency: Currency,
    recent: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) enum AmountHold {
    #[default]
    Idle,
    Pressing(CurrencyCard),
    Cancelled(CurrencyCard),
}

impl AmountHold {
    fn cancel(&mut self, tx: &mut Tx) {
        if let Self::Pressing(card) = *self {
            *self = Self::Cancelled(card);
        } else {
            tx.live_only();
        }
    }

    fn cancelled(self, card: CurrencyCard) -> bool {
        matches!(self, Self::Cancelled(cancelled) if cancelled == card)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Currency {
    pub code: &'static str,
    pub name: &'static str,
    pub symbol: &'static str,
    pub flag: &'static str,
    pln: f64,
}

const fn currency(
    code: &'static str,
    name: &'static str,
    symbol: &'static str,
    flag: &'static str,
    pln: f64,
) -> Currency {
    Currency {
        code,
        name,
        symbol,
        flag,
        pln,
    }
}

impl Currency {
    pub(super) fn pln_rate(self) -> f64 {
        self.pln
    }
}

pub(super) fn format_rate(rate: f64) -> String {
    if rate < 0.01 {
        format!("{rate:.6}")
    } else {
        format!("{rate:.4}")
    }
}

// Illustrative PLN prices for Studio, shared by the picker and main display.
pub(super) const USD: Currency = currency("USD", "US dollar", "$", "🇺🇸", 3.92);
pub(super) const EUR: Currency = currency("EUR", "Euro", "€", "🇪🇺", 4.25);
pub(super) const GBP: Currency = currency("GBP", "British pound", "£", "🇬🇧", 5.0);
pub(super) const PLN: Currency = currency("PLN", "Polish zloty", "zł", "🇵🇱", 1.0);

const JPY: Currency = currency("JPY", "Japanese yen", "¥", "🇯🇵", 0.026);
const RECENT: [Currency; 3] = [USD, EUR, GBP];
const ALL: &[Currency] = &[
    currency("AED", "UAE dirham", "د.إ", "🇦🇪", 1.067),
    currency("AUD", "Australian dollar", "A$", "🇦🇺", 2.55),
    currency("BRL", "Brazilian real", "R$", "🇧🇷", 0.69),
    currency("CAD", "Canadian dollar", "C$", "🇨🇦", 2.82),
    currency("CHF", "Swiss franc", "Fr", "🇨🇭", 4.48),
    currency("CNY", "Chinese yuan", "¥", "🇨🇳", 0.54),
    currency("CZK", "Czech koruna", "Kč", "🇨🇿", 0.17),
    currency("DKK", "Danish krone", "kr", "🇩🇰", 0.57),
    EUR,
    GBP,
    currency("HKD", "Hong Kong dollar", "HK$", "🇭🇰", 0.504),
    currency("HUF", "Hungarian forint", "Ft", "🇭🇺", 0.0105),
    currency("INR", "Indian rupee", "₹", "🇮🇳", 0.046),
    JPY,
    currency("KRW", "South Korean won", "₩", "🇰🇷", 0.0028),
    currency("MXN", "Mexican peso", "Mex$", "🇲🇽", 0.195),
    currency("NOK", "Norwegian krone", "kr", "🇳🇴", 0.36),
    currency("NZD", "New Zealand dollar", "NZ$", "🇳🇿", 2.35),
    PLN,
    currency("SEK", "Swedish krona", "kr", "🇸🇪", 0.37),
    currency("SGD", "Singapore dollar", "S$", "🇸🇬", 2.94),
    currency("TRY", "Turkish lira", "₺", "🇹🇷", 0.109),
    currency("UAH", "Ukrainian hryvnia", "₴", "🇺🇦", 0.095),
    USD,
    currency("ZAR", "South African rand", "R", "🇿🇦", 0.22),
];

static SEARCH: Icon = Icon {
    name: "search-code",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><circle cx="10" cy="10" r="7"/><path d="M15 15L21 21"/></g>"#,
};
pub(super) static CLOSE: Icon = Icon {
    name: "close-sheet",
    view: 24.0,
    body: r#"<path d="M5 5L19 19 M19 5L5 19" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round"/>"#,
};

pub(super) fn choice_key(c: Currency, recent: bool) -> String {
    let prefix = if recent { "recent" } else { "pick" };
    format!("{prefix}-{}", c.code)
}

fn open_currency_date(s: &mut Demo, tx: &mut Tx, c: Currency, recent: bool) {
    let index = s.amount_index();
    s.dates.prepare_currency(index, c, recent);
    tx.read_scroll_offset("expression", |s: &mut Demo, position, _| {
        s.dates
            .set_expression_overflows(position.is_some_and(|pos| pos.max[1] > 0.0));
    });
    dates::focus_editor(tx);
}

fn choice(c: Currency, recent: bool, with_date: bool, p: &Palette) -> El {
    let card = CurrencyCard {
        currency: c,
        recent,
    };
    let item = button(&choice_key(c, recent), c.name)
        .hover(p.ink.alpha(0.05))
        .press(p.ink.alpha(0.09))
        .focus_ring(2.0, -2.0, p.accent)
        .on_press(move |s: &mut Demo, tx: &mut Tx| {
            let previous = s.result();
            match s.target {
                Some(Target::Source) => s.from = c,
                Some(Target::Destination) => s.to = c,
                Some(Target::Amount)
                    if s.amount_hold.cancelled(card) && tx.press_point().is_some() =>
                {
                    return;
                }
                Some(Target::Amount) => s.choose_amount_currency(s.amount_index(), c),
                None => (),
            }
            s.recalculated(previous);
            if s.amount_target.is_none() {
                tx.scroll_into_view("caret");
            }
            s.dismiss(tx);
        });
    if with_date {
        item.click_slop(DATE_HOLD_SLOP)
            .touch_drag_axis(true)
            .on_drag(move |s: &mut Demo, drag, tx| match drag.phase {
                rune::Phase::Down => {
                    s.amount_hold = AmountHold::Pressing(card);
                    // Schedule one repeat against the held press instead of re-hit-testing its origin.
                    tx.drag_repeat_after(DATE_HOLD_DELAY);
                }
                rune::Phase::Move => {
                    let moved = if drag.touch {
                        drag.dx.hypot(drag.dy) > TOUCH_HOLD_SLOP
                    } else {
                        drag.dx.abs().max(drag.dy.abs()) > DATE_HOLD_SLOP
                    };
                    if moved {
                        s.amount_hold.cancel(tx);
                    } else if tx.drag_repeat()
                        && matches!(s.amount_hold, AmountHold::Pressing(held) if held == card)
                    {
                        s.amount_hold = AmountHold::Idle;
                        tx.cancel_pointer();
                        open_currency_date(s, tx, c, recent);
                    } else {
                        tx.live_only();
                    }
                }
                rune::Phase::Up => {
                    if matches!(s.amount_hold, AmountHold::Pressing(held) if held == card) {
                        s.amount_hold = AmountHold::Idle;
                    }
                }
            })
            .on_key_preview(move |s: &mut Demo, event, tx| {
                if event.key == rune::Key::Enter && event.mods.shift {
                    open_currency_date(s, tx, c, recent);
                    return true;
                }
                false
            })
    } else {
        item
    }
}

impl Target {
    fn direction(self, s: &Demo) -> String {
        match self {
            Self::Destination => format!("Per 1 {}", s.from.code),
            Self::Source | Self::Amount => format!("{} per unit", s.to.code),
        }
    }

    fn rate(self, s: &Demo, c: Currency) -> String {
        let (from, to) = match self {
            Self::Destination => (s.from, c),
            Self::Source | Self::Amount => (c, s.to),
        };
        let amount = (self == Self::Amount).then(|| s.amount_index());
        s.dates.picker_rate(from, to, amount)
    }
}

fn section(title: &str, direction: Option<&str>, p: &Palette) -> El {
    let mut line = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(label(title, 13.0, 600.0, p.muted));
    if let Some(direction) = direction {
        line = line.child(label(direction, 12.0, 500.0, p.muted).key("rate-direction"));
    }
    line
}

const COLUMNS: usize = 3;
const CELL_GAP: f32 = 7.0;
const CELL_HEIGHT: f32 = 49.0;

fn grid(
    s: &Demo,
    target: Target,
    selected: Currency,
    p: &Palette,
    currencies: &[Currency],
    recent: bool,
    width: f32,
) -> El {
    let cell_w = (width - (COLUMNS - 1) as f32 * CELL_GAP) / COLUMNS as f32;
    let direction = target.direction(s);
    let highlight_selected = recent || !s.query.text.trim().is_empty();
    let narrow = width < 310.0;
    let with_date = target == Target::Amount;
    let tight = cell_w < 88.0;
    let (inset, gap) = if tight {
        (1.0, 2.0)
    } else if narrow {
        (2.0, 5.0)
    } else {
        (6.0, 8.0)
    };
    let mut group = col().w_full().gap(4.0);
    for chunk in currencies.chunks(COLUMNS) {
        let mut line = row().w_full().gap(CELL_GAP);
        for &c in chunk {
            let selected = c == selected;
            let active = selected && highlight_selected;
            let rate = target.rate(s, c);
            let tint = if active { p.accent } else { p.ink };
            let mut item = choice(c, recent, with_date, p)
                .size(cell_w, CELL_HEIGHT)
                .radius(12.0)
                .label(format!(
                    "{} {} · {rate} {direction}{}{}",
                    c.name,
                    c.code,
                    if selected { ", selected" } else { "" },
                    if with_date {
                        ", Shift+Enter for rate date"
                    } else {
                        ""
                    },
                ));
            if active {
                item = item
                    .fill(p.accent.alpha(0.10))
                    .border(1.0, p.accent.alpha(0.45));
            }
            // Keep the entire fixture quote legible even in the narrowest supported window.
            let digits = if cell_w < 108.0 && rate.len() >= 8 {
                10.0
            } else {
                12.0
            };
            line = line.child(
                item.child(
                    row()
                        .w_full()
                        .center_y()
                        .px(inset + if active && !tight { 2.0 } else { 0.0 })
                        .gap(gap)
                        .child(label(
                            c.flag,
                            if narrow { 22.0 } else { 27.0 },
                            400.0,
                            p.ink,
                        ))
                        .child(
                            col()
                                .gap(1.0)
                                .child(label(c.code, 14.0, 600.0, tint))
                                .child(
                                    text(rate)
                                        .key(format!(
                                            "{}rate-{}",
                                            if recent { "recent-" } else { "" },
                                            c.code
                                        ))
                                        .font(TextStyle::new(digits, 400.0).features("'tnum' 1"))
                                        .color(if active { p.ink } else { p.muted }),
                                ),
                        ),
                ),
            );
        }
        group = group.child(line);
    }
    group
}

pub(super) fn view(s: &Demo, target: Target, p: &Palette, w: f32, top: f32, h: f32) -> El {
    let (heading, selected) = match target {
        Target::Source => ("Convert from", s.from),
        Target::Destination => ("Convert to", s.to),
        Target::Amount => (
            "Amount currency",
            match s.tokens.get(s.amount_index()) {
                Some(Token::Amount(Some(code), _)) => *code,
                _ => s.from,
            },
        ),
    };
    let margin = if w < 340.0 { 12.0 } else { 16.0 };
    let inner = w - 2.0 * margin;
    let direction = target.direction(s);
    let mut search = row()
        .key("search-frame")
        .grow(1.0)
        .min_w(0.0)
        .h(40.0)
        .radius(20.0)
        .fill(p.bg)
        .border(1.0, p.ink.alpha(0.07))
        .focus_within_ring(1.0, 0.0, p.accent.alpha(0.72))
        .center_y()
        .px(12.0)
        .gap(8.0)
        .child(icon(&SEARCH, 18.0).color(p.muted))
        .child(
            rune::text_input(&s.query, TextStyle::new(14.0, 400.0).lh(24.0))
                .key("search")
                .label("Search currencies")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .color(p.ink)
                .placeholder("Search by name or code", p.muted)
                .on_edit(|s: &mut Demo| &mut s.query),
        );
    let query = s.query.text.trim().to_lowercase();
    let mut list = col()
        .key("matches")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(7.0)
        .pb(14.0)
        .scroll(rune::ScrollSpec::default());
    if target == Target::Amount {
        list = list.on_scroll_offset_state(|s: &mut Demo, pos, tx| {
            if matches!(pos.source, rune::ScrollSource::Direct) {
                s.amount_hold.cancel(tx);
            } else {
                tx.live_only();
            }
        });
    }
    if query.is_empty() {
        let mut recents = RECENT;
        if !recents.contains(&selected) {
            recents[COLUMNS - 1] = selected;
        }
        list = list
            .child(section("Recently used", Some(&direction), p))
            .child(grid(s, target, selected, p, &recents, true, inner).key("recents"))
            .child(section("All currencies", None, p).pt(5.0))
            .child(grid(s, target, selected, p, ALL, false, inner));
    } else {
        search = search.child(
            button("reset-search", "Clear search")
                .size(22.0, 22.0)
                .on_press(|s: &mut Demo, tx: &mut Tx| {
                    tx.instant();
                    s.query = TextEdit::new("");
                    tx.focus("search", false);
                    tx.scroll_to_instant("matches", 0.0, 0.0);
                })
                .child(icon(&CLOSE, 14.0).color(p.muted)),
        );
        let matches = ALL
            .iter()
            .copied()
            .filter(|c| {
                c.code.to_lowercase().starts_with(&query) || c.name.to_lowercase().contains(&query)
            })
            .collect::<Vec<_>>();
        if matches.is_empty() {
            list = list.child(
                col()
                    .w_full()
                    .py(12.0)
                    .center()
                    .gap(6.0)
                    .child(label("No currencies found", 17.0, 600.0, p.ink))
                    .child(label("Try another name or code.", 14.0, 400.0, p.muted)),
            );
        } else {
            list = list
                .child(section("Search results", Some(&direction), p))
                .child(grid(s, target, selected, p, &matches, false, inner));
        }
    }
    let bar = row().w_full().center_y().gap(10.0).child(search).child(
        button("close", "Close")
            .size(36.0, 36.0)
            .radius(18.0)
            .fill(p.key)
            .focus_ring(2.0, -2.0, p.accent)
            .on_press(Demo::dismiss)
            .child(icon(&CLOSE, 16.0).color(p.ink)),
    );
    let picker = col()
        .absolute(0.0, top)
        .size(w, h)
        .key("picker")
        .transition(Transition::move_edge(rune::Edge::Bottom).fade_last(0.01))
        .transition_opacity_motion(
            Curve::tween(0.27, Easing::EASE_OUT),
            Curve::tween(0.21, Easing::EASE_IN),
        )
        .instant_changes()
        .transition_motion(
            Curve::tween(0.27, Easing::cubic(0.22, 0.80, 0.24, 1.0)),
            Curve::tween(0.21, Easing::EASE_IN),
        )
        .role("dialog")
        .label(heading)
        .modal_tx(true, Demo::dismiss)
        .px(margin)
        .pt(margin)
        .pb(17.0)
        .gap(14.0)
        .corners([24.0, 24.0, 0.0, 0.0])
        .fill(p.panel)
        .child(bar);
    if target == Target::Amount {
        let return_to = s
            .amount_target
            .map_or_else(|| "currency".into(), |index| format!("term-{index}"));
        picker
            .focus_return(return_to)
            .gap(8.0)
            .child(
                label("Hold a currency to choose a date", 12.0, 500.0, p.muted)
                    .key("date-picker-hint"),
            )
            .child(list)
    } else {
        picker.child(list)
    }
}
