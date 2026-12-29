use super::*;
use std::collections::BTreeMap;
use std::ops::Range;
mod navigation;
use navigation::{CalendarView, Month};

const MONTH: &str = "January 2025";
const TODAY_DAY: u8 = 31;
const YESTERDAY: Date = Date::January(TODAY_DAY - 1);
const WEEK_AGO: Date = Date::January(TODAY_DAY - 7);
const DEFAULT: Date = Date::January(3);
const TRIGGER: &str = "calculation-rate-date";
const CLOSE: &str = "rate-date-close";
const DAY_HEADER_GAP: f32 = 3.0;
const WEEKDAYS_HEIGHT: f32 = 22.0;
const SIX_WEEK_GRID_GAP: f32 = 11.0;
const SIX_WEEK_ROW_GAP: f32 = 3.0;
const COMPACT_ROW_GAP: f32 = 1.5;
const MIN_DAY_HEIGHT: f32 = 28.0;
static CALENDAR: Icon = Icon {
    name: "rate-date-calendar-outline",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3v4m10-4v4M3 10h18"/></g>"#,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Date {
    Latest,
    January(u8),
    Historical(Month, u8),
}

impl Date {
    fn caption(self) -> String {
        match self {
            Self::Latest => "Latest".into(),
            Self::January(day) => format!("Jan {day}"),
            Self::Historical(month, day) => format!("{} {day}, {}", month.short_name(), month.year),
        }
    }

    fn month(self) -> Month {
        match self {
            Self::Latest | Self::January(_) => Month::LATEST,
            Self::Historical(month, _) => month,
        }
    }

