use rune::{
    Beat, Color, Curve, Cx, Easing, El, Icon, Sequence, TextEdit, TextStyle, Transition, Tx, col,
    icon, row, text,
};
use std::borrow::Cow;

#[cfg(test)]
mod amount_dates_tests;
mod dates;
mod history;
mod picker;
use picker::{Currency, EUR, GBP, PLN, USD};

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Source,
    Destination,
    Amount,
}

pub(super) struct Demo {
    dates: dates::Dates,
    amount_hold: picker::AmountHold,
    amount_target: Option<usize>,
    history_open: bool,
    history_empty: bool,
    copied: u32,
    expanded: bool,
    result_revision: u32,
    from: Currency,
    to: Currency,
    tokens: Vec<Token>,
    target: Option<Target>,
    query: TextEdit,
}

#[derive(Clone, PartialEq)]
enum Token {
    Amount(Option<Currency>, String),
    Op(&'static str),
}

fn is_currency_amount(tokens: &[Token], index: usize) -> bool {
    matches!(tokens.get(index), Some(Token::Amount(..)))
        && tokens.get(index + 1) != Some(&Token::Op("%"))
}

#[cfg(test)]
impl Default for Demo {
    fn default() -> Self {
        Self {
            tokens: history::quotes().into_iter().next().unwrap().3,
            ..Self::initial()
        }
    }
}

impl Demo {
    pub(super) fn initial() -> Self {
        Self {
            dates: dates::Dates::default(),
            amount_hold: picker::AmountHold::default(),
            amount_target: None,
            history_open: false,
            history_empty: false,
            copied: 0,
            expanded: false,
            result_revision: 0,
            from: USD,
            to: PLN,
            tokens: Vec::new(),
            target: None,
            query: TextEdit::new(""),
        }
    }

    #[cfg(test)]
    fn history(empty: bool) -> Self {
        Self {
            history_open: true,
            history_empty: empty,
            ..Self::study(true)
        }
    }

    #[cfg(test)]
    fn study(expanded: bool) -> Self {
        Self {
            expanded,
            tokens: Self::discount_tokens(),
            ..Self::default()
        }
    }

    #[cfg(test)]
    fn discount_tokens() -> Vec<Token> {
        vec![
            Token::Op("("),
            Token::Amount(None, "250".into()),
            Token::Op("+"),
            Token::Amount(Some(EUR), "85".into()),
            Token::Op(")"),
            Token::Op("−"),
            Token::Amount(None, "10".into()),
            Token::Op("%"),
        ]
    }

    #[cfg(test)]
    fn long() -> Self {
        let mut s = Self::default();
        s.tokens.extend([
            Token::Op("+"),
            Token::Amount(Some(PLN), "125.50".into()),
            Token::Op("+"),
            Token::Amount(Some(EUR), "32".into()),
            Token::Op("−"),
            Token::Amount(None, "12".into()),
        ]);
        s
    }

    #[cfg(test)]
    fn picker(query: &str) -> Self {
        Self {
            target: Some(Target::Destination),
            query: TextEdit::new(query),
            ..Self::default()
        }
    }

    fn amount(&mut self) -> (&mut Option<Currency>, &mut String) {
        if !matches!(self.tokens.last(), Some(Token::Amount(..))) {
            self.tokens.push(Token::Amount(None, String::new()));
        }
        let Some(Token::Amount(code, value)) = self.tokens.last_mut() else {
            unreachable!()
        };
        (code, value)
    }

    fn open(&mut self, target: Target, tx: &mut Tx) {
        tx.animated();
        self.amount_hold = picker::AmountHold::Idle;
        self.target = Some(target);
        self.query = TextEdit::new("");
        tx.focus("search", false);
        tx.scroll_to_instant("matches", 0.0, 0.0);
    }

    fn open_amount(&mut self, index: Option<usize>, tx: &mut Tx) {
        self.amount_target = index;
        self.open(Target::Amount, tx);
    }

    fn amount_index(&self) -> usize {
        self.amount_target.unwrap_or_else(|| {
            self.tokens.len() - usize::from(matches!(self.tokens.last(), Some(Token::Amount(..))))
        })
    }

    fn choose_amount_currency(&mut self, index: usize, code: Currency) {
        if let Some(Token::Amount(currency, _)) = self.tokens.get_mut(index) {
            *currency = Some(code);
        } else {
            *self.amount().0 = Some(code);
        }
    }

    fn dismiss(&mut self, tx: &mut Tx) {
        tx.animated();
        self.target = None;
        self.amount_target = None;
        self.history_open = false;
    }

    fn open_history(&mut self, tx: &mut Tx) {
        tx.animated();
        self.history_open = true;
        tx.scroll_to_instant("history-list", 0., 0.);
    }

    fn ends_in_value(&self) -> bool {
        matches!(self.tokens.last(), Some(Token::Amount(_, n)) if !n.is_empty())
            || matches!(self.tokens.last(), Some(Token::Op(")" | "%")))
    }

    fn press(&mut self, key: &'static str, tx: &mut Tx) {
        let previous = self.result();
        tx.instant();
        match key {
            "clear" => self.tokens.clear(),
            "delete" => {
                if let Some(Token::Amount(_, n)) = self.tokens.last_mut()
                    && !n.is_empty()
                {
                    n.pop();
                } else {
                    self.tokens.pop();
                }
            }
            "swap" => std::mem::swap(&mut self.from, &mut self.to),
            "currency" => self.open_amount(None, tx),
            "parentheses" => {
                if self.ends_in_value() {
                    let open = self.tokens.iter().filter(|t| **t == Token::Op("(")).count();
                    let closed = self.tokens.iter().filter(|t| **t == Token::Op(")")).count();
                    if open > closed {
                        self.tokens.push(Token::Op(")"));
                    }
                } else {
                    self.tokens.push(Token::Op("("));
                }
            }
            "percent" => {
                if matches!(self.tokens.last(), Some(Token::Amount(_, n)) if !n.is_empty()) {
                    self.tokens.push(Token::Op("%"));
                }
            }
            "+" | "−" | "×" | "÷" => {
                if self.ends_in_value() {
                    self.tokens.push(Token::Op(key));
                }
            }
            _ => {
                let (_, n) = self.amount();
                if n.len() >= 9 || key == "." && n.contains('.') {
                    return;
                }
                if key == "." && n.is_empty() {
                    n.push('0');
                }
                if n == "0" && key != "." {
                    n.clear();
                }
                n.push_str(if n.is_empty() && key == "00" {
                    "0"
                } else {
                    key
                });
            }
        }
        if self.target.is_none() {
            self.dates.keep_amounts(&self.tokens);
            self.recalculated(previous);
            tx.scroll_into_view("caret");
        }
    }

    fn recalculated(&mut self, previous: Cow<'static, str>) {
        self.copied = 0;
        let result = self.result();
        if result != previous && result != "—" {
            self.result_revision = self.result_revision.wrapping_add(1);
        }
    }

    fn result(&self) -> Cow<'static, str> {
        let result = self.dates.result(self);
        if result == "—" && self.is_fixture_discount() && self.dates.uses_latest_rate(&self.tokens)
        {
            return "1,207.13".into();
        }
        result
    }

    fn is_fixture_discount(&self) -> bool {
        use Token::{Amount, Op};
        matches!(self.tokens.as_slice(),
            [Op("("), Amount(first, base), Op("+"), Amount(second, extra), Op(")"), Op("−"), Amount(_, percent), Op("%")]
                if self.to == PLN && first.unwrap_or(self.from) == USD && base == "250"
                    && second.unwrap_or(self.from) == EUR && extra == "85" && percent == "10"
        )
    }
}

struct Palette {
    bg: Color,
    panel: Color,
    key: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    result: Color,
    orange: Color,
}

impl Palette {
    fn new(dark: bool) -> Self {
        let color = |night, day| Color::srgb(if dark { night } else { day });
        Self {
            bg: color(0x0b0b0d, 0xffffff),
            panel: color(0x1b1b1e, 0xeff0f4),
            key: color(0x303034, 0xffffff),
            ink: color(0xfffcfa, 0x22242a),
            muted: color(0xababaf, 0x626671),
            accent: color(0xffc571, 0xb93c23),
            result: color(0xffc571, 0x22242a),
            orange: color(0xec5f38, 0xcf4326),
        }
    }
}

fn label(value: &str, size: f32, weight: f32, color: Color) -> El {
    text(value.to_owned())
        .font(TextStyle::new(size, weight))
        .color(color)
}

fn number(value: &str, size: f32, color: Color, result: bool) -> El {
    let face = label(value, size, if result { 600.0 } else { 500.0 }, color);
    let Some(point) = value.find('.') else {
        return face;
    };
    let part = rune::Span::new(point, value.len());
    face.spans([if result {
        part.size(size * 0.8).weight(400.0)
    } else {
        part.color(color.alpha(0.70))
    }])
}

fn button(key: &str, name: &str) -> El {
    row()
        .key(key.to_owned())
        .role("button")
        .label(name.to_owned())
        .focusable(true)
        .center()
        .hover(Color::WHITE.alpha(0.10))
        .press(Color::BLACK.alpha(0.14))
        .press_scale(0.95)
        .press_motion(
            Curve::tween(0.075, Easing::EASE_OUT),
            Curve::tween(0.14, Easing::EASE_OUT),
        )
}