    fn rate(self, from: Currency, to: Currency) -> f64 {
        let pln = |currency: Currency| {
            // Illustrative prices use the Studio picker’s latest quote as a baseline.
            let latest = currency.rate_to(PLN).parse::<f64>().unwrap_or(1.0);
            let adjustment = match (self, currency.code) {
                (Self::January(day), "USD") => f64::from(32 - day) * 0.002,
                (Self::January(day), "EUR") => f64::from(32 - day) * 0.001,
                (Self::January(day), "GBP") => f64::from(32 - day) * 0.003,
                (Self::Historical(month, day), "USD" | "EUR" | "GBP") => {
                    let months_back = f64::from(Month::LATEST.index() - month.index());
                    let weight = match currency.code {
                        "USD" => 1.0,
                        "EUR" => 0.5,
                        _ => 1.5,
                    };
                    weight * (months_back * 0.002 + f64::from(32 - day) * 0.002)
                }
                _ => 0.0,
            };
            latest - adjustment
        };
        pln(from) / pln(to)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Calculation,
    Amount(usize),
}

impl Scope {
    fn trigger(self) -> String {
        match self {
            Self::Calculation => TRIGGER.into(),
            Self::Amount(index) => format!("term-{index}"),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Edit {
    scope: Scope,
    choice: Option<Date>,
    calendar: CalendarView,
    expression_overflows: bool,
}

#[derive(Default)]
pub(super) struct Dates {
    single_rate: bool,
    calculation: Option<Date>,
    amounts: BTreeMap<usize, Date>,
    pub(super) edit: Option<Edit>,
}

#[cfg(test)]
fn single_rate_demo() -> Demo {
    Demo {
        dates: Some(Dates::single_rate()),
        ..Demo::default()
    }
}

#[cfg(test)]
fn mixed_date_demo() -> Demo {
    Demo {
        dates: Some(Dates {
            amounts: BTreeMap::from([(0, Date::January(1)), (2, Date::January(2))]),
            ..Dates::default()
        }),
        ..Demo::default()
    }
}

impl Dates {
    pub(super) fn single_rate() -> Self {
        Self {
            single_rate: true,
            ..Self::default()
        }
    }

    pub(super) fn uses_latest_rate(&self) -> bool {
        self.single_rate && self.calculation_date() == Date::Latest
    }

    pub(super) fn shows_amount_dates(&self) -> bool {
        !self.single_rate
    }

    pub(super) fn reset(&mut self) {
        if self.shows_amount_dates() {
            *self = Self::default();
        }
    }

    pub(super) fn keep_amounts(&mut self, tokens: &[Token]) {
        self.amounts
            .retain(|index, _| matches!(tokens.get(*index), Some(Token::Amount(..))));
    }

    fn calculation_date(&self) -> Date {
        self.calculation.unwrap_or(if self.single_rate {
            Date::Latest
        } else {
            DEFAULT
        })
    }

    fn amount_date(&self, index: usize) -> Date {
        self.amounts
            .get(&index)
            .copied()
            .unwrap_or_else(|| self.calculation_date())
    }

    fn editor(&self, scope: Scope) -> Edit {
        let choice = match scope {
            Scope::Calculation if self.single_rate => Some(self.calculation_date()),
            Scope::Calculation => self.calculation,
            Scope::Amount(index) => self.amounts.get(&index).copied(),
        };
        let calendar = CalendarView::new(choice.map_or(Month::LATEST, Date::month));
        Edit {
            scope,
            choice,
            calendar,
            expression_overflows: false,
        }
    }

    pub(super) fn result(&self, s: &Demo) -> Cow<'static, str> {
        if s.tokens.is_empty() {
            return "0".into();
        }
        let mut total = 0.0;
        let mut sign = 1.0;
        for (index, token) in s.tokens.iter().enumerate() {
            match token {
                Token::Amount(code, n) => {
                    let Ok(amount) = n.parse::<f64>() else {
                        return "—".into();
                    };
                    total +=
                        sign * amount * self.amount_date(index).rate(code.unwrap_or(s.from), s.to);
                }
                Token::Op("+") => sign = 1.0,
                Token::Op("−") => sign = -1.0,
                _ => return "—".into(),
            }
        }
        if !matches!(s.tokens.last(), Some(Token::Amount(..))) {
            return "—".into();
        }
        let mut formatted = format!("{total:.2}");
        let prefix = usize::from(total < 0.0);
        let mut point = formatted.len() - 3;
        while point > prefix + 3 {
            point -= 3;
            formatted.insert(point, ',');
        }
        formatted.into()
    }

    pub(super) fn picker_rate(&self, from: Currency, to: Currency) -> Option<String> {
        self.single_rate
            .then(|| picker::format_rate(self.calculation_date().rate(from, to)))
    }

    pub(super) fn trigger(&self, s: &Demo, p: &Palette, (w, h): (f32, f32)) -> El {
        if self.single_rate {
            return self.single_rate_trigger(s, p, w, h < SHORT_DISPLAY_HEIGHT);
        }
        let date = self.calculation_date();
        let mut amount_dates = s
            .tokens
            .iter()
            .enumerate()
            .filter(|&(index, token)| {
                matches!(token, Token::Amount(..))
                    && s.tokens.get(index + 1) != Some(&Token::Op("%"))
            })
            .map(|(index, _)| self.amount_date(index));
        let first = amount_dates.next().unwrap_or(date);
        let mixed = amount_dates.any(|next| next != first);
        let top = if mixed {
            "Mixed dates".to_owned()
        } else {
            let rate = picker::format_rate(first.rate(s.from, s.to));
            format!("1 {} = {rate} {}", s.from.code, s.to.code)
        };
        let scope = if !mixed && first != date {
            format!("All amounts · {}", first.caption())
        } else if self.calculation.is_some() {
            format!("This calculation · {}", date.caption())
        } else {
            format!("Default · {}", date.caption())
        };
        let active = self
            .edit
            .is_some_and(|edit| edit.scope == Scope::Calculation);
        button(TRIGGER, &format!("Calculation date, {top}, {scope}"))
            .h(40.0)
            .px(9.0)
            .gap(6.0)
            .radius(11.0)
            .fill(if active {
                p.accent.alpha(0.10)
            } else {
                p.panel
            })
            .hover(p.accent.alpha(0.10))
            .focus_ring(2.0, -2.0, p.accent)
            .expanded(active)
            .on_press(|s: &mut Demo, tx: &mut Tx| open(s, Scope::Calculation, tx))
            .child(
                col()
                    .items_end()
                    .gap(1.0)
                    .child(
                        label(
                            &top,
                            if w < 310.0 { 11.5 } else { 13.0 },
                            if mixed { 650.0 } else { 500.0 },
                            if active { p.accent } else { p.ink },
                        )
                        .key("exchange-rate"),
                    )
                    .child(label(&scope, 11.0, 500.0, p.muted).key("rate-date-scope")),
            )
            .child(icon(&CHEVRON, 13.0).color(if active { p.accent } else { p.muted }))
    }

    fn single_rate_trigger(&self, s: &Demo, p: &Palette, w: f32, short_display: bool) -> El {
        let date = match self.calculation_date() {
            Date::Latest => "Today".into(),
            YESTERDAY => "Yesterday".into(),
            Date::January(day) => format!("Jan {day}, 2025"),
            date @ Date::Historical(..) => date.caption(),
        };
        let rate = picker::format_rate(self.calculation_date().rate(s.from, s.to));
        let quote = format!("1 {} = {rate} {}", s.from.code, s.to.code);
        let active = self.edit.is_some();
        let rate_size = if w < 310.0 {
            10.5
        } else if w < 350.0 {
            11.5
        } else {
            13.0
        };
        button(TRIGGER, &format!("Rate date, {date}, {quote}"))
            // The 44-point target extends beyond the 36-point header without moving the expression.
            .h(44.0)
            .my(-4.0)
            .shrink()
            .gap(if w < 350.0 { 6.0 } else { 9.0 })
            .radius(9.0)
            .hover(Color::TRANSPARENT)
            .press(Color::TRANSPARENT)
            .hover_group_pointer()
            .focus_ring(2.0, -2.0, p.accent)
            .expanded(active)
            .on_press(move |s: &mut Demo, tx: &mut Tx| {
                open(s, Scope::Calculation, tx);
                if short_display {
                    tx.read_scroll_offset("expression", |s: &mut Demo, position, _| {
                        if let Some(edit) = s.dates.as_mut().and_then(|dates| dates.edit.as_mut()) {
                            edit.expression_overflows =
                                position.is_some_and(|position| position.max[1] > 0.0);
                        }
                    });
                }
            })
            .child(
                col()
                    .items_end()
                    .shrink()
                    .gap(1.0)
                    .child(
                        label(&quote, rate_size, 500.0, p.muted)
                            .key("exchange-rate")
                            .wrap()
                            .align(rune::Align::End),
                    )
                    .child(
                        label(&date, 11.0, 500.0, if active { p.accent } else { p.muted })
                            .key("rate-date-scope"),
                    ),
            )
            .child(
                row()
                    .key("rate-date-icon")
                    .instant_changes()
                    .size(36.0, 36.0)
                    .radius(18.0)
                    .center()
                    .fill(if active {
                        p.accent.alpha(0.13)
                    } else {
                        p.panel
                    })
                    .border(
                        1.0,
                        if active {
                            p.accent.alpha(0.55)
                        } else {
                            p.ink.alpha(0.11)
                        },
                    )
                    .group_fill(if active { p.accent.alpha(0.13) } else { p.key })
                    .child(icon(&CALENDAR, 18.0).color(if active { p.accent } else { p.ink })),
            )
    }

    pub(super) fn amount(
        &self,
        index: usize,
        code: Currency,
        value: &str,
        face: El,
        p: &Palette,
    ) -> El {
        let scope = Scope::Amount(index);
        let active = self.edit.is_some_and(|edit| edit.scope == scope);
        let choice = self.amounts.get(&index);
        let date = self.amount_date(index).caption();
        let accessible_date = if choice.is_some() {
            date
        } else {
            format!("{date}, calculation date")
        };
        let mut amount = col()
            .role("button")
            .label(format!(
                "Rate date for {}{value}, {accessible_date}",
                code.symbol
            ))
            .focusable(true)
            .expanded(active)
            .radius(9.0)
            .px(5.0)
            .pb(2.0)
            .gap(1.0)
            .items_start()
            .hover(p.accent.alpha(0.07))
            .press(p.accent.alpha(0.14))
            .focus_ring(2.0, -2.0, p.accent)
            .on_press(move |s: &mut Demo, tx: &mut Tx| open(s, scope, tx))
            .child(face.key(format!("amount-digits-{index}")));
        if active {
            amount = amount.fill(p.accent.alpha(0.12));
        }
        if let Some(date) = choice {
            amount = amount.child(
                label(&date.caption(), 11.5, 550.0, p.accent).key(format!("amount-date-{index}")),
            );
        }
        amount
    }

    pub(super) fn panel(
        &self,
        s: &Demo,
        p: &Palette,
        (w, viewport_height): (f32, f32),
        keypad_height: f32,
        available_height: f32,
        first_expression_line: Range<f32>,
    ) -> Option<(f32, El)> {
        let edit = self.edit?;
        let (heading, inherited) = match edit.scope {
            Scope::Calculation if self.single_rate => ("Rate date".into(), None),
            Scope::Calculation => (
                "Calculation date".into(),
                Some(format!("Use default · {}", DEFAULT.caption())),
            ),
            Scope::Amount(index) => {
                let Token::Amount(code, n) = &s.tokens[index] else {
                    unreachable!();
                };
                (
                    format!("Rate date · {}{n}", code.unwrap_or(s.from).symbol),
                    Some(format!(
                        "Use calculation date · {}",
                        self.calculation_date().caption()
                    )),
                )
            }
        };
        let roomy = ((keypad_height - 425.0) / 109.0).clamp(0.0, 1.0);
        let (compact, spacing, h, roomy) = if self.single_rate {
            let regular = SheetSpacing::regular(roomy);
            if regular.preferred_height(w, false, roomy) <= keypad_height {
                (false, regular, keypad_height, roomy)
            } else if viewport_height < SHORT_DISPLAY_HEIGHT {
                let overlay = SheetSpacing::regular(1.0);
                let natural_height = overlay.preferred_height(w, false, 1.0).ceil();
                let natural_top = viewport_height - natural_height;
                // A scrolled expression can start mid-line. Cover the input when its visible
                // first line would be cut, leaving the From and quote row above the sheet.
                let top = if edit.expression_overflows || natural_top < first_expression_line.end {
                    first_expression_line.start - 3.0
                } else {
                    natural_top
                };
                let height = (viewport_height - top)
                    .max(keypad_height)
                    .min(viewport_height);
                (false, overlay, height, 1.0)
            } else {
                let compact = SheetSpacing::compact();
                let preferred = compact.preferred_height(w, true, roomy);
                (
                    true,
                    compact,
                    keypad_height.max(preferred.min(available_height)),
                    roomy,
                )
            }
        } else {
            let compact = keypad_height < 405.0;
            (compact, SheetSpacing::mixed(compact), keypad_height, roomy)
        };
        let content_width = w - 2.0 * spacing.margin;
        let options = if let Some(inherited) = inherited {
            row()
                .w_full()
                .gap(8.0)
                .child(
                    option("rate-date-inherit", &inherited, None, edit, p)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(option("rate-date-latest", "Latest", Some(Date::Latest), edit, p).w(72.0))
        } else {
            quick_dates(edit, p, content_width, spacing.quick_height)
        };
        let calendar = if self.single_rate {
            single_rate_calendar(
                edit,
                p,
                content_width,
                h - spacing.fixed_height(),
                compact,
                roomy,
            )
        } else {
            mixed_date_calendar(edit, p, w, compact)
        };
        let mut panel = col()
            .absolute(0.0, viewport_height - h)
            .size(w, h)
            .key("rate-date-panel")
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
            .label(heading.clone())
            .modal_tx(true, close)
            .focus_return(edit.scope.trigger())
            .px(spacing.margin)
            .py(spacing.vertical_margin)
            .gap(spacing.panel_gap)
            .corners([24.0, 24.0, 0.0, 0.0])
            .fill(p.panel)
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .pl(if self.single_rate { 0.0 } else { 3.0 })
                    .child(label(&heading, 23.0, 650.0, p.ink).key("rate-date-heading"))
                    .child(
                        button(CLOSE, "Close rate date")
                            .size(spacing.close_size, spacing.close_size)
                            .radius(spacing.close_size / 2.0)
                            .fill(p.key)
                            .focus_ring(2.0, -2.0, p.accent)
                            .on_press(close)
                            .child(icon(&picker::CLOSE, 16.0).color(p.ink)),
                    ),
            )
            .child(
                col()
                    .key("rate-date-content")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(spacing.content_gap)
                    .scroll(rune::ScrollSpec::default())
                    .child(options)
                    .child(calendar),
            );
        if self.single_rate && edit.calendar.can_go_back() {
            panel = panel.on_key_preview(navigation::keyboard_back);
        }
        if !self.single_rate {
            panel = panel.child(
                button("rate-date-apply", "Apply rate date")
                    .w_full()
                    .h(if compact { 40.0 } else { 46.0 })
                    .radius(13.0)
                    .fill(p.accent)
                    .focus_ring(2.0, -3.0, p.bg)
                    .on_press(commit)
                    .child(label("Apply", 15.0, 650.0, p.bg)),
            );
        }
        let display_reserve = if self.single_rate && compact {
            (h - keypad_height).max(0.0)
        } else {
            0.0
        };
        Some((display_reserve, panel))
    }
}

struct SheetSpacing {
    margin: f32,
    vertical_margin: f32,
    close_size: f32,
    panel_gap: f32,
    content_gap: f32,
    quick_height: f32,
}

impl SheetSpacing {
    fn regular(roomy: f32) -> Self {
        Self {
            margin: 18.0,
            vertical_margin: 18.0,
            close_size: 40.0,
            panel_gap: 14.0 + 8.0 * roomy,
            content_gap: 18.0,
            quick_height: 42.0,
        }
    }

    fn compact() -> Self {
        Self {
            margin: 12.0,
            vertical_margin: 5.0,
            close_size: 32.0,
            panel_gap: 5.0,
            content_gap: 4.0,
            quick_height: 32.0,
        }
    }

    fn mixed(compact: bool) -> Self {
        let margin = if compact { 12.0 } else { 18.0 };
        let gap = if compact { 7.0 } else { 14.0 };
        Self {
            margin,
            vertical_margin: margin,
            close_size: 36.0,
            panel_gap: gap,
            content_gap: gap,
            quick_height: 42.0,
        }
    }

    fn fixed_height(&self) -> f32 {
        2.0 * self.vertical_margin
            + self.close_size
            + self.panel_gap
            + self.quick_height
            + self.content_gap
    }

    fn preferred_height(&self, width: f32, compact: bool, roomy: f32) -> f32 {
        // Keep the frame still when changing views, including months with six weeks.
        let day = preferred_day_height(width - 2.0 * self.margin);
        let days = DayCalendarSpacing::new(compact, roomy, true).fixed_height()
            + days_height(day, compact, roomy);
        self.fixed_height() + days.max(navigation::preferred_period_height(compact))
    }
}

fn open(s: &mut Demo, scope: Scope, tx: &mut Tx) {
    let dates = s.dates.as_mut().unwrap();
    dates.edit = Some(dates.editor(scope));
    if dates.single_rate {
        tx.scroll_to_instant("rate-date-content", 0.0, 0.0);
    }
    tx.focus(CLOSE, false);
    tx.animated();
}

fn close(s: &mut Demo, tx: &mut Tx) {
    s.dates.as_mut().unwrap().edit = None;
    tx.animated();
}

fn commit(s: &mut Demo, tx: &mut Tx) {
    let previous = s.result();
    let dates = s.dates.as_mut().unwrap();
    let Some(edit) = dates.edit else {
        return;
    };
    match (edit.scope, edit.choice) {
        (Scope::Calculation, choice) => dates.calculation = choice,
        (Scope::Amount(index), Some(date)) => {
            dates.amounts.insert(index, date);
        }
        (Scope::Amount(index), None) => {
            dates.amounts.remove(&index);
        }
    }
    close(s, tx);
    s.recalculated(previous);
}

fn choice_button(key: &str, name: &str, choice: Option<Date>, edit: Edit, p: &Palette) -> El {
    let selected = edit.choice == choice;
    button(key, name)
        .a11y_selected(selected)
        .hover(p.accent.alpha(0.10))
        .press(p.accent.alpha(0.15))
        .focus_ring(2.0, -2.0, p.accent)
        .on_press(move |s: &mut Demo, tx: &mut Tx| {
            if let Some(dates) = s.dates.as_mut()
                && let Some(edit) = dates.edit.as_mut()
            {
                edit.choice = choice;
                if dates.single_rate {
                    commit(s, tx);
                } else {
                    tx.instant();
                }
            }
        })
}

fn quick_dates(edit: Edit, p: &Palette, width: f32, height: f32) -> El {
    let segments = [
        ("rate-date-today", "Today", Date::Latest),
        ("rate-date-yesterday", "Yesterday", YESTERDAY),
        ("rate-date-week-ago", "7 days ago", WEEK_AGO),
    ];
    let inset = 4.0;
    let divider = |index: f32, key: &str| {
        row()
            .key(key)
            .absolute(width * index / 3.0 - 0.5, (height - 19.0) / 2.0)
            .size(1.0, 19.0)
            .fill(p.ink.alpha(0.17))
    };
    let group = row()
        .key("rate-date-quick")
        .role("group")
        .label("Quick dates")
        .w_full()
        .h(height)
        .clip_rounded(height / 2.0)
        .fill(p.key)
        .children(segments.map(|(key, name, date)| {
            let selected = edit.choice == Some(date);
            choice_button(key, name, Some(date), edit, p)
                .grow(1.0)
                .min_w(0.0)
                .h(height)
                .padding(inset)
                .press_scale(1.0)
                .hover(Color::TRANSPARENT)
                .press(Color::TRANSPARENT)
                .hover_group_pointer()
                .press_group()
                .focus_ring(2.0, -2.0, p.accent)
                .child(
                    row()
                        .key(format!("{key}-face"))
                        .w_full()
                        .h_full()
                        .center()
                        .radius(height / 2.0 - inset)
                        .fill(Color::TRANSPARENT)
                        .group_fill(p.ink.alpha(0.035))
                        .group_press()
                        .press(p.ink.alpha(0.05))
                        .child(label(
                            name,
                            14.0,
                            600.0,
                            if selected { p.accent } else { p.ink },
                        )),
                )
        }))
        .child(divider(1.0, "rate-date-quick-divider-1"))
        .child(divider(2.0, "rate-date-quick-divider-2"));
    if let Some(index) = segments
        .iter()
        .position(|&(_, _, date)| edit.choice == Some(date))
    {
        group.child(
            row()
                .key("rate-date-quick-underline")
                .absolute(width * (index as f32 + 0.5) / 3.0 - 14.0, height - 2.0)
                .size(28.0, 2.0)
                .radius(1.0)
                .fill(p.accent),
        )
    } else {
        group
    }
}

fn option(key: &str, name: &str, choice: Option<Date>, edit: Edit, p: &Palette) -> El {
    let selected = edit.choice == choice;
    choice_button(key, name, choice, edit, p)
        .h(38.0)
        .px(7.0)
        .radius(10.0)
        .fill(if selected {
            p.accent.alpha(0.12)
        } else {
            p.key
        })
        .border(1.0, p.accent.alpha(if selected { 0.50 } else { 0.0 }))
        .child(label(
            name,
            13.0,
            600.0,
            if selected { p.accent } else { p.ink },
        ))
}

fn preferred_day_height(width: f32) -> f32 {
    (width / 7.0 - 6.0).floor().clamp(MIN_DAY_HEIGHT, 46.0)
}

fn regular_row_gap(roomy: f32) -> f32 {
    8.0 + 7.0 * roomy
}

fn days_height(day_height: f32, compact: bool, roomy: f32) -> f32 {
    if compact {
        6.0 * day_height + 5.0 * COMPACT_ROW_GAP
    } else {
        let six_weeks = 6.0 * day_height + 5.0 * SIX_WEEK_ROW_GAP;
        let five_weeks = 5.0 * day_height + 4.0 * regular_row_gap(roomy);
        six_weeks.max(five_weeks)
    }
}

struct DayCalendarSpacing {
    nav_height: f32,
    header_gap: f32,
    weekdays_height: f32,
    grid_gap: f32,
}

impl DayCalendarSpacing {
    fn new(compact: bool, roomy: f32, six_weeks: bool) -> Self {
        Self {
            nav_height: navigation::header_height(compact),
            header_gap: if compact { 2.0 } else { DAY_HEADER_GAP },
            weekdays_height: if compact { 16.0 } else { WEEKDAYS_HEIGHT },
            grid_gap: if compact {
                2.0
            } else if six_weeks {
                SIX_WEEK_GRID_GAP
            } else {
                4.0 + 5.0 * roomy
            },
        }
    }

    fn fixed_height(&self) -> f32 {
        self.nav_height + self.header_gap + self.weekdays_height + self.grid_gap
    }
}

fn single_rate_calendar(
    edit: Edit,
    p: &Palette,
    width: f32,
    available: f32,
    compact: bool,
    roomy: f32,
) -> El {
    if edit.calendar.can_go_back() {
        return navigation::pick_period(edit.calendar, p, width, available, compact);
    }
    let month = edit.calendar.days;
    let spacing = DayCalendarSpacing::new(compact, roomy, month.weeks() == 6);
    let row_gap = |month: Month| {
        if compact {
            COMPACT_ROW_GAP
        } else if month.weeks() == 6 {
            SIX_WEEK_ROW_GAP
        } else {
            regular_row_gap(roomy)
        }
    };
    let preferred = preferred_day_height(width);
    let day_height = if compact {
        let visible_days = available - spacing.fixed_height();
        ((visible_days - 5.0 * COMPACT_ROW_GAP) / 6.0)
            .floor()
            .clamp(MIN_DAY_HEIGHT, preferred)
    } else {
        preferred
    };
    let max_days_height = days_height(day_height, compact, roomy);
    let pages = navigation::month_pages(width, max_days_height, month, |page| {
        month_days(
            edit,
            p,
            page,
            day_height,
            row_gap(page),
            true,
            page == month,
            compact,
        )
    });
    let grid = navigation::swipe_area(
        col()
            .w_full()
            .gap(spacing.grid_gap)
            .child(weekdays(
                p,
                spacing.weekdays_height,
                if compact { 11.0 } else { 12.0 },
            ))
            .child(pages),
    );
    col()
        .key("rate-date-calendar")
        .w_full()
        .gap(spacing.header_gap)
        .child(navigation::days_header(month, p, width, spacing.nav_height))
        .child(grid)
}

fn mixed_date_calendar(edit: Edit, p: &Palette, width: f32, compact: bool) -> El {
    let day_height = if compact {
        30.0
    } else {
        (width * 0.116).clamp(38.0, 48.0).floor()
    };
    col()
        .key("rate-date-calendar")
        .w_full()
        .padding(if compact { 7.0 } else { 9.0 })
        .gap(4.0)
        .radius(14.0)
        .fill(p.key)
        .child(
            row()
                .w_full()
                .center()
                .child(label(MONTH, 15.0, 650.0, p.ink)),
        )
        .child(
            col()
                .w_full()
                .gap(2.0)
                .child(weekdays(p, if compact { 18.0 } else { 22.0 }, 11.0))
                .child(month_days(
                    edit,
                    p,
                    Month::LATEST,
                    day_height,
                    2.0,
                    false,
                    true,
                    false,
                )),
        )
}

fn weekdays(p: &Palette, height: f32, size: f32) -> El {
    let mut weekdays = row().w_full();
    for day in ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] {
        weekdays = weekdays.child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(height)
                .center()
                .child(label(day, size, 550.0, p.muted)),
        );
    }
    weekdays
}

fn month_days(
    edit: Edit,
    p: &Palette,
    month: Month,
    day_height: f32,
    row_gap: f32,
    single_rate: bool,
    interactive: bool,
    compact: bool,
) -> El {
    let first = month.first_weekday();
    let last = month.last_day();
    let mut days = col().w_full().gap(row_gap);
    for week in 0..month.weeks() {
        let mut line = row().w_full();
        if interactive {
            line = line.key(format!("rate-date-week-{}", week + 1));
        }
        for column in 0..7 {
            let day = (week * 7 + column + 1).checked_sub(first);
            let cell =
                if let Some(day) = day.filter(|day| (1..=last).contains(day)) {
                    // In the single-date demo, January 31 uses the same quote as Today.
                    let today = single_rate && month == Month::LATEST && day == TODAY_DAY;
                    let date = if today {
                        Date::Latest
                    } else if month == Month::LATEST {
                        Date::January(day)
                    } else {
                        Date::Historical(month, day)
                    };
                    let selected = edit.choice == Some(date);
                    let control = if interactive {
                        let mut caption = format!("{} {day}, {}", month.name(), month.year);
                        if today {
                            caption.push_str(", Today");
                        }
                        choice_button(
                            &format!("rate-date-day-{day}"),
                            &caption,
                            Some(date),
                            edit,
                            p,
                        )
                    } else {
                        row().center()
                    };
                    let numeral = label(
                        &day.to_string(),
                        if single_rate && day_height >= 36.0 {
                            16.0
                        } else {
                            14.0
                        },
                        if selected { 650.0 } else { 500.0 },
                        if selected { p.bg } else { p.ink },
                    );
                    if single_rate {
                        let face = if selected { p.accent } else { p.key };
                        let face_size = if compact {
                            (day_height - 4.0).min(28.0)
                        } else {
                            day_height
                        };
                        let disc = row()
                            .size(face_size, face_size)
                            .center()
                            .radius(face_size / 2.0)
                            .fill(face)
                            .child(numeral);
                        if interactive {
                            control
                                .hover(Color::TRANSPARENT)
                                .press(Color::TRANSPARENT)
                                .hover_group_pointer()
                                .radius(day_height / 2.0)
                                .focus_ring(2.0, -1.0, if selected { p.ink } else { p.accent })
                                .child(disc.key(format!("rate-date-day-face-{day}")).group_fill(
                                    face.mix(if selected { p.bg } else { p.ink }, 0.10),
                                ))
                        } else {
                            control.child(disc)
                        }
                    } else {
                        control.radius(9.0).child(
                            row()
                                .size(day_height - 2.0, day_height - 2.0)
                                .center()
                                .radius(9.0)
                                .fill(if selected {
                                    p.accent
                                } else {
                                    Color::TRANSPARENT
                                })
                                .child(numeral),
                        )
                    }
                } else if interactive {
                    row().key(format!("rate-date-blank-{week}-{column}"))
                } else {
                    row()
                };
            line = line.child(cell.grow(1.0).min_w(0.0).h(day_height));
        }
        days = days.child(line);
    }
    days
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{ElementInfo, Env, Key, KeyEvent, Runtime, TouchPhase};

    fn preview(size: (f32, f32), dark: bool) -> Runtime<Demo> {
        let mut rt = Runtime::new(mixed_date_demo(), view, size, Env::new(dark, 1.0));
        rt.frame(0.0);
        rt
    }

    fn element(rt: &Runtime<Demo>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|el| !el.exiting && el.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("Missing {key}"))
    }

    fn caption(rt: &Runtime<Demo>, key: &str) -> String {
        element(rt, key).text.unwrap()
    }

    fn settle(rt: &mut Runtime<Demo>) {
        rt.settle_all();
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn calendar_navigation_keeps_the_quote_pending_until_a_day_is_picked() {
        for dark in [false, true] {
            let mut rt = Runtime::new(
                single_rate_demo(),
                view,
                (414.0, 896.0),
                Env::new(dark, 1.0),
            );
            rt.frame(0.0);
            let result = caption(&rt, "result");
            let quote = caption(&rt, "exchange-rate");
            let accent = Palette::new(dark).accent;
            rt.click(TRIGGER);
            settle(&mut rt);
            assert!(element(&rt, "rate-date-next-month").disabled);
            let jan31 = element(&rt, "rate-date-day-31");
            assert_eq!(jan31.visible, jan31.rect);
            rt.click("rate-date-prev-month");
            settle(&mut rt);
            let dec31 = element(&rt, "rate-date-day-31");
            assert_eq!(dec31.accessible_name.as_deref(), Some("December 31, 2024"));
            assert_eq!(dec31.visible, dec31.rect);
            let dec30 = element(&rt, "rate-date-day-30");
            assert_eq!(dec30.visible, dec30.rect);
            assert!(rt.find("rate-date-week-6").is_some());
            rt.click("rate-date-month-trigger");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-year-trigger").focused);
            assert_eq!(
                element(&rt, "rate-date-month-12").border_color,
                Some(accent)
            );
            rt.click("rate-date-year-trigger");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-year-2024").focused);
            assert_eq!(
                element(&rt, "rate-date-year-2024").border_color,
                Some(accent)
            );
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.find("rate-date-months").is_some());
            assert!(element(&rt, "rate-date-year-trigger").focused);
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.find("rate-date-day-grid").is_some());
            assert!(element(&rt, "rate-date-month-trigger").focused);
            assert_eq!(caption(&rt, "result"), result);
            assert_eq!(caption(&rt, "exchange-rate"), quote);

            rt.click("rate-date-year-trigger");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-year-2024").focused);
            rt.key(KeyEvent::from(Key::Escape));
            settle(&mut rt);
            assert!(rt.find("rate-date-day-grid").is_some());
            assert!(element(&rt, "rate-date-year-trigger").focused);
            rt.click("rate-date-year-trigger");
            settle(&mut rt);
            rt.click("rate-date-year-2024");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-year-trigger").focused);
            rt.click("rate-date-month-9");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-month-trigger").focused);
            assert!(rt.find("rate-date-day-31").is_none());
            let sep30 = element(&rt, "rate-date-day-30");
            assert_eq!(sep30.accessible_name.as_deref(), Some("September 30, 2024"));
            assert_eq!(sep30.visible, sep30.rect);
            rt.click(CLOSE);
            settle(&mut rt);
            assert_eq!(caption(&rt, "result"), result);
            assert_eq!(caption(&rt, "exchange-rate"), quote);

            rt.click(TRIGGER);
            settle(&mut rt);
            rt.click("rate-date-month-trigger");
            settle(&mut rt);
            assert!(element(&rt, "rate-date-month-2").disabled);
            rt.click("rate-date-month-2");
            assert!(rt.find("rate-date-months").is_some());
            rt.click("rate-date-prev-year");
            settle(&mut rt);
            rt.click("rate-date-month-2");
            settle(&mut rt);
            assert!(rt.find("rate-date-day-30").is_none());
            let feb29 = element(&rt, "rate-date-day-29");
            assert_eq!(feb29.accessible_name.as_deref(), Some("February 29, 2024"));
            assert_eq!(feb29.visible, feb29.rect);
            rt.click("rate-date-day-29");
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert_eq!(caption(&rt, "rate-date-scope"), "Feb 29, 2024");
            assert_ne!(caption(&rt, "result"), result);
            assert_ne!(caption(&rt, "exchange-rate"), quote);
            rt.click(TRIGGER);
            settle(&mut rt);
            assert_eq!(element(&rt, "rate-date-day-face-29").fill, accent);
            rt.click("rate-date-year-trigger");
            settle(&mut rt);
            rt.click("rate-date-yesterday");
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert_eq!(caption(&rt, "rate-date-scope"), "Yesterday");
        }
    }

    #[test]
    fn calendar_navigation_respects_the_start_date_and_common_years() {
        let mut rt = Runtime::new(
            single_rate_demo(),
            view,
            (414.0, 896.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        let result = caption(&rt, "result");
        let quote = caption(&rt, "exchange-rate");
        rt.click(TRIGGER);
        settle(&mut rt);

        rt.click("rate-date-year-trigger");
        settle(&mut rt);
        rt.click("rate-date-year-2014");
        settle(&mut rt);
        assert!(element(&rt, "rate-date-prev-year").disabled);
        rt.click("rate-date-month-1");
        settle(&mut rt);
        assert!(element(&rt, "rate-date-prev-month").disabled);
        rt.click("rate-date-prev-month");
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-day-1").accessible_name.as_deref(),
            Some("January 1, 2014")
        );
        assert_eq!(caption(&rt, "result"), result);
        assert_eq!(caption(&rt, "exchange-rate"), quote);

        rt.click("rate-date-year-trigger");
        settle(&mut rt);
        rt.click("rate-date-year-2023");
        settle(&mut rt);
        rt.click("rate-date-month-2");
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-day-28").accessible_name.as_deref(),
            Some("February 28, 2023")
        );
        assert!(rt.find("rate-date-day-29").is_none());
        rt.click(CLOSE);
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), result);
        assert_eq!(caption(&rt, "exchange-rate"), quote);
    }

    #[test]
    fn calendar_swipes_step_once_without_clicking_the_day() {
        let mut rt = Runtime::new(
            single_rate_demo(),
            view,
            (414.0, 896.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.click(TRIGGER);
        settle(&mut rt);
        let [left, _, width, _] = element(&rt, "rate-date-month-pages").rect;
        let [x, y, w, h] = element(&rt, "rate-date-day-15").rect;
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_move(x + 24.0, y + 1.0);
        rt.pointer_move(x + 96.0, y + 1.0);
        rt.pointer_up(x + 96.0, y + 1.0);
        rt.frame(0.06);
        let december_x = element(&rt, "rate-date-month-page-2024-12").rect[0];
        assert!(left - width < december_x && december_x < left);
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-day-15").accessible_name.as_deref(),
            Some("December 15, 2024")
        );
        assert_eq!(caption(&rt, "rate-date-scope"), "Today");

        rt.touch(1, TouchPhase::Started, x, y, 0.1);
        rt.touch(1, TouchPhase::Moved, x - 24.0, y - 1.0, 0.2);
        rt.touch(1, TouchPhase::Moved, x - 96.0, y - 1.0, 0.3);
        rt.touch(1, TouchPhase::Ended, x - 96.0, y - 1.0, 0.4);
        rt.frame(0.06);
        let january_x = element(&rt, "rate-date-month-page-2025-1").rect[0];
        assert!(left < january_x && january_x < left + width);
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-day-15").accessible_name.as_deref(),
            Some("January 15, 2025")
        );
        assert_eq!(caption(&rt, "rate-date-scope"), "Today");

        let [x, y, w, h] = element(&rt, "rate-date-day-15").rect;
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        rt.touch(2, TouchPhase::Started, x, y, 0.5);
        rt.touch(2, TouchPhase::Ended, x, y, 0.6);
        settle(&mut rt);
        assert!(rt.find("rate-date-panel").is_none());
        assert_eq!(caption(&rt, "rate-date-scope"), "Jan 15, 2025");
    }

    #[test]
    fn calendar_arrows_slide_only_the_days_and_respect_reduced_motion() {
        for (size, reduced) in [
            ((320.0, 568.0), false),
            ((320.0, 568.0), true),
            ((414.0, 896.0), false),
            ((414.0, 896.0), true),
        ] {
            let mut rt = Runtime::new(single_rate_demo(), view, size, Env::new(false, 1.0));
            rt.set_system_reduced_motion(reduced);
            rt.frame(0.0);
            rt.click(TRIGGER);
            settle(&mut rt);
            let stable_keys = [
                "rate-date-panel",
                "rate-date-month-header",
                "rate-date-quick",
                "result",
            ];
            let stable = stable_keys.map(|key| element(&rt, key).rect);
            let viewport = element(&rt, "rate-date-month-pages");
            assert!(viewport.clips);
            let [left, _, width, _] = viewport.rect;
            let quote = caption(&rt, "exchange-rate");
            let december = "rate-date-month-page-2024-12";
            let january = "rate-date-month-page-2025-1";
            assert!(element(&rt, december).inert);

            rt.click("rate-date-prev-month");
            rt.frame(0.06);
            let incoming = element(&rt, december).rect[0];
            let outgoing = element(&rt, january).rect[0];
            assert_eq!(stable_keys.map(|key| element(&rt, key).rect), stable);
            assert_eq!(caption(&rt, "exchange-rate"), quote);
            assert!(element(&rt, "rate-date-prev-month").focused);
            assert!(element(&rt, january).inert);
            assert!(rt.find_all_by_role("button", "January 15, 2025").is_empty());
            assert_eq!(rt.find_all_by_role("button", "December 15, 2024").len(), 1);
            if reduced {
                assert_eq!(incoming, left);
                assert_eq!(outgoing, left + width);
            } else {
                assert!(left - width < incoming && incoming < left);
                assert!(left < outgoing && outgoing < left + width);
                let day = element(&rt, "rate-date-day-1");
                assert!(day.visible[0] >= left);
            }

            let [x, y, w, h] = element(&rt, "rate-date-next-month").rect;
            rt.pointer_down(x + w / 2.0, y + h / 2.0);
            rt.pointer_up(x + w / 2.0, y + h / 2.0);
            rt.frame(0.04);
            if !reduced {
                assert!(element(&rt, january).rect[0] > left);
            }
            rt.frame(0.22);
            assert_eq!(element(&rt, january).rect[0], left);
            assert_eq!(stable_keys.map(|key| element(&rt, key).rect), stable);
            assert_eq!(caption(&rt, "rate-date-scope"), "Today");
        }
    }

    #[test]
    fn day_faces_leave_space_without_shrinking_hit_targets() {
        for (size, face_size, hit_width) in [
            ((280.0, 450.0), 28.0, 244.0 / 7.0),
            ((320.0, 568.0), 34.0, 284.0 / 7.0),
            ((320.0, 640.0), 28.0, 296.0 / 7.0),
        ] {
            let mut rt = Runtime::new(single_rate_demo(), view, size, Env::new(false, 1.0));
            rt.frame(0.0);
            rt.click(TRIGGER);
            settle(&mut rt);
            let first = element(&rt, "rate-date-day-8");
            let next = element(&rt, "rate-date-day-15");
            let face = element(&rt, "rate-date-day-face-8");
            let next_face = element(&rt, "rate-date-day-face-15");
            assert!(first.focusable);
            assert!((first.rect[2] - hit_width).abs() < 0.02);
            assert_eq!(face.rect[2], face_size);
            assert_eq!(face.rect[2], face.rect[3]);
            assert!(
                (face.rect[0] + face.rect[2] / 2.0 - first.rect[0] - first.rect[2] / 2.0).abs()
                    < 0.02
            );
            assert!(
                (face.rect[1] + face.rect[3] / 2.0 - first.rect[1] - first.rect[3] / 2.0).abs()
                    < 0.02
            );
            assert!(next_face.rect[1] - (face.rect[1] + face.rect[3]) >= 5.5);
            assert_eq!(next.rect[3], first.rect[3]);
            assert_eq!(
                element(&rt, "rate-date-day-face-31").fill,
                Palette::new(false).accent
            );
        }
    }

    #[test]
    fn calendar_overlays_a_stationary_calculator_and_fits_all_levels_at_compact_size() {
        for (size, chrome_height, expanded, overlay_top) in [
            ((320.0, 568.0), 0.0, false, Some(100.0)),
            ((320.0, 568.0), 32.0, false, Some(83.0)),
            ((320.0, 568.0), 32.0, true, Some(83.0)),
            ((320.0, 640.0), 0.0, false, None),
            ((414.0, 896.0), 32.0, true, None),
        ] {
            let demo = Demo {
                dates: Some(Dates::single_rate()),
                expanded,
                ..Demo::long()
            };
            let mut rt = Runtime::new(demo, view, size, Env::new(false, 1.0));
            if chrome_height > 0.0 {
                rt.set_chrome_insets(rune::ChromeInsets::new(72.0, 0.0, chrome_height));
            }
            rt.frame(0.0);
            let keypad = element(&rt, "keypad").rect;
            let calculator_keys = [
                "from",
                "expression",
                "expression-divider",
                "to",
                "result",
                "keypad",
                "7",
            ];
            let closed = calculator_keys.map(|key| element(&rt, key).rect);
            let quote = caption(&rt, "result");
            rt.click(TRIGGER);
            rt.frame(0.06);
            assert_eq!(calculator_keys.map(|key| element(&rt, key).rect), closed);
            if let Some(top) = overlay_top {
                let entering = element(&rt, "rate-date-panel").rect[1];
                assert!(top < entering && entering < size.1);
            }
            settle(&mut rt);
            let panel = element(&rt, "rate-date-panel").rect;
            assert_eq!(calculator_keys.map(|key| element(&rt, key).rect), closed);
            assert_eq!(panel[1] + panel[3], size.1);
            if let Some(top) = overlay_top {
                assert_eq!(panel[1], top);
                assert!(panel[3] > keypad[3], "{size:?}: {panel:?}, {keypad:?}");
            } else {
                assert_eq!(panel, keypad, "{size:?}");
            }
            let result = element(&rt, "result");
            assert_eq!(result.visible, result.rect);
            assert_eq!(caption(&rt, "result"), quote);
            let first = element(&rt, "term-0");
            let last = element(&rt, "term-10");
            assert!(last.rect[1] > first.rect[1]);
            if overlay_top.is_some() {
                for key in ["from", TRIGGER, "exchange-rate"] {
                    let [_, y, _, h] = element(&rt, key).rect;
                    assert!(y + h <= panel[1]);
                }
                if chrome_height > 0.0 {
                    assert!(panel[1] < first.rect[1]);
                } else {
                    assert!(first.rect[1] + first.rect[3] <= panel[1]);
                }
                for term in rt.elements().into_iter().filter(|el| {
                    el.key
                        .as_deref()
                        .is_some_and(|key| key.starts_with("term-"))
                }) {
                    let [_, y, _, h] = term.rect;
                    assert!(y + h <= panel[1] || y >= panel[1], "{term:?}");
                }
                for key in ["expression-divider", "to", "result", "term-10"] {
                    assert!(panel[1] <= element(&rt, key).rect[1]);
                }
            } else {
                assert!(result.rect[1] + result.rect[3] <= panel[1]);
            }
            for term in [first, last] {
                assert_eq!(term.visible, term.rect, "{size:?}, {expanded}: {term:?}");
                assert!(term.rect[1] + term.rect[3] <= result.rect[1]);
            }
            assert_eq!(rt.scroll_offset_f64("expression"), Some((0.0, 0.0)));
            let january = element(&rt, "rate-date-day-31");
            assert_eq!(january.visible, january.rect);
            rt.click("rate-date-prev-month");
            settle(&mut rt);
            let december = element(&rt, "rate-date-day-31");
            assert_eq!(element(&rt, "rate-date-panel").rect, panel);
            assert!(rt.find("rate-date-week-6").is_some());
            assert_eq!(december.visible, december.rect, "{size:?}, December");
            assert_eq!(january.rect[3], december.rect[3]);
            assert!(december.rect[3] >= 32.0);
            rt.click("rate-date-month-trigger");
            settle(&mut rt);
            assert_eq!(element(&rt, "rate-date-panel").rect, panel);
            let month = element(&rt, "rate-date-month-12");
            assert_eq!(month.visible, month.rect, "{size:?}, months");
            rt.click("rate-date-year-trigger");
            settle(&mut rt);
            assert_eq!(element(&rt, "rate-date-panel").rect, panel);
            let year = element(&rt, "rate-date-year-2025");
            assert_eq!(year.visible, year.rect, "{size:?}, years");
            let [x, y, w, h] = element(&rt, "rate-date-content").rect;
            rt.wheel(x + w / 2.0, y + h / 2.0, -600.0);
            settle(&mut rt);
            assert_eq!(rt.scroll_offset_f64("rate-date-content").unwrap().1, 0.0);
            rt.click(CLOSE);
            rt.frame(0.05);
            assert_eq!(calculator_keys.map(|key| element(&rt, key).rect), closed);
            if let Some(top) = overlay_top {
                let exiting = rt
                    .elements()
                    .into_iter()
                    .find(|el| el.exiting && el.key.as_deref() == Some("rate-date-panel"))
                    .unwrap();
                assert!(top < exiting.rect[1] && exiting.rect[1] < size.1);
            }
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert!(element(&rt, TRIGGER).focused);
            assert_eq!(calculator_keys.map(|key| element(&rt, key).rect), closed);
            assert_eq!(caption(&rt, "result"), quote);
        }
    }

    #[test]
    fn calendar_covers_a_scrolled_expression_and_restores_its_offset() {
        let mut demo = Demo {
            dates: Some(Dates::single_rate()),
            ..Demo::long()
        };
        for _ in 0..8 {
            demo.tokens
                .extend([Token::Op("+"), Token::Amount(None, "1234.56".into())]);
        }
        let mut rt = Runtime::new(demo, view, (320.0, 568.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let offset = rt.scroll_offset_f64("expression").unwrap();
        assert!(offset.1 > 0.0);
        let expression = element(&rt, "expression").rect;
        let result = caption(&rt, "result");

        rt.click(TRIGGER);
        settle(&mut rt);
        let panel = element(&rt, "rate-date-panel").rect;
        let quote = element(&rt, TRIGGER).rect;
        assert!(quote[1] + quote[3] < panel[1] && panel[1] < expression[1]);
        assert_eq!(element(&rt, "expression").rect, expression);
        assert_eq!(rt.scroll_offset_f64("expression"), Some(offset));

        rt.key(KeyEvent::from(Key::Escape));
        settle(&mut rt);
        assert!(rt.find("rate-date-panel").is_none());
        assert!(element(&rt, TRIGGER).focused);
        assert_eq!(element(&rt, "expression").rect, expression);
        assert_eq!(rt.scroll_offset_f64("expression"), Some(offset));
        assert_eq!(caption(&rt, "result"), result);

        rt.click("clear");
        rt.click(TRIGGER);
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-panel").rect,
            [0.0, 100.0, 320.0, 468.0]
        );
    }

    #[test]
    fn single_rate_date_commits_the_whole_expression_without_moving_the_layout() {
        for dark in [false, true] {
            for size in [(414.0, 896.0), (320.0, 640.0)] {
                let mut normal = Runtime::new(Demo::default(), view, size, Env::new(dark, 1.0));
                let mut rt = Runtime::new(single_rate_demo(), view, size, Env::new(dark, 1.0));
                normal.frame(0.0);
                rt.frame(0.0);
                let base_keys = [
                    "from",
                    "expression",
                    "expression-divider",
                    "result",
                    "keypad",
                    "7",
                    "to",
                ];
                for key in base_keys {
                    assert_eq!(element(&rt, key).rect, element(&normal, key).rect);
                }
                for key in ["term-0", "term-2", "term-4"] {
                    assert!(!element(&rt, key).focusable);
                }
                assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.9200 PLN");
                assert_eq!(caption(&rt, "rate-date-scope"), "Today");
                assert_eq!(caption(&rt, "result"), "1,221.25");

                let calendar = element(&rt, "rate-date-icon");
                let trigger = element(&rt, TRIGGER);
                let from = element(&rt, "from").rect;
                assert_eq!(caption(&rt, "from-label"), "From");
                assert_eq!(caption(&rt, "to-label"), "To");
                assert_eq!(calendar.rect[2..], [36.0, 36.0]);
                assert_eq!(calendar.radius, 18.0);
                assert_eq!(calendar.rect[1], from[1]);
                assert_eq!(trigger.rect[3], 44.0);
                assert!(from[0] + from[2] <= trigger.rect[0]);
                assert!(trigger.focusable);
                assert!(!calendar.focusable);
                assert_eq!(
                    trigger.accessible_name.as_deref(),
                    Some("Rate date, Today, 1 USD = 3.9200 PLN")
                );

                let x = calendar.rect[0] + calendar.rect[2] / 2.0;
                let y = calendar.rect[1] - 2.0;
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                rt.frame(1.0 / 60.0);
                settle(&mut rt);
                assert_eq!(caption(&rt, "rate-date-heading"), "Rate date");
                assert_eq!(element(&rt, TRIGGER).expanded, Some(true));
                assert_eq!(
                    element(&rt, "rate-date-panel").rect,
                    element(&rt, "keypad").rect
                );
                let last_day = element(&rt, "rate-date-day-31");
                assert_eq!(last_day.visible, last_day.rect);
                assert_eq!(
                    element(&rt, "rate-date-today-face").fill,
                    Color::TRANSPARENT
                );
                assert!(rt.find("rate-date-quick-underline").is_some());
                assert_eq!(
                    element(&rt, "rate-date-day-face-31").fill,
                    Palette::new(dark).accent
                );
                assert!(rt.find("rate-date-inherit").is_none());
                assert!(rt.find("rate-date-apply").is_none());
                for key in base_keys {
                    assert_eq!(element(&rt, key).rect, element(&normal, key).rect);
                }
                rt.click("rate-date-day-10");
                settle(&mut rt);
                assert!(rt.find("rate-date-panel").is_none());
                assert!(element(&rt, TRIGGER).focused);
                assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");
                assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.8760 PLN");
                assert_eq!(caption(&rt, "result"), "1,209.96");

                for use_escape in [false, true] {
                    rt.click(TRIGGER);
                    settle(&mut rt);
                    for key in ["today", "yesterday", "week-ago"] {
                        assert_eq!(
                            element(&rt, &format!("rate-date-{key}-face")).fill,
                            Color::TRANSPARENT
                        );
                    }
                    assert!(rt.find("rate-date-quick-underline").is_none());
                    assert_eq!(
                        element(&rt, "rate-date-day-face-10").fill,
                        Palette::new(dark).accent
                    );
                    if use_escape {
                        rt.key(KeyEvent::from(Key::Escape));
                    } else {
                        rt.click(CLOSE);
                    }
                    settle(&mut rt);
                    assert!(rt.find("rate-date-panel").is_none());
                    assert!(element(&rt, TRIGGER).focused);
                    assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");
                    assert_eq!(caption(&rt, "result"), "1,209.96");
                }
            }
        }
    }

    #[test]
    fn single_rate_date_uses_the_same_quotes_for_keypad_edits_and_currency_pickers() {
        let mut rt = Runtime::new(
            single_rate_demo(),
            view,
            (414.0, 896.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.click(TRIGGER);
        settle(&mut rt);
        rt.click("rate-date-day-10");
        settle(&mut rt);

        rt.click("to");
        settle(&mut rt);
        assert_eq!(caption(&rt, "recent-rate-EUR"), "0.9167");
        rt.click("close");
        settle(&mut rt);

        rt.click("from");
        settle(&mut rt);
        assert_eq!(caption(&rt, "recent-rate-EUR"), "4.2280");
        assert_eq!(caption(&rt, "recent-rate-GBP"), "4.9340");
        rt.click("close");
        settle(&mut rt);

        rt.click("+");
        assert_eq!(caption(&rt, "result"), "—");
        rt.click("5");
        assert_eq!(caption(&rt, "result"), "1,229.34");
        rt.click("currency");
        settle(&mut rt);
        assert_eq!(caption(&rt, "recent-rate-EUR"), "4.2280");
        rt.click("recent-EUR");
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), "1,231.10");
        assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");
    }

    #[test]
    fn known_discount_keeps_its_fixture_only_today() {
        let mut rt = Runtime::new(Demo::initial(), view, (414.0, 896.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt.click("extras-toggle");
        settle(&mut rt);
        for key in ["parentheses", "2", "5", "0", "+", "currency"] {
            rt.click(key);
        }
        settle(&mut rt);
        rt.click("recent-EUR");
        settle(&mut rt);
        for key in ["8", "5", "parentheses", "−", "1", "0", "percent"] {
            rt.click(key);
        }
        assert_eq!(caption(&rt, "result"), "1,207.13");

        rt.click(TRIGGER);
        settle(&mut rt);
        rt.click("rate-date-day-10");
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), "—");

        rt.click(TRIGGER);
        settle(&mut rt);
        rt.click("rate-date-today");
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), "1,207.13");
    }

    #[test]
    fn quick_picks_and_calendar_days_keep_the_same_selection_and_rate() {
        for dark in [false, true] {
            let mut rt = Runtime::new(
                single_rate_demo(),
                view,
                (320.0, 568.0),
                Env::new(dark, 1.0),
            );
            rt.frame(0.0);
            for (quick, day, date, rate, result) in [
                (
                    "rate-date-yesterday",
                    "rate-date-day-30",
                    "Yesterday",
                    "1 USD = 3.9160 PLN",
                    "1,220.22",
                ),
                (
                    "rate-date-week-ago",
                    "rate-date-day-24",
                    "Jan 24, 2025",
                    "1 USD = 3.9040 PLN",
                    "1,217.15",
                ),
                (
                    "rate-date-today",
                    "rate-date-day-31",
                    "Today",
                    "1 USD = 3.9200 PLN",
                    "1,221.25",
                ),
            ] {
                rt.click(TRIGGER);
                settle(&mut rt);
                let target = element(&rt, day);
                assert_eq!(target.visible, target.rect);
                rt.click(day);
                settle(&mut rt);
                assert!(rt.find("rate-date-panel").is_none());
                assert!(element(&rt, TRIGGER).focused);
                assert_eq!(caption(&rt, "rate-date-scope"), date);
                assert_eq!(caption(&rt, "exchange-rate"), rate);
                assert_eq!(caption(&rt, "result"), result);

                rt.click(TRIGGER);
                settle(&mut rt);
                assert_eq!(rt.scroll_offset_f64("rate-date-content").unwrap().1, 0.0);
                let quick_face = format!("{quick}-face");
                assert_eq!(element(&rt, &quick_face).fill, Color::TRANSPARENT);
                let [x, y, w, h] = element(&rt, quick).rect;
                let [gx, gy, gw, gh] = element(&rt, "rate-date-quick").rect;
                let underline = element(&rt, "rate-date-quick-underline");
                let [ux, uy, uw, uh] = underline.rect;
                assert_eq!([uw, uh], [28.0, 2.0]);
                assert!((ux + uw / 2.0 - (x + w / 2.0)).abs() < 0.01);
                assert!((uy + uh - (gy + gh)).abs() < 0.01);
                assert!(ux >= gx && ux + uw <= gx + gw && uy >= gy);
                assert!(uy + uh <= y + h + 0.01);
                assert_eq!(underline.fill, Palette::new(dark).accent);
                rt.click("rate-date-day-10");
                settle(&mut rt);
                assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");

                rt.click(TRIGGER);
                settle(&mut rt);
                rt.click(quick);
                settle(&mut rt);
                assert!(rt.find("rate-date-panel").is_none());
                assert!(element(&rt, TRIGGER).focused);
                assert_eq!(caption(&rt, "rate-date-scope"), date);
                assert_eq!(caption(&rt, "exchange-rate"), rate);
                assert_eq!(caption(&rt, "result"), result);

                rt.click(TRIGGER);
                settle(&mut rt);
                let day_name = element(&rt, day).label.unwrap();
                let selected = rt.accessibility_tree().nodes.iter().any(|(_, node)| {
                    node.label() == Some(day_name.as_str()) && node.is_selected() == Some(true)
                });
                assert!(selected, "{day_name} should be selected with {quick}");
                rt.click(CLOSE);
                settle(&mut rt);
            }
        }
    }

    #[test]
    fn yesterday_has_one_selected_day_and_a_shortcut_with_a_full_hit_target() {
        for dark in [false, true] {
            let mut rt = Runtime::new(Demo::initial(), view, (414.0, 896.0), Env::new(dark, 1.0));
            rt.frame(0.0);
            rt.click(TRIGGER);
            settle(&mut rt);
            let [x, y, _, h] = element(&rt, "rate-date-yesterday").rect;
            rt.pointer_down(x + 2.0, y + h / 2.0);
            rt.pointer_up(x + 2.0, y + h / 2.0);
            rt.frame(1.0 / 60.0);
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert_eq!(caption(&rt, "rate-date-scope"), "Yesterday");

            rt.click(TRIGGER);
            settle(&mut rt);
            let palette = Palette::new(dark);
            let [x, y, w, h] = element(&rt, "rate-date-yesterday").rect;
            let face = element(&rt, "rate-date-yesterday-face");
            let left = element(&rt, "rate-date-quick-divider-1").rect;
            let right = element(&rt, "rate-date-quick-divider-2").rect;
            assert_eq!(face.fill, Color::TRANSPARENT);
            assert_eq!(face.rect, [x + 4.0, y + 4.0, w - 8.0, h - 8.0]);
            assert!(left[0] + left[2] < face.rect[0]);
            assert!(face.rect[0] + face.rect[2] < right[0]);

            for day in 1..=31 {
                let day_face = element(&rt, &format!("rate-date-day-face-{day}"));
                assert_eq!(
                    day_face.fill,
                    if day == 30 {
                        palette.accent
                    } else {
                        palette.key
                    }
                );
                assert_eq!(day_face.border_color, None);
            }
            assert_eq!(element(&rt, "rate-date-day-31").border_color, None);
        }
    }

    #[test]
    fn wheel_and_touch_scrolling_leave_the_current_date_selected() {
        for (chrome_height, top) in [(0.0, 67.0), (32.0, 83.0)] {
            let mut rt = Runtime::new(Demo::initial(), view, (280.0, 450.0), Env::new(true, 1.0));
            if chrome_height > 0.0 {
                rt.set_chrome_insets(rune::ChromeInsets::new(72.0, 0.0, chrome_height));
            }
            rt.frame(0.0);
            let stable_keys = ["from", "expression", "result", "keypad"];
            let closed = stable_keys.map(|key| element(&rt, key).rect);
            rt.click(TRIGGER);
            settle(&mut rt);
            let panel = element(&rt, "rate-date-panel").rect;
            assert_eq!(panel, [0.0, top, 280.0, 450.0 - top]);
            assert_eq!(stable_keys.map(|key| element(&rt, key).rect), closed);
            let from = element(&rt, "from").rect;
            assert!(from[1] + from[3] <= panel[1]);
            let heading = element(&rt, "rate-date-heading").rect;
            let close = element(&rt, CLOSE);
            assert_eq!(close.visible, close.rect);
            assert!(close.focused);
            let [x, y, w, h] = element(&rt, "rate-date-content").rect;
            rt.wheel(x + w / 2.0, y + h / 2.0, -600.0);
            settle(&mut rt);
            let at_bottom = rt.scroll_offset_f64("rate-date-content").unwrap().1;
            assert!(at_bottom > 0.0);
            let last = element(&rt, "rate-date-day-31");
            assert_eq!(last.visible, last.rect);
            assert_eq!(element(&rt, "rate-date-heading").rect, heading);
            assert_eq!(stable_keys.map(|key| element(&rt, key).rect), closed);
            assert_eq!(caption(&rt, "rate-date-scope"), "Today");

            let [x, y, w, h] = element(&rt, "rate-date-day-29").rect;
            let x = x + w / 2.0;
            let y = y + h / 2.0;
            rt.touch(1, TouchPhase::Started, x, y, 0.1);
            rt.touch(1, TouchPhase::Moved, x, y + 22.0, 0.2);
            rt.touch(1, TouchPhase::Moved, x, y + 50.0, 0.3);
            rt.touch(1, TouchPhase::Ended, x, y + 50.0, 0.4);
            settle(&mut rt);
            assert!(rt.scroll_offset_f64("rate-date-content").unwrap().1 < at_bottom);
            assert_eq!(element(&rt, "rate-date-heading").rect, heading);
            assert_eq!(caption(&rt, "rate-date-scope"), "Today");
            assert_eq!(
                element(&rt, "rate-date-day-face-31").fill,
                Palette::new(true).accent
            );
            assert_eq!(element(&rt, TRIGGER).expanded, Some(true));
            rt.click(CLOSE);
            settle(&mut rt);
            assert!(element(&rt, TRIGGER).focused);
            assert_eq!(stable_keys.map(|key| element(&rt, key).rect), closed);

            rt.click(TRIGGER);
            settle(&mut rt);
            assert_eq!(rt.scroll_offset_f64("rate-date-content"), Some((0.0, 0.0)));
            rt.wheel(x, element(&rt, "rate-date-quick").rect[1] + 20.0, -600.0);
            settle(&mut rt);
            rt.click("rate-date-day-29");
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert_eq!(caption(&rt, "rate-date-scope"), "Jan 29, 2025");
        }
    }

    #[test]
    fn a_long_quote_keeps_the_calendar_button_visible_at_the_minimum_width() {
        let mut rt = Runtime::new(Demo::initial(), view, (280.0, 450.0), Env::new(false, 1.0));
        rt.frame(0.0);
        for (selector, code, choice) in [("from", "KRW", "pick-KRW"), ("to", "GBP", "pick-GBP")] {
            rt.click(selector);
            settle(&mut rt);
            rt.key(KeyEvent::from(Key::Text(code.into())));
            rt.click(choice);
            settle(&mut rt);
        }

        let from = element(&rt, "from").rect;
        let hit_target = element(&rt, TRIGGER);
        let icon = element(&rt, "rate-date-icon").rect;
        let quote = element(&rt, "exchange-rate");
        assert_eq!(quote.text.as_deref(), Some("1 KRW = 0.000560 GBP"));
        assert!(!quote.text_cut);
        assert!(from[0] + from[2] < hit_target.rect[0]);
        assert_eq!(icon[0] + icon[2], 262.0);
        assert_eq!(icon[2..], [36.0, 36.0]);
        rt.click("rate-date-icon");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-heading"), "Rate date");
    }

    #[test]
    fn calculation_date_changes_only_inherited_amounts_and_amount_date_changes_only_one() {
        let mut rt = preview((414.0, 896.0), true);
        assert_eq!(caption(&rt, "exchange-rate"), "Mixed dates");
        assert_eq!(caption(&rt, "rate-date-scope"), "Default · Jan 3");
        assert_eq!(caption(&rt, "amount-date-0"), "Jan 1");
        assert_eq!(caption(&rt, "amount-date-2"), "Jan 2");
        assert_eq!(caption(&rt, "result"), "1,205.29");
        assert!(
            !rt.elements()
                .iter()
                .any(|el| el.key.as_deref() == Some("amount-date-4"))
        );

        rt.click(TRIGGER);
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-heading"), "Calculation date");
        rt.click("rate-date-day-10");
        assert_eq!(caption(&rt, "result"), "1,205.29");
        rt.click("rate-date-apply");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-scope"), "This calculation · Jan 10");
        assert_eq!(caption(&rt, "amount-date-0"), "Jan 1");
        assert_eq!(caption(&rt, "amount-date-2"), "Jan 2");
        assert_eq!(caption(&rt, "result"), "1,204.78");
        assert_eq!(
            rt.state.dates.as_ref().unwrap().amount_date(4),
            Date::January(10)
        );

        rt.click("term-2");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · €85");
        rt.click("rate-date-day-12");
        rt.click("rate-date-apply");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-scope"), "This calculation · Jan 10");
        assert_eq!(caption(&rt, "amount-date-0"), "Jan 1");
        assert_eq!(caption(&rt, "amount-date-2"), "Jan 12");
        assert_eq!(caption(&rt, "result"), "1,205.63");

        for key in ["term-0", "term-2"] {
            rt.click(key);
            settle(&mut rt);
            rt.click("rate-date-inherit");
            rt.click("rate-date-apply");
            settle(&mut rt);
        }
        assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.8760 PLN");
        assert_eq!(caption(&rt, "result"), "1,209.96");
        assert!(rt.state.dates.as_ref().unwrap().amounts.is_empty());

        rt.click(TRIGGER);
        settle(&mut rt);
        rt.click("rate-date-latest");
        rt.click("rate-date-apply");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-scope"), "This calculation · Latest");
        assert_eq!(caption(&rt, "result"), "1,221.25");
        rt.click(TRIGGER);
        settle(&mut rt);
        rt.click("rate-date-inherit");
        rt.click("rate-date-apply");
        settle(&mut rt);
        assert_eq!(caption(&rt, "rate-date-scope"), "Default · Jan 3");
    }

    #[test]
    fn editor_keeps_both_layouts_stable_and_discards_changes_on_close_or_escape() {
        for dark in [false, true] {
            for size in [(414.0, 896.0), (320.0, 640.0)] {
                let mut rt = preview(size, dark);
                let formula = element(&rt, "expression").rect;
                let result = element(&rt, "result").rect;
                let keypad = element(&rt, "keypad").rect;
                let digits = element(&rt, "amount-digits-2").rect;
                assert_eq!(digits[1], element(&rt, "term-1").rect[1]);
                assert_eq!(digits[1], element(&rt, "amount-digits-4").rect[1]);
                assert!(element(&rt, "amount-date-2").rect[1] >= digits[1] + digits[3]);
                assert!(element(&rt, "term-2").focusable);

                rt.click("term-2");
                settle(&mut rt);
                let panel = element(&rt, "rate-date-panel").rect;
                assert_eq!(panel, keypad);
                let apply = element(&rt, "rate-date-apply").rect;
                let end_of_calendar = element(&rt, "rate-date-day-31").rect;
                assert!(
                    end_of_calendar[1] + end_of_calendar[3] < apply[1],
                    "{size:?}: keypad {keypad:?}, final day {end_of_calendar:?}, apply {apply:?}"
                );
                assert!(apply[1] + apply[3] <= size.1);
                assert_eq!(element(&rt, "expression").rect, formula);
                assert_eq!(element(&rt, "result").rect, result);
                assert_eq!(element(&rt, "amount-digits-2").rect, digits);

                rt.click("rate-date-day-6");
                rt.click(CLOSE);
                settle(&mut rt);
                assert_eq!(caption(&rt, "amount-date-2"), "Jan 2");
                assert_eq!(caption(&rt, "result"), "1,205.29");

                rt.click("term-4");
                settle(&mut rt);
                assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · £24");
                rt.click("rate-date-latest");
                rt.key(KeyEvent::from(Key::Escape));
                settle(&mut rt);
                assert!(rt.state.dates.as_ref().unwrap().edit.is_none());
                assert_eq!(caption(&rt, "result"), "1,205.29");
                assert!(element(&rt, "term-4").focused);
            }
        }
    }
}