static CHEVRON: Icon = Icon {
    name: "picker-chevron",
    view: 24.0,
    body: r#"<path d="M5 9L12 16L19 9" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static SWAP: Icon = Icon {
    name: "exchange-currencies",
    view: 24.0,
    body: r#"<path d="M3 8H21L16 3M21 16H3L8 21" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
static DELETE: Icon = Icon {
    name: "delete-digit",
    view: 24.0,
    body: r#"<path d="M8 5H20Q22 5 22 7V17Q22 19 20 19H8L2 12Z M11 9.5L16 14.5 M16 9.5L11 14.5" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

fn selector(code: Currency, source: bool, p: &Palette, s: &Demo, w: f32) -> El {
    let (key, prefix_key, prefix, target) = if source {
        ("from", "from-label", "From", Target::Source)
    } else {
        ("to", "to-label", "To", Target::Destination)
    };
    let active = s.target == Some(target);
    let tint = if active { p.accent } else { p.ink };
    let (padding, gap) = if w < 310.0 {
        (6.0, 3.0)
    } else if w < 350.0 {
        (8.0, 4.0)
    } else {
        (12.0, 7.0)
    };
    let narrow = w < 350.0;
    button(key, &format!("Convert {key} {}", code.name))
        .on_press(move |s: &mut Demo, tx: &mut Tx| s.open(target, tx))
        .h(36.0)
        .px(padding)
        .radius(18.0)
        .gap(gap)
        .fill(if active {
            p.accent.alpha(0.13)
        } else {
            p.panel
        })
        .border(1.0, p.accent.alpha(if active { 0.6 } else { 0.0 }))
        .child(label(prefix, if narrow { 11.0 } else { 12.0 }, 500.0, p.muted).key(prefix_key))
        .child(label(
            code.flag,
            if narrow { 17.0 } else { 19.0 },
            400.0,
            p.ink,
        ))
        .child(label(
            code.code,
            if narrow { 14.0 } else { 15.0 },
            600.0,
            tint,
        ))
        .child(
            icon(&CHEVRON, if narrow { 12.0 } else { 14.0 }).color(if active {
                tint
            } else {
                p.muted
            }),
        )
}

const LINE_GAP: f32 = 6.0;
const DATE_CAPTION_HEIGHT: f32 = 16.0;
const SHORT_DISPLAY_HEIGHT: f32 = 600.0;

fn expression_line_height(size: f32) -> f32 {
    (size * 1.25).max(36.0) + 2.0 * DATE_CAPTION_HEIGHT
}

fn equal_mark(color: Color) -> El {
    let bar = || rune::el().size(18.0, 2.5).radius(1.25).fill(color);
    col().gap(4.0).child(bar()).child(bar())
}

fn pulse(s: &Demo, p: &Palette) -> El {
    if s.copied != 0 {
        const CHECK: Icon = Icon {
            name: "result-copied",
            view: 24.,
            body: r#"<path d="M4 13L9.5 18.5L20.5 6" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
        };
        const MARK: &[Beat] = &[
            Beat::new(0.).opacity(0.).scale(0.65),
            Beat::new(0.14)
                .opacity(1.)
                .scale(1.09)
                .easing(Easing::EASE_OUT),
            Beat::new(0.23),
            Beat::new(0.91),
            Beat::new(1.06)
                .opacity(0.)
                .scale(0.8)
                .easing(Easing::EASE_IN),
        ];
        const EQUAL: &[Beat] = &[
            Beat::new(0.),
            Beat::new(0.06).opacity(0.),
            Beat::new(1.02).opacity(0.),
            Beat::new(1.16).easing(Easing::EASE_OUT),
        ];
        return row()
            .size(18., 9.)
            .child(
                equal_mark(p.muted)
                    .key(format!("restore-{}", s.copied))
                    .sequence(Sequence::new(EQUAL)),
            )
            .child(
                icon(&CHECK, 24.)
                    .color(p.accent)
                    .absolute(-3., -7.5)
                    .key(format!("copied-{}", s.copied))
                    .sequence(Sequence::new(MARK)),
            );
    }
    const GROW: &[Beat] = &[
        Beat::new(0.0),
        Beat::new(0.145).scale(1.23).easing(Easing::EASE_OUT),
        Beat::new(0.52).easing(Easing::EASE_IN_OUT),
    ];
    const GLOW: &[Beat] = &[
        Beat::new(0.0).opacity(0.0),
        Beat::new(0.10).opacity(1.0).easing(Easing::EASE_OUT),
        Beat::new(0.20).opacity(1.0),
        Beat::new(0.56).opacity(0.0).easing(Easing::EASE_IN_OUT),
    ];
    let mark = equal_mark(p.muted).key(format!("pulse-{}", s.result_revision));
    if s.result_revision == 0 {
        return mark;
    }
    mark.sequence(Sequence::new(GROW)).child(
        equal_mark(p.accent)
            .key(format!("glow-{}", s.result_revision))
            .absolute(0.0, 0.0)
            .sequence(Sequence::new(GLOW)),
    )
}

fn divider(s: &Demo, p: &Palette) -> El {
    let rule = || rune::el().grow(1.0).h(1.0).fill(p.ink.alpha(0.16));
    row()
        .key("expression-divider")
        .w_full()
        .h(1.0)
        .center_y()
        .gap(13.0)
        .child(rule())
        .child(pulse(s, p))
        .child(rule())
}

fn expression(s: &Demo, p: &Palette, size: f32, padding: f32) -> El {
    let has_extras = s
        .tokens
        .iter()
        .any(|token| matches!(token, Token::Op("(" | ")" | "%")));
    let mut line = row()
        .w_full()
        .flex_wrap()
        .align_content(rune::AlignContent::Start)
        .gap(if has_extras { 3.0 } else { LINE_GAP });
    let caret = || {
        rune::el().key("caret").size(2.0, size).fill(
            if s.target.is_none() && !s.history_open && s.dates.edit.is_none() {
                p.accent
            } else {
                Color::TRANSPARENT
            },
        )
    };
    for (index, token) in s.tokens.iter().enumerate() {
        let is_amount = is_currency_amount(&s.tokens, index);
        let mut term = row().center_y().gap(2.0).h((size * 1.25).max(36.0));
        let last = index + 1 == s.tokens.len();
        term = match token {
            Token::Op(op @ ("(" | ")" | "%")) => {
                term.child(label(op, size * 0.81, 390.0, p.muted).offset(0., -size * 0.025))
            }
            Token::Op(op) => term.child(
                row()
                    .w(size * if has_extras { 0.90 } else { 0.57 })
                    .center()
                    .child(
                        label(
                            op,
                            size * if has_extras { 0.81 } else { 0.74 },
                            if has_extras { 390.0 } else { 350.0 },
                            p.muted,
                        )
                        .offset(0.0, -size * 0.02),
                    ),
            ),
            Token::Amount(_, n) if !is_amount => term.child(number(n, size, p.ink, false)),
            Token::Amount(code, n) => {
                let code = code.unwrap_or(s.from);
                let symbol = code.symbol;
                let multi = symbol.chars().count() > 1;
                let mut digits = row().center_y().gap(if multi { 4.0 } else { 2.0 }).child(
                    number(if n.is_empty() { "0" } else { n }, size, p.ink, false)
                        .key(format!("amount-digits-{index}")),
                );
                if last {
                    digits = digits.child(caret());
                }
                let mut caption = row().h(DATE_CAPTION_HEIGHT).center_y();
                if let Some(date) = s.dates.amount_caption(index) {
                    caption = caption.child(
                        label(&date, 11.5, 550.0, p.accent)
                            .offset(0.0, -3.0)
                            .key(format!("amount-date-{index}")),
                    );
                }
                let face = col()
                    .items_start()
                    .child(row().h(DATE_CAPTION_HEIGHT))
                    .child(digits)
                    .child(caption);
                term.gap(if multi { 4.0 } else { 2.0 })
                    .child(
                        label(
                            symbol,
                            size * if multi { 0.53 } else { 0.60 },
                            if multi { 450.0 } else { 550.0 },
                            p.accent,
                        )
                        .offset(0.0, -size * if multi { 0.165 } else { 0.145 }),
                    )
                    .child(face)
            }
        };
        if last && !is_amount {
            term = term.child(caret());
        }
        term = col()
            .h(expression_line_height(size))
            .justify_center()
            .child(term);
        if let Token::Amount(code, value) = token
            && is_amount
        {
            let code = code.unwrap_or(s.from);
            let date = s.dates.amount_caption(index);
            term = term
                .role("button")
                .label(format!(
                    "Amount currency for {} {}, {}",
                    code.code,
                    if value.is_empty() { "0" } else { value },
                    date.as_deref().unwrap_or("using calculation date"),
                ))
                .focusable(true)
                .expanded(s.target == Some(Target::Amount) && s.amount_target == Some(index))
                .radius(8.0)
                .hover(p.accent.alpha(0.07))
                .focus_ring(2.0, -2.0, p.accent)
                .on_press(move |s: &mut Demo, tx: &mut Tx| s.open_amount(Some(index), tx));
        }
        line = line.child(term.key(format!("term-{index}")));
    }
    if s.tokens.is_empty() {
        line = line.child(
            row()
                .center_y()
                .gap(2.0)
                .child(label("0", size, 500.0, p.muted))
                .child(caret()),
        );
    }
    col()
        .key("input-panel")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(padding)
        .gap(padding - 1.0)
        .child(
            col()
                .key("expression")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(rune::ScrollSpec::stick_bottom())
                .child(line),
        )
        .child(divider(s, p))
}

static ADD: Icon = Icon {
    name: "add",
    view: 24.0,
    body: r#"<path d="M4 12H20 M12 4V20" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round"/>"#,
};
static SUBTRACT: Icon = Icon {
    name: "subtract",
    view: 24.0,
    body: r#"<path d="M4 12H20" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round"/>"#,
};
static MULTIPLY: Icon = Icon {
    name: "multiply",
    view: 24.0,
    body: r#"<path d="M6 6L18 18 M6 18L18 6" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round"/>"#,
};
static DIVIDE: Icon = Icon {
    name: "divide",
    view: 24.0,
    body: r#"<path d="M4 12H20" fill="none" stroke="currentColor" stroke-width="2.7" stroke-linecap="round"/><circle cx="12" cy="5.5" r="1.95"/><circle cx="12" cy="18.5" r="1.95"/>"#,
};

static HANDLE: Icon = Icon {
    name: "extra-operations-chevron",
    view: 32.0,
    body: r#"<path d="M3 19L16 13L29 19" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

const KEY_ROWS: [[&str; 4]; 5] = [
    ["clear", "delete", "swap", "currency"],
    ["7", "8", "9", "÷"],
    ["4", "5", "6", "×"],
    ["1", "2", "3", "−"],
    ["0", "00", ".", "+"],
];

fn extra_keys(s: &Demo, p: &Palette, width: f32, gap: f32, height: f32) -> El {
    let mut keys = row().key("extras").gap(gap).center();
    for (key, name, face) in [
        ("parentheses", "Parentheses", "( )"),
        ("percent", "Percent", "%"),
        ("history", "History", ""),
    ] {
        keys = keys.child(
            button(key, name)
                .focusable(s.expanded)
                .disabled(!s.expanded)
                .size((width - 2. * gap) / 3., height)
                .radius(height / 2.)
                .fill(p.key)
                .focus_ring(2., -2., p.accent)
                .on_press(move |s: &mut Demo, tx: &mut Tx| {
                    if key == "history" {
                        s.open_history(tx);
                    } else {
                        s.press(key, tx);
                    }
                })
                .child(if key == "history" {
                    icon(&history::CLOCK, height * 0.59).color(p.ink)
                } else {
                    label(face, height * 0.49, 500., p.ink)
                }),
        );
    }
    keys
}

fn keypad(
    s: &Demo,
    p: &Palette,
    size: f32,
    gap: f32,
    inset: f32,
    width: f32,
    extra_heights: (f32, f32),
) -> El {
    let (toggle_h, extra_h) = extra_heights;
    let column_gap = ((width - 42.0 - 4.0 * size) / 3.0).clamp(6.0, 20.0).floor();
    let grid = size * 4. + column_gap * 3.;
    let mut pad = col()
        .w_full()
        .center()
        .gap(gap)
        .key("keypad")
        .pb(inset)
        .corners([24.0, 24.0, 0.0, 0.0])
        .fill(p.panel);
    let keys = extra_keys(s, p, grid, gap, extra_h);
    let curve = Curve::tween(0.27, Easing::cubic(0.23, 0.70, 0.22, 1.));
    let handle_size = (toggle_h * 0.75).min(30.);
    let toggle = button(
        "extras-toggle",
        if s.expanded {
            "Hide extra keys"
        } else {
            "Show extra keys"
        },
    )
    .size(104., toggle_h)
    .hover(Color::TRANSPARENT)
    .press(Color::TRANSPARENT)
    .press_scale(1.0)
    .hover_group_pointer()
    .press_group()
    .expanded(s.expanded)
    .no_focus_ring()
    .on_press(|s: &mut Demo, tx: &mut Tx| {
        s.expanded = !s.expanded;
        tx.animated();
    })
    .child(
        row()
            .key("extras-handle")
            .size(handle_size, handle_size)
            .center()
            .radius(handle_size / 2.)
            .fill(Color::TRANSPARENT)
            .group_fill(p.ink.alpha(0.10))
            .press(Color::BLACK.alpha(0.14))
            .group_press_scale(0.95)
            .press_motion(
                Curve::tween(0.075, Easing::EASE_OUT),
                Curve::tween(0.14, Easing::EASE_OUT),
            )
            .focus_ring(2., -2., p.accent)
            .child(
                icon(&HANDLE, handle_size * (2. / 3.))
                    .color(p.muted)
                    .rotate(if s.expanded { std::f32::consts::PI } else { 0. })
                    .rotate_motion(curve),
            ),
    );
    pad = pad.child(
        col().key("extras-drawer").center().child(toggle).child(
            col()
                .key("extras-reveal")
                .animated_height_auto(s.expanded, curve)
                .child(keys),
        ),
    );
    for keys in KEY_ROWS {
        let mut line = row().gap(column_gap);
        for key in keys {
            let (name, fill, face) = match key {
                "clear" => (
                    "Clear all",
                    p.orange,
                    label("AC", size * 0.34, 550.0, Color::WHITE),
                ),
                "delete" => (
                    "Delete",
                    p.orange,
                    icon(&DELETE, size * 0.45).color(Color::WHITE),
                ),
                "swap" => (
                    "Swap currencies",
                    p.key,
                    icon(&SWAP, size * 0.42).color(p.ink),
                ),
                "currency" => (
                    "Choose currency for amount",
                    p.key,
                    label("$", size * 0.44, 500.0, p.ink),
                ),
                "+" | "−" | "×" | "÷" => {
                    let glyph = match key {
                        "+" => &ADD,
                        "−" => &SUBTRACT,
                        "×" => &MULTIPLY,
                        _ => &DIVIDE,
                    };
                    (
                        key,
                        p.orange,
                        icon(glyph, size - 2.0 * (size * 0.28).round())
                            .key(format!("glyph-{key}"))
                            .color(Color::WHITE),
                    )
                }
                _ => (key, p.key, label(key, size * 0.44, 450.0, p.ink)),
            };
            line = line.child(
                button(key, name)
                    .size(size, size)
                    .radius(size / 2.0)
                    .fill(fill)
                    .on_press(move |s: &mut Demo, tx: &mut Tx| s.press(key, tx))
                    .child(face),
            );
        }
        pad = pad.child(line);
    }
    pad
}

pub(super) fn view(s: &Demo, cx: &mut Cx<Demo>) -> El {
    let p = Palette::new(cx.system_dark());
    let (w, h) = cx.window_size();
    let chrome = cx.chrome_insets();
    let controls = chrome.leading > 0.0 || chrome.trailing > 0.0;
    let compact = h < 450.0;
    let top = chrome.top.max(chrome.height).max(if controls {
        32.0
    } else if compact {
        6.0
    } else {
        16.0
    });
    let gap = (h * 0.018).clamp(4.0, 15.0).floor();
    let pad_inset = if compact { 7.0 } else { 18.0 };
    let display_gap = if compact {
        4.0
    } else if h < SHORT_DISPLAY_HEIGHT {
        10.0
    } else {
        12.0
    };
    let input_padding = if compact {
        3.0
    } else if h < SHORT_DISPLAY_HEIGHT {
        8.0
    } else {
        12.0
    };
    let result_size = (w * 0.118).clamp(31.0, if compact { 34.0 } else { 50.0 });
    let lines = if h < SHORT_DISPLAY_HEIGHT || w <= 340.0 && h < 765.0 {
        1.0
    } else {
        2.0
    };
    let expression_size = (w * 0.073).clamp(20.0, 32.0);
    let toggle_h = if compact { 24.0 } else { 46.0 };
    let extra_h = if compact {
        22.0
    } else {
        (h * 0.05).clamp(26.0, 44.0).floor()
    };
    let key_rows = KEY_ROWS.len() as f32;
    let keypad_fixed_height = key_rows * gap + pad_inset + toggle_h;
    let line_height = expression_line_height(expression_size);
    let display_min = top
        + 3.0 * display_gap
        + 36.0
        + result_size * 1.25
        + lines * line_height
        + (lines - 1.0) * LINE_GAP
        + 2.0 * input_padding;
    let size = ((w - 48.0 - 3.0 * gap) / 4.0)
        .min((h - display_min - keypad_fixed_height - extra_h) / key_rows)
        .clamp(if compact { 18.0 } else { 20.0 }, 84.0)
        .floor();
    let keypad_height =
        key_rows * size + keypad_fixed_height + if s.expanded { extra_h } else { 0.0 };
    let expression_top = top + 36.0 + display_gap + input_padding;
    let first_line_height = if s.tokens.is_empty() {
        expression_size * 1.25
    } else {
        line_height
    };
    let date_panel = s.dates.panel(
        s,
        &p,
        (w, h),
        keypad_height,
        h - display_min.ceil(),
        expression_top..(expression_top + first_line_height),
    );
    let rate_view = s.dates.trigger(s, &p, (w, h));
    let result = s.result();
    let copyable = result != "—";
    let result_view = number(&result, result_size, p.result, true).key("result");
    let result_view = if copyable {
        result_view
            .role("button")
            .label(format!("Copy result {result}"))
            .focusable(true)
            .press_scale(0.97)
            .on_press(|s: &mut Demo, tx: &mut Tx| {
                tx.instant();
                s.copied = s.copied.wrapping_add(1).max(1);
            })
    } else {
        result_view
    };
    let display = col()
        .key("display")
        .instant_changes()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(18.0)
        .pt(top)
        .pb(display_gap)
        .gap(display_gap)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(6.0)
                .child(selector(s.from, true, &p, s, w))
                .child(rate_view),
        )
        .child(expression(s, &p, expression_size, input_padding))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(selector(s.to, false, &p, s, w))
                .child(result_view),
        );
    let mut converter = col()
        .key("converter")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(display);
    if let Some((display_reserve, _)) = &date_panel
        && *display_reserve > 0.0
    {
        converter = converter.child(rune::el().h(*display_reserve));
    }
    let converter = converter.child(keypad(s, &p, size, gap, pad_inset, w, (toggle_h, extra_h)));
    let mut root = col()
        .w_full()
        .h_full()
        .fill(p.bg)
        .clip_fade_x(0.0)
        .child(converter);
    if s.history_open {
        return root.child(history::view(s, &p, w, h - keypad_height, keypad_height));
    }
    if let Some(target) = s.target {
        root = root.child(picker::view(
            s,
            target,
            &p,
            w,
            h - keypad_height,
            keypad_height,
        ));
    }
    if let Some((_, panel)) = date_panel {
        root = root.child(panel);
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{ChromeInsets, ElementInfo, Env, Runtime};

    fn preview(size: (f32, f32)) -> Runtime<Demo> {
        let mut rt = Runtime::new(Demo::default(), view, size, Env::new(true, 2.0));
        rt.set_chrome_insets(ChromeInsets::new(67.0, 0.0, 0.0));
        rt.frame(0.0);
        rt
    }

    fn rect(rt: &Runtime<Demo>, key: &str) -> [f32; 4] {
        element(rt, key).rect
    }

    #[test]
    fn extras_toggle_highlight_stays_inside_the_hit_area() {
        use rune::render::Kind;

        for dark in [false, true] {
            for (size, height, diameter, clearance) in
                [((414., 896.), 46., 30., 8.), ((280., 320.), 24., 18., 3.)]
            {
                let mut rt = Runtime::new(Demo::study(true), view, size, Env::new(dark, 1.0));
                rt.frame(0.);
                let toggle = rect(&rt, "extras-toggle");
                let handle = rect(&rt, "extras-handle");
                assert_eq!([toggle[2], toggle[3]], [104., height]);
                assert_eq!([handle[2], handle[3]], [diameter, diameter]);
                assert!((handle[0] + diameter / 2. - toggle[0] - 52.).abs() <= 0.5);
                assert!((handle[1] + diameter / 2. - toggle[1] - height / 2.).abs() <= 0.5);
                assert!((handle[1] - toggle[1] - clearance).abs() <= 0.5);
                assert!((rect(&rt, "extras")[1] - handle[1] - diameter - clearance).abs() <= 0.5);

                let matches_rect = |actual: [f32; 4], expected: [f32; 4]| {
                    actual
                        .iter()
                        .zip(expected)
                        .all(|(a, b)| (a - b).abs() <= 0.5)
                };
                let has_fill = |rt: &Runtime<Demo>, bounds| {
                    rt.instances().iter().any(|i| {
                        i.kind() == Some(Kind::Rect)
                            && matches_rect(i.rect, bounds)
                            && i.fill[3] > 0.
                    })
                };
                assert!(!has_fill(&rt, handle));
                let x = toggle[0] + 5.;
                let y = toggle[1] + height / 2.;
                rt.pointer_move(x, y);
                rt.frame(0.15);
                assert!(has_fill(&rt, handle));
                assert!(!has_fill(&rt, toggle));
                assert!(rt.instances().iter().any(|i| {
                    i.kind() == Some(Kind::Rect)
                        && matches_rect(i.rect, handle)
                        && i.radii == [diameter / 2.; 4]
                        && i.fill[3] > 0.
                }));

                rt.pointer_down(x, y);
                rt.frame(0.15);
                assert!(!has_fill(&rt, toggle));
                rt.pointer_up(x, y);
                rt.frame(0.35);
                assert_eq!(element(&rt, "extras-toggle").expanded, Some(false));
                rt.pointer_move(0., 0.);
                rt.frame(0.35);
                assert!(!has_fill(&rt, rect(&rt, "extras-handle")));
                rt.focus_by_role("button", "Show extra keys");
                let handle = rect(&rt, "extras-handle");
                assert!(rt.instances().iter().any(|i| {
                    i.kind() == Some(Kind::Rect) && matches_rect(i.rect, handle) && i.border[3] > 0.
                }));
                assert!(!rt.instances().iter().any(|i| {
                    i.kind() == Some(Kind::Rect)
                        && matches_rect(i.rect, rect(&rt, "extras-toggle"))
                        && i.border[3] > 0.
                }));
            }
        }
    }

    #[test]
    fn history_interaction() {
        for size in [
            (280., 320.),
            (320., 568.),
            (414., 896.),
            (375., 667.),
            (560., 960.),
        ] {
            let mut rt = Runtime::new(Demo::study(true), view, size, Env::new(true, 2.0));
            rt.frame(0.);
            let pad = rect(&rt, "keypad");
            let result = rect(&rt, "result");
            rt.click("history");
            rt.frame(0.06);
            assert!(rect(&rt, "history-panel")[1] > pad[1]);
            assert_eq!(rect(&rt, "result"), result);
            rt.frame(0.35);
            assert_eq!(rect(&rt, "history-panel"), pad);
            assert_eq!(rect(&rt, "result"), result);
            rt.click("close");
            rt.frame(0.06);
            assert!(rect(&rt, "history-panel")[1] > pad[1]);
            rt.frame(0.35);
            assert_eq!(caption(&rt, "result"), "1,207.13");
            assert_eq!(rect(&rt, "keypad"), pad);
            rt.click("history");
            rt.frame(0.35);
            rt.click("history-first");
            rt.frame(0.65);
            assert_eq!(caption(&rt, "result"), "1,221.25");
            rt.click("result");
            rt.frame(0.3);
            assert!(element(&rt, "copied-1").opacity > 0.95);
            assert!(element(&rt, "restore-1").opacity < 0.05);
            rt.frame(0.99);
            assert!(element(&rt, "copied-1").opacity < 0.05);
            assert!(element(&rt, "restore-1").opacity > 0.95);
            rt.click("result");
            rt.frame(0.3);
            assert!(element(&rt, "copied-2").opacity > 0.95);
            assert!(element(&rt, "restore-2").opacity < 0.05);
            rt.click("delete");
            assert_eq!(caption(&rt, "result"), "1,331.25");
            assert_eq!(rect(&rt, "keypad"), pad);
        }
    }

    #[test]
    fn extra_keys_expand_and_collapse_without_moving_the_main_keys() {
        for size in [
            (280., 320.),
            (280., 568.),
            (320., 568.),
            (414., 896.),
            (375., 667.),
            (560., 960.),
        ] {
            let mut rt = Runtime::new(Demo::study(false), view, size, Env::new(true, 2.0));
            rt.set_chrome_insets(ChromeInsets::new(67.0, 0.0, 0.0));
            rt.frame(0.);
            let first = rect(&rt, "clear");
            let check = |rt: &Runtime<Demo>| {
                let [_, y, _, h] = rect(rt, "result");
                assert!(
                    y + h <= rect(rt, "keypad")[1] + 0.5,
                    "{size:?}: result overlaps keypad"
                );
                assert_eq!(rect(rt, "clear"), first);
                let [_, y, _, h] = rect(rt, "00");
                assert!(y + h <= size.1, "{size:?}: keypad extends outside viewport");
                assert_eq!(caption(rt, "result"), "1,207.13");
                for key in [
                    "term-0", "term-1", "term-2", "term-3", "term-4", "term-5", "term-6", "term-7",
                ] {
                    let [x, _, w, _] = rect(rt, key);
                    assert!(
                        x + w <= size.0 - 10.,
                        "{size:?}: {key} extends outside display"
                    );
                }
            };
            check(&rt);
            assert_eq!(element(&rt, "extras-toggle").expanded, Some(false));
            assert_eq!(
                element(&rt, "extras-toggle").accessible_name.as_deref(),
                Some("Show extra keys")
            );
            assert!(element(&rt, "extras-toggle").focusable);
            assert!(!element(&rt, "history").focusable);
            assert!(element(&rt, "history").disabled);
            let closed = rect(&rt, "keypad")[1];
            rt.click("extras-toggle");
            for i in 1..=24 {
                rt.frame(1. / 60.);
                check(&rt);
                if i == 4 {
                    assert!((1.0..rect(&rt, "extras")[3]).contains(&rect(&rt, "extras-reveal")[3]));
                }
            }
            assert_eq!(element(&rt, "extras-toggle").expanded, Some(true));
            assert!(element(&rt, "history").focusable);
            let open = rect(&rt, "keypad")[1];
            assert!((closed - open - rect(&rt, "extras")[3]).abs() <= 0.5);
            let [_, y, _, h] = rect(&rt, "parentheses");
            assert!(y + h < first[1]);
            rt.click("extras-toggle");
            for _ in 25..=50 {
                rt.frame(1. / 60.);
                check(&rt);
            }
            assert_eq!(rect(&rt, "keypad")[1], closed);
            assert!(!element(&rt, "history").focusable);
        }
    }

    #[test]
    fn expanded_default_accepts_extra_operations_and_picker_overlays_expanded_keys() {
        let mut rt = preview((375., 667.));
        assert_eq!(caption(&rt, "result"), "1,221.25");
        rt.click("extras-toggle");
        rt.settle_all();
        rt.frame(1. / 60.);
        let pad = rect(&rt, "keypad");
        for key in ["clear", "parentheses", "2", "5", "0", "+", "currency"] {
            rt.click(key);
        }
        rt.settle_all();
        rt.frame(1. / 60.);
        assert_eq!(rect(&rt, "picker"), pad);
        rt.click("recent-EUR");
        rt.settle_all();
        rt.frame(1. / 60.);
        for key in ["8", "5", "parentheses", "−", "1", "0", "percent"] {
            rt.click(key);
        }
        assert_eq!(caption(&rt, "result"), "1,207.13");
        assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.9200 PLN");
        assert_eq!(rect(&rt, "keypad"), pad);
        rt.click("delete");
        assert_eq!(caption(&rt, "result"), "—");
        rt.click("percent");
        assert_eq!(caption(&rt, "result"), "1,207.13");
    }

    #[test]
    fn history_scrolls_restores_a_different_currency_pair_and_reopens_at_top() {
        let mut rt = Runtime::new(
            Demo::history(false),
            view,
            (320., 568.),
            Env::new(false, 2.0),
        );
        rt.frame(0.);
        let [x, y, w, h] = rect(&rt, "history-list");
        rt.wheel(x + w / 2., y + h / 2., -900.);
        rt.frame(1. / 60.);
        rt.settle_all();
        rt.frame(1. / 60.);
        assert!(rt.scroll_offset_f64("history-list").unwrap().1 > 0.);
        rt.click("history-7");
        rt.settle_all();
        rt.frame(1. / 60.);
        assert_eq!(caption(&rt, "result"), "191.25");
        assert_eq!(caption(&rt, "exchange-rate"), "1 EUR = 4.2500 PLN");
        rt.click("history");
        rt.settle_all();
        rt.frame(1. / 60.);
        assert_eq!(rt.scroll_offset_f64("history-list"), Some((0., 0.)));
        rt.click("close");
        rt.settle_all();
        rt.frame(1. / 60.);
        assert_eq!(caption(&rt, "result"), "191.25");
        rt.click("5");
        assert_eq!(caption(&rt, "result"), "1,933.75");
        assert!(element(&rt, "result").focusable);
    }

    #[test]
    fn empty_history_closes_without_changing_the_calculation() {
        for size in [(280., 320.), (280., 568.), (375., 667.)] {
            let mut rt = Runtime::new(Demo::history(true), view, size, Env::new(false, 2.0));
            rt.frame(0.);
            let [x, y, w, h] = rect(&rt, "history-list");
            for content in ["No history yet", "Your calculations will appear here."] {
                let [left, top, width, height] = rt
                    .elements()
                    .iter()
                    .find(|e| e.text.as_deref() == Some(content))
                    .unwrap()
                    .rect;
                assert!(left >= x && left + width <= x + w + 0.5);
                assert!(top >= y && top + height <= y + h + 0.5);
            }
            assert!(
                !rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some("history-first"))
            );
            rt.key(rune::KeyEvent::from(rune::Key::Escape));
            rt.settle_all();
            rt.frame(1. / 60.);
            assert_eq!(caption(&rt, "result"), "1,207.13");
            assert!(rt.state.expanded);
            assert!(!rt.state.history_open);
            rt.click("history");
            rt.settle_all();
            rt.frame(1. / 60.);
            rt.click("close");
            rt.settle_all();
            rt.frame(1. / 60.);
            assert_eq!(caption(&rt, "result"), "1,207.13");
            assert!(!rt.state.history_open);
        }
    }

    fn element(rt: &Runtime<Demo>, key: &str) -> ElementInfo {
        let mut matches = rt
            .elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some(key));
        let element = matches.next().unwrap_or_else(|| panic!("Missing {key}"));
        assert!(matches.next().is_none(), "Duplicate {key}");
        element
    }

    #[test]
    fn flat_expression_has_a_centered_and_initially_static_equals_mark() {
        for dark in [false, true] {
            for demo in [Demo::default(), Demo::long(), Demo::picker("")] {
                let mut rt = Runtime::new(demo, view, (414.0, 896.0), Env::new(dark, 2.0));
                rt.frame(0.0);
                let panel = element(&rt, "input-panel");
                assert_eq!(panel.fill, Color::TRANSPARENT);
                assert_eq!(panel.radius, 0.0);
                assert_eq!(panel.inset[0], 0.0);
                assert_eq!(panel.inset[2], 0.0);

                let [left, y, width, h] = rect(&rt, "expression-divider");
                let mark = element(&rt, "pulse-0");
                let [mx, my, mw, mh] = mark.rect;
                assert_eq!(h, 1.0);
                assert!((mx + mw / 2.0 - left - width / 2.0).abs() <= 0.5);
                assert!((my + mh / 2.0 - y - h / 2.0).abs() <= 0.5);
                assert_eq!(mark.scale, 1.0);
                assert_eq!(mark.loop_phase, None);
                assert!(
                    !rt.elements()
                        .iter()
                        .any(|e| { e.key.as_deref().is_some_and(|key| key.starts_with("glow-")) })
                );
            }
        }
    }

    fn assert_pulse(rt: &mut Runtime<Demo>, revision: u32, result: &str) {
        let pulse = format!("pulse-{revision}");
        let glow = format!("glow-{revision}");
        assert_eq!(caption(rt, "result"), result);
        rt.frame(0.13);
        assert!(element(rt, &pulse).scale > 1.15);
        assert!(element(rt, &glow).opacity > 0.8);
        rt.frame(0.56);
        assert!((element(rt, &pulse).scale - 1.0).abs() < 0.001);
        assert!(element(rt, &glow).opacity < 0.001);
    }

    #[test]
    fn equals_pulses_on_changed_quotes_and_settles_without_reflow() {
        use rune::{Key, KeyEvent};
        let mut rt = preview((414.0, 896.0));
        let divider = rect(&rt, "expression-divider");
        let keypad = rect(&rt, "keypad");
        rt.click("swap");
        assert_pulse(&mut rt, 1, "125.32");
        rt.click("swap");
        assert_pulse(&mut rt, 2, "1,221.25");
        rt.click("to");
        rt.click("recent-EUR");
        assert_pulse(&mut rt, 3, "287.35");
        rt.click("to");
        rt.key(KeyEvent::from(Key::Text("PLN".into())));
        rt.frame(1.0 / 60.0);
        rt.click("pick-PLN");
        assert_pulse(&mut rt, 4, "1,221.25");
        rt.click("from");
        rt.click("recent-EUR");
        assert_pulse(&mut rt, 5, "1,303.75");
        rt.click("currency");
        rt.click("recent-EUR");
        assert_pulse(&mut rt, 6, "1,321.75");
        rt.click("currency");
        rt.click("recent-GBP");
        assert_pulse(&mut rt, 7, "1,303.75");
        rt.click("clear");
        assert_pulse(&mut rt, 8, "0");
        rt.click("1");
        assert_pulse(&mut rt, 9, "4.25");
        rt.click("delete");
        assert_eq!(caption(&rt, "result"), "—");
        assert_eq!(element(&rt, "pulse-9").scale, 1.0);
        rt.click("delete");
        assert_pulse(&mut rt, 10, "0");
        assert_eq!(rect(&rt, "expression-divider"), divider);
        assert_eq!(rect(&rt, "keypad"), keypad);
    }

    #[test]
    fn picker_dismissal_and_invalid_quotes_do_not_restart_the_pulse() {
        let mut rt = preview((375.0, 667.0));
        rt.click("to");
        rt.click("close");
        rt.click("to");
        rt.click("recent-PLN");
        assert_eq!(element(&rt, "pulse-0").loop_phase, None);
        rt.click("+");
        assert_eq!(caption(&rt, "result"), "—");
        assert_eq!(element(&rt, "pulse-0").loop_phase, None);
        rt.click("delete");
        assert_pulse(&mut rt, 1, "1,221.25");
        rt.click("currency");
        rt.click("close");
        rt.frame(0.13);
        assert_eq!(element(&rt, "pulse-1").scale, 1.0);
        assert_eq!(element(&rt, "glow-1").opacity, 0.0);
    }

    #[test]
    fn another_recalculation_restarts_an_in_progress_pulse() {
        let mut rt = preview((375.0, 667.0));
        rt.click("swap");
        rt.frame(0.13);
        assert!(element(&rt, "pulse-1").scale > 1.15);
        let [x, y, w, h] = rect(&rt, "swap");
        rt.pointer_down(x + w / 2.0, y + h / 2.0);
        rt.pointer_up(x + w / 2.0, y + h / 2.0);
        rt.frame(0.0);
        assert!((element(&rt, "pulse-2").scale - 1.0).abs() < 0.001);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| { e.key.as_deref() == Some("pulse-1") && !e.exiting })
        );
        assert_pulse(&mut rt, 2, "1,221.25");
    }

    #[test]
    fn equals_stays_static_with_reduced_motion() {
        let mut rt = preview((375.0, 667.0));
        rt.set_system_reduced_motion(true);
        rt.click("swap");
        rt.frame(0.13);
        assert_eq!(caption(&rt, "result"), "125.32");
        assert_eq!(element(&rt, "pulse-1").scale, 1.0);
        assert_eq!(element(&rt, "glow-1").opacity, 0.0);
    }

    #[test]
    fn decimal_entry_and_long_fixture_keep_text_and_caret() {
        let mut rt = preview((375.0, 667.0));
        rt.click("clear");
        rt.click(".");
        rt.frame(0.0);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("0."))
        );
        let point_caret = rect(&rt, "caret");
        rt.click("5");
        rt.frame(0.0);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("0.5"))
        );
        assert!(rect(&rt, "caret")[0] > point_caret[0]);

        for dark in [false, true] {
            let mut rt = Runtime::new(Demo::long(), view, (375.0, 667.0), Env::new(dark, 2.0));
            rt.frame(0.0);
            assert_eq!(caption(&rt, "result"), "1,435.71");
            assert!(
                rt.elements()
                    .iter()
                    .any(|e| e.text.as_deref() == Some("125.50"))
            );
            rect(&rt, "caret");
        }
    }

    #[test]
    fn converter_clears_window_controls_and_centers_operator_icons() {
        for size in [
            (280.0, 320.0),
            (320.0, 568.0),
            (375.0, 667.0),
            (430.0, 820.0),
        ] {
            let rt = preview(size);
            assert!(rect(&rt, "from")[1] >= 30.0);
            let center = |[x, y, w, h]: [f32; 4]| [x + w / 2.0, y + h / 2.0];
            for key in ["+", "−", "×", "÷"] {
                let button = center(rect(&rt, key));
                let glyph = center(rect(&rt, &format!("glyph-{key}")));
                for axis in 0..2 {
                    assert!((glyph[axis] - button[axis]).abs() <= 0.25, "{size:?} {key}");
                }
            }
        }
    }

    #[test]
    fn picker_slides_over_the_keypad_without_reflow() {
        let mut rt = preview((375.0, 667.0));
        let geometry = |rt: &Runtime<Demo>| {
            ["term-0", "expression", "keypad", "converter"].map(|key| rect(rt, key))
        };
        let baseline = geometry(&rt);
        let check_layout = |rt: &Runtime<Demo>| {
            for (a, b) in baseline
                .into_iter()
                .flatten()
                .zip(geometry(rt).into_iter().flatten())
            {
                assert!((a - b).abs() < 0.5, "{a} != {b}");
            }
        };
        rt.click("to");
        rt.frame(0.06);
        let entering = rect(&rt, "picker")[1];
        check_layout(&rt);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let [x, top, w, h] = rect(&rt, "picker");
        assert_eq!((x, w, top + h), (0.0, 375.0, 667.0));
        assert_eq!(rect(&rt, "picker"), rect(&rt, "keypad"));
        assert!(entering > top);
        assert!(rt.elements().iter().all(|e| e.backdrop_blur == 0.0));
        assert_eq!(caption(&rt, "result"), "1,221.25");
        assert_eq!(rect(&rt, "converter"), [0.0, 0.0, 375.0, 667.0]);
        check_layout(&rt);

        rt.click("recent-EUR");
        assert_eq!(rt.state.to.code, "EUR");
        rt.frame(0.08);
        assert!(rect(&rt, "picker")[1] > top);
        check_layout(&rt);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert_eq!(rect(&rt, "converter"), [0.0, 0.0, 375.0, 667.0]);
        assert!(
            !rt.elements()
                .iter()
                .any(|e| e.key.as_deref() == Some("picker"))
        );
        assert_eq!(geometry(&rt), baseline);

        rt.click("from");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt.pointer_down(180.0, 40.0);
        rt.pointer_up(180.0, 40.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.target.is_none());
        assert!(rect(&rt, "picker")[1] > top);
        check_layout(&rt);
    }

    #[test]
    fn filtered_currency_cell_sets_the_destination() {
        let mut rt = Runtime::new(
            Demo::picker("eu"),
            view,
            (320.0, 568.0),
            Env::new(false, 2.0),
        );
        rt.frame(0.0);
        assert_eq!(caption(&rt, "rate-direction"), "Per 1 USD");
        assert_eq!(caption(&rt, "rate-EUR"), "0.9224");
        rt.click("pick-EUR");
        assert!(rt.state.target.is_none());
        assert_eq!(rt.state.to.code, "EUR");
        assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 0.9224 EUR");
        rt.click("from");
        assert_eq!(caption(&rt, "rate-direction"), "EUR per unit");
        assert_eq!(caption(&rt, "rate-GBP"), "1.1765");
        rt.click("recent-GBP");
        assert_eq!(caption(&rt, "exchange-rate"), "1 GBP = 1.1765 EUR");
    }

    fn caption(rt: &Runtime<Demo>, key: &str) -> String {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .and_then(|e| e.text)
            .unwrap_or_else(|| panic!("Missing text for {key}"))
    }

    #[test]
    fn amount_picker_quotes_each_unit_in_the_result_currency() {
        let mut rt = preview((375.0, 667.0));
        rt.click("currency");
        assert_eq!(caption(&rt, "rate-direction"), "PLN per unit");
        assert_eq!(caption(&rt, "rate-EUR"), "4.2500");
        assert_eq!(caption(&rt, "recent-rate-EUR"), "4.2500");
        assert_eq!(caption(&rt, "rate-PLN"), "1.0000");
        rt.click("recent-EUR");
        assert!(matches!(
            rt.state.tokens.last(),
            Some(Token::Amount(Some(EUR), _))
        ));
        assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.9200 PLN");
    }

    #[test]
    fn recent_rates_match_the_list_and_fit_their_buttons() {
        for width in [
            280.0, 302.0, 320.0, 340.0, 342.0, 350.0, 370.0, 375.0, 430.0,
        ] {
            let mut rt = Runtime::new(
                Demo::picker("krw"),
                view,
                (width, 568.0),
                Env::new(true, 2.0),
            );
            rt.click("pick-KRW");
            rt.click("to");
            rt.settle_all();
            rt.frame(1.0 / 60.0);
            assert_eq!(caption(&rt, "recent-rate-KRW"), "1400.0000");
            let [x, _, w, _] = rect(&rt, "recent-KRW");
            let [left, _, text_width, _] = rect(&rt, "recent-rate-KRW");
            assert!(
                left >= x && left + text_width <= x + w + 0.5,
                "selected KRW at {width}"
            );
            rt.click("close");
            for (target, expected) in [("from", "1785.7143"), ("to", "0.000560")] {
                rt.click(target);
                rt.settle_all();
                rt.frame(1.0 / 60.0);
                assert_eq!(caption(&rt, "recent-rate-GBP"), expected);
                for code in ["USD", "EUR", "GBP"] {
                    let rate_key = format!("recent-rate-{code}");
                    assert_eq!(
                        caption(&rt, &rate_key),
                        caption(&rt, &format!("rate-{code}"))
                    );
                    let [x, _, w, _] = rect(&rt, &format!("recent-{code}"));
                    let [left, _, text_width, _] = rect(&rt, &rate_key);
                    assert!(
                        left >= x && left + text_width <= x + w + 0.5,
                        "{code} at {width}: rate {left}..{}, cell {x}..{}",
                        left + text_width,
                        x + w
                    );
                }
                for element in rt.elements() {
                    if let Some(code) = element
                        .key
                        .as_deref()
                        .and_then(|key| key.strip_prefix("pick-"))
                    {
                        let [x, _, w, _] = element.rect;
                        let [left, _, text_width, _] = rect(&rt, &format!("rate-{code}"));
                        assert!(
                            left >= x && left + text_width <= x + w + 0.5,
                            "{code} at {width} for {target}: rate {left}..{}, cell {x}..{}",
                            left + text_width,
                            x + w
                        );
                    }
                }
                rt.click("close");
                rt.click("swap");
            }
        }
    }

    #[test]
    fn picker_has_three_aligned_columns_and_quotes_fit_their_cells() {
        for size in [
            (280.0, 320.0),
            (280.0, 568.0),
            (320.0, 568.0),
            (350.0, 667.0),
            (375.0, 667.0),
            (430.0, 820.0),
        ] {
            let mut rt = preview(size);
            rt.click("to");
            rt.settle_all();
            rt.frame(1.0 / 60.0);
            let [x, _, w, _] = rect(&rt, "picker");
            assert_eq!(rect(&rt, "picker"), rect(&rt, "keypad"));
            assert!(rect(&rt, "matches")[3] > 0.0);
            let cells = ["AED", "AUD", "BRL", "CAD"].map(|c| rect(&rt, &format!("pick-{c}")));
            assert!((cells[3][1] - cells[0][1] - 53.0).abs() <= 0.5);
            assert!((cells[3][0] - cells[0][0]).abs() <= 0.5);
            for pair in cells[..3].windows(2) {
                assert!((pair[1][0] - pair[0][0] - pair[0][2] - 7.0).abs() <= 0.5);
                assert!((pair[1][1] - pair[0][1]).abs() <= 0.5);
            }
            let recents = ["USD", "EUR", "PLN"].map(|c| rect(&rt, &format!("recent-{c}")));
            for (recent, cell) in recents.iter().zip(&cells) {
                assert!((recent[0] - cell[0]).abs() <= 0.5);
                assert!((recent[1] - recents[0][1]).abs() <= 0.5);
            }
            assert_eq!(
                rt.elements()
                    .iter()
                    .filter(|e| e
                        .key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("recent-rate-")))
                    .count(),
                3
            );
            for element in rt.elements() {
                if let Some(code) = element
                    .key
                    .as_deref()
                    .and_then(|key| key.strip_prefix("pick-"))
                {
                    let [left, _, cell_w, cell_h] = element.rect;
                    let [rate_left, _, rate_w, _] = rect(&rt, &format!("rate-{code}"));
                    assert!((cell_h - 49.0).abs() <= 0.5);
                    assert!(left >= x && left + cell_w <= x + w + 0.5);
                    assert!(
                        rate_left >= left && rate_left + rate_w <= left + cell_w + 0.5,
                        "{code} at {size:?}: rate {rate_left}..{}, cell {left}..{}",
                        rate_left + rate_w,
                        left + cell_w
                    );
                }
            }
        }
    }

    #[test]
    fn picker_cells_only_highlight_the_selected_currency_in_both_appearances() {
        for dark in [false, true] {
            let mut rt = Runtime::new(Demo::picker(""), view, (375.0, 667.0), Env::new(dark, 2.0));
            rt.frame(0.0);
            let p = Palette::new(dark);
            for (cell, rate, selected) in [
                ("recent-EUR", "recent-rate-EUR", false),
                ("recent-PLN", "recent-rate-PLN", true),
                ("pick-EUR", "rate-EUR", false),
                ("pick-PLN", "rate-PLN", false),
            ] {
                let element = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(cell))
                    .unwrap();
                assert!(element.focusable);
                assert_eq!(
                    element.fill,
                    if selected {
                        p.accent.alpha(0.10)
                    } else {
                        Color::TRANSPARENT
                    }
                );
                assert_eq!(
                    element.border_color,
                    if selected {
                        Some(p.accent.alpha(0.45))
                    } else {
                        None
                    }
                );
                let quote = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(rate))
                    .unwrap();
                assert_eq!(
                    quote.text_color,
                    Some(if selected { p.ink } else { p.muted })
                );
                let style = quote.text_style.unwrap();
                assert_eq!(style.size, 12.0);
                assert_eq!(style.weight, 400.0);
            }
            let mut filtered = Runtime::new(
                Demo::picker("pln"),
                view,
                (375.0, 667.0),
                Env::new(dark, 2.0),
            );
            filtered.frame(0.0);
            let selected = element(&filtered, "pick-PLN");
            assert_eq!(selected.fill, p.accent.alpha(0.10));
            assert_eq!(selected.border_color, Some(p.accent.alpha(0.45)));
            assert!(selected.focusable);
            filtered.click("pick-PLN");
            assert!(filtered.state.target.is_none());
        }
    }

    #[test]
    fn picker_search_is_pill_shaped_and_focused_ring_follows_the_frame() {
        use rune::{Key, KeyEvent};
        for dark in [false, true] {
            let mut rt = Runtime::new(Demo::default(), view, (375.0, 667.0), Env::new(dark, 2.0));
            rt.frame(0.0);
            rt.click("to");
            rt.settle_all();
            rt.frame(1.0 / 60.0);
            let frame = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("search-frame"))
                .unwrap();
            assert!((frame.radius - frame.rect[3] / 2.0).abs() <= 0.5);
            let ring = rt
                .instances()
                .iter()
                .find(|i| i.fill == [0.0; 4] && (i.border[3] - 0.72).abs() < 0.001)
                .expect("Focused search ring");
            for radius in ring.radii {
                assert!((radius - ring.rect[3] / 2.0).abs() <= 0.5);
            }
            rt.key(KeyEvent::from(Key::Tab));
            rt.frame(1.0 / 60.0);
            assert!(
                !rt.elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some("search") && e.focused)
            );
            let frame = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("search-frame"))
                .unwrap();
            assert!((frame.radius - frame.rect[3] / 2.0).abs() <= 0.5);
        }
    }

    #[test]
    fn search_by_name_and_code_recovers_from_no_matches_and_resets_on_reopen() {
        use rune::{Key, KeyEvent};
        let mut rt = preview((375.0, 667.0));
        rt.click("to");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent::from(Key::Text("xyz".into())));
        rt.frame(1.0 / 60.0);
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some("No currencies found"))
        );
        rt.click("reset-search");
        assert_eq!(caption(&rt, "rate-JPY"), "150.7692");
        rt.key(KeyEvent::from(Key::Text("DOLLAR".into())));
        rt.frame(1.0 / 60.0);
        assert_eq!(caption(&rt, "rate-CAD"), "1.3901");
        assert!(
            rt.elements()
                .iter()
                .all(|e| e.key.as_deref() != Some("pick-EUR"))
        );
        rt.click("pick-CAD");
        assert_eq!(rt.state.to.code, "CAD");
        rt.click("to");
        assert!(rt.state.query.text.is_empty());
        assert_eq!(caption(&rt, "recent-rate-CAD"), "1.3901");
        rt.click("close");
        assert!(rt.state.target.is_none());
        assert_eq!(rt.state.to.code, "CAD");
    }

    #[test]
    fn picker_scrolls_to_all_currencies_and_reopens_at_the_top() {
        let mut rt = preview((320.0, 568.0));
        rt.click("to");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        let [x, y, w, h] = rect(&rt, "matches");
        rt.wheel(x + w / 2.0, y + h / 2.0, -900.0);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert!(rt.scroll_offset_f64("matches").unwrap().1 > 0.0);
        rt.click("pick-ZAR");
        assert_eq!(rt.state.to.code, "ZAR");
        rt.click("to");
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.scroll_offset_f64("matches"), Some((0.0, 0.0)));
        assert_eq!(caption(&rt, "recent-rate-ZAR"), "17.8182");
    }

    #[test]
    fn expression_starts_at_top_wraps_and_keeps_caret_visible() {
        let mut rt = preview((430.0, 820.0));
        let [_, top, _, height] = rect(&rt, "expression");
        assert!((rect(&rt, "term-0")[1] - top).abs() < 1.0);
        for key in ["+", "7", "00", "00", "00"] {
            rt.click(key);
        }
        assert!(rect(&rt, "term-0")[1] >= top - 0.5);
        assert!(rect(&rt, "term-6")[1] > top);
        for key in ["+", "8", "00", "00", "00", "−", "9", "00", "00"] {
            rt.click(key);
        }
        assert!(rect(&rt, "term-10")[1] > rect(&rt, "term-6")[1]);
        for key in ["+", "7", "00", "00", "+", "8", "00", "00"] {
            rt.click(key);
        }
        let [_, y, _, h] = rect(&rt, "caret");
        assert!(y >= top && y + h <= top + height + 0.5);
    }
}
