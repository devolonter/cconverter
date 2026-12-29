use super::*;
use rune::{Drag, Key, KeyEvent, Phase};

const FIRST_YEAR: u16 = 2014;
const LAST_YEAR: u16 = 2025;
const PERIOD_ROWS: usize = 4;
const PERIOD_PILL_HEIGHT: f32 = 44.0;
const MONTHS: [(&str, &str); 12] = [
    ("January", "Jan"),
    ("February", "Feb"),
    ("March", "Mar"),
    ("April", "Apr"),
    ("May", "May"),
    ("June", "Jun"),
    ("July", "Jul"),
    ("August", "Aug"),
    ("September", "Sep"),
    ("October", "Oct"),
    ("November", "Nov"),
    ("December", "Dec"),
];

const MONTH_TRIGGER: &str = "rate-date-month-trigger";
const YEAR_TRIGGER: &str = "rate-date-year-trigger";
const PREVIOUS: Icon = Icon {
    name: "rate-date-previous",
    view: 24.0,
    body: r#"<path d="M14.4 4.8 7.2 12l7.2 7.2" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const NEXT: Icon = Icon {
    name: "rate-date-next",
    view: 24.0,
    body: r#"<path d="m9.6 4.8 7.2 7.2-7.2 7.2" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
const DOWN: Icon = Icon {
    name: "rate-date-expand-period",
    view: 24.0,
    body: r#"<path d="m5 9 7 7 7-7" fill="none" stroke="currentColor" stroke-width="2.15" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Month {
    pub(super) year: u16,
    number: u8,
}

impl Month {
    const FIRST: Self = Self {
        year: FIRST_YEAR,
        number: 1,
    };
    pub(super) const LATEST: Self = Self {
        year: LAST_YEAR,
        number: 1,
    };

    pub(super) fn index(self) -> u16 {
        self.year * 12 + u16::from(self.number) - 1
    }

    fn adjacent(self, backwards: bool) -> Option<Self> {
        self.offset_by(if backwards { -1 } else { 1 })
    }

    fn offset_by(self, offset: i16) -> Option<Self> {
        let next = self.index().checked_add_signed(offset)?;
        (Self::FIRST.index()..=Self::LATEST.index())
            .contains(&next)
            .then(|| Self {
                year: next / 12,
                number: (next % 12) as u8 + 1,
            })
    }

    pub(super) fn name(self) -> &'static str {
        MONTHS[usize::from(self.number - 1)].0
    }

    pub(super) fn short_name(self) -> &'static str {
        MONTHS[usize::from(self.number - 1)].1
    }

    pub(super) fn last_day(self) -> u8 {
        match self.number {
            4 | 6 | 9 | 11 => 30,
            2 if self.year.is_multiple_of(4)
                && (!self.year.is_multiple_of(100) || self.year.is_multiple_of(400)) =>
            {
                29
            }
            2 => 28,
            _ => 31,
        }
    }

    pub(super) fn first_weekday(self) -> u8 {
        // Gregorian weekday calculation with January and February in the preceding year.
        let offsets = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
        let year = u32::from(self.year) - u32::from(self.number < 3);
        let sunday_first =
            year + year / 4 - year / 100 + year / 400 + offsets[usize::from(self.number - 1)] + 1;
        ((sunday_first + 6) % 7) as u8
    }

    pub(super) fn weeks(self) -> u8 {
        (self.first_weekday() + self.last_day()).div_ceil(7)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Level {
    Days,
    Months,
    Years { from_months: bool },
}

#[derive(Clone, Copy)]
pub(super) struct CalendarView {
    pub(super) days: Month,
    month_year: u16,
    level: Level,
}

impl CalendarView {
    pub(super) fn new(days: Month) -> Self {
        Self {
            days,
            month_year: days.year,
            level: Level::Days,
        }
    }

    pub(super) fn can_go_back(self) -> bool {
        self.level != Level::Days
    }

    fn activate(&mut self, action: Action, tx: &mut Tx) {
        match action {
            Action::Step(backwards) => match self.level {
                Level::Days => {
                    if let Some(next) = self.days.adjacent(backwards) {
                        self.days = next;
                        tx.animated();
                        return;
                    }
                }
                Level::Months => {
                    let next = if backwards {
                        self.month_year - 1
                    } else {
                        self.month_year + 1
                    };
                    self.month_year = next.clamp(FIRST_YEAR, LAST_YEAR);
                }
                Level::Years { .. } => {}
            },
            Action::Months => {
                self.month_year = self.days.year;
                self.level = Level::Months;
                tx.focus(YEAR_TRIGGER, false);
            }
            Action::Years => {
                let from_months = self.level == Level::Months;
                self.level = Level::Years { from_months };
                let year = self.viewed_year();
                tx.focus(format!("rate-date-year-{year}"), false);
            }
            Action::PickMonth(month) => {
                self.days = month;
                self.level = Level::Days;
                tx.focus(MONTH_TRIGGER, false);
            }
            Action::PickYear(year) => {
                self.month_year = year;
                self.level = Level::Months;
                tx.focus(YEAR_TRIGGER, false);
            }
            Action::Back => match self.level {
                Level::Months => {
                    self.level = Level::Days;
                    tx.focus(MONTH_TRIGGER, false);
                }
                Level::Years { from_months } => {
                    self.level = if from_months {
                        Level::Months
                    } else {
                        Level::Days
                    };
                    tx.focus(YEAR_TRIGGER, false);
                }
                Level::Days => {}
            },
        }
        tx.instant();
    }

    fn viewed_year(self) -> u16 {
        match self.level {
            Level::Months | Level::Years { from_months: true } => self.month_year,
            _ => self.days.year,
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Step(bool),
    Months,
    Years,
    PickMonth(Month),
    PickYear(u16),
    Back,
}

fn navigate(s: &mut Demo, tx: &mut Tx, action: Action) {
    if let Some(edit) = s.dates.as_mut().and_then(|dates| dates.edit.as_mut()) {
        edit.calendar.activate(action, tx);
    }
}

pub(super) fn keyboard_back(s: &mut Demo, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.key == Key::Escape {
        navigate(s, tx, Action::Back);
        true
    } else {
        false
    }
}

pub(super) fn swipe_area(grid: El) -> El {
    grid.key("rate-date-day-grid")
        .claims_drag_axis(true)
        .touch_drag_axis(true)
        .drag_threshold(10.0)
        .on_drag(|s: &mut Demo, drag: &mut Drag, tx: &mut Tx| {
            let dx = drag.x - drag.start_x;
            let dy = drag.y - drag.start_y;
            if drag.phase == Phase::Up
                && !drag.cancelled()
                && dx.abs() >= 44.0
                && dx.abs() > dy.abs() * 1.25
            {
                navigate(s, tx, Action::Step(dx > 0.0));
            } else {
                // A move and release can share one frame. Only the release changes the view.
                tx.live_only();
            }
        })
}

pub(super) fn month_pages(width: f32, height: f32, month: Month, days: impl Fn(Month) -> El) -> El {
    let mut viewport = col()
        .key("rate-date-month-pages")
        .w_full()
        .h(height)
        .clip_fade_x(0.0);
    let slide = Curve::tween(0.20, Easing::cubic(0.25, 0.1, 0.25, 1.0));
    // Keep neighboring pages mounted so either direction can start from the presented position.
    for offset in -2..=2 {
        if let Some(page) = month.offset_by(offset) {
            let mut view = col()
                .key(format!(
                    "rate-date-month-page-{}-{}",
                    page.year, page.number
                ))
                .absolute(0.0, 0.0)
                .w_full()
                .offset(f32::from(offset) * width, 0.0)
                .offset_motion(slide)
                .transition(Transition::none())
                .animated_changes()
                .child(days(page).transition(Transition::none()).instant_changes());
            if offset != 0 {
                view = view.inert().a11y_hidden();
            }
            viewport = viewport.child(view);
        }
    }
    viewport
}

pub(super) fn header_height(compact: bool) -> f32 {
    if compact { 34.0 } else { 44.0 }
}

fn period_gap(compact: bool) -> f32 {
    if compact { 5.0 } else { 12.0 }
}

pub(super) fn preferred_period_height(compact: bool) -> f32 {
    header_height(compact) + PERIOD_ROWS as f32 * (period_gap(compact) + PERIOD_PILL_HEIGHT)
}

fn nav_button(key: &str, name: &str, enabled: bool, p: &Palette, action: Action) -> El {
    button(key, name)
        .radius(11.0)
        .disabled(!enabled)
        .focusable(enabled)
        .hover(p.ink.alpha(0.06))
        .press(p.ink.alpha(0.10))
        .press_scale(1.0)
        .focus_ring(2.0, -2.0, p.accent)
        .on_press(move |s: &mut Demo, tx: &mut Tx| navigate(s, tx, action))
}

fn heading_button(
    key: &str,
    name: &str,
    title: &str,
    p: &Palette,
    width: f32,
    height: f32,
    action: Action,
) -> El {
    let compact = width < 320.0;
    nav_button(key, name, true, p, action)
        .h(height)
        .px(if compact { 4.0 } else { 6.0 })
        .gap(if compact { 3.0 } else { 5.0 })
        .child(label(
            title,
            if compact { 16.0 } else { 18.0 },
            650.0,
            p.ink,
        ))
        .child(icon(&DOWN, 12.0).color(p.muted))
}

fn nav_header(
    center: El,
    p: &Palette,
    size: (f32, f32),
    unit: &str,
    previous: bool,
    next: bool,
) -> El {
    let (width, height) = size;
    let inset = (width / 14.0 - 22.0).max(0.0);
    let arrow = |backwards, enabled, x| {
        let side = if backwards { "prev" } else { "next" };
        let direction = if backwards { "Previous" } else { "Next" };
        nav_button(
            &format!("rate-date-{side}-{unit}"),
            &format!("{direction} {unit}"),
            enabled,
            p,
            Action::Step(backwards),
        )
        .absolute(x, 0.0)
        .size(44.0, height)
        .child(
            icon(if backwards { &PREVIOUS } else { &NEXT }, 18.0).color(if enabled {
                p.ink
            } else {
                p.muted.alpha(0.42)
            }),
        )
    };
    row()
        .w_full()
        .h(height)
        .center()
        .child(arrow(true, previous, inset))
        .child(center)
        .child(arrow(false, next, width - inset - 44.0))
}

pub(super) fn days_header(month: Month, p: &Palette, width: f32, height: f32) -> El {
    let year = month.year.to_string();
    let center = row()
        .role("group")
        .label(format!("{} {year}", month.name()))
        .center()
        .gap(1.0)
        .child(heading_button(
            MONTH_TRIGGER,
            &format!("{} · Choose month", month.name()),
            month.name(),
            p,
            width,
            height,
            Action::Months,
        ))
        .child(heading_button(
            YEAR_TRIGGER,
            &format!("{year} · Choose year"),
            &year,
            p,
            width,
            height,
            Action::Years,
        ));
    nav_header(
        center,
        p,
        (width, height),
        "month",
        month.adjacent(true).is_some(),
        month.adjacent(false).is_some(),
    )
    .key("rate-date-month-header")
}

fn period_pill(
    key: &str,
    name: &str,
    title: &str,
    p: &Palette,
    active: bool,
    enabled: bool,
    action: Action,
) -> El {
    let color = if !enabled {
        p.muted.alpha(0.50)
    } else if active {
        p.accent
    } else {
        p.ink
    };
    nav_button(key, name, enabled, p, action)
        .grow(1.0)
        .min_w(0.0)
        .radius(22.0)
        .a11y_selected(active)
        .fill(if enabled { p.key } else { Color::TRANSPARENT })
        .border(1.0, if active { p.accent } else { Color::TRANSPARENT })
        .child(label(title, 15.0, 600.0, color))
}

pub(super) fn pick_period(
    calendar: CalendarView,
    p: &Palette,
    width: f32,
    available: f32,
    compact: bool,
) -> El {
    let year = calendar.viewed_year();
    let months = calendar.level == Level::Months;
    let gap = period_gap(compact);
    let nav_height = header_height(compact);
    let pill_height = if compact {
        ((available - nav_height) / PERIOD_ROWS as f32 - gap)
            .floor()
            .clamp(32.0, PERIOD_PILL_HEIGHT)
    } else {
        PERIOD_PILL_HEIGHT
    };
    let header = if months {
        let text = year.to_string();
        let center = heading_button(
            YEAR_TRIGGER,
            &format!("{text} · Choose year"),
            &text,
            p,
            width,
            nav_height,
            Action::Years,
        );
        nav_header(
            center,
            p,
            (width, nav_height),
            "year",
            year > FIRST_YEAR,
            year < LAST_YEAR,
        )
    } else {
        row().w_full().h(nav_height).center().child(label(
            &format!("{FIRST_YEAR}–{LAST_YEAR}"),
            18.0,
            650.0,
            p.ink,
        ))
    };
    let mut grid = col().w_full().gap(gap).px(4.0);
    for r in 0..PERIOD_ROWS {
        let mut line = row().w_full().gap(gap);
        for c in 0..3 {
            let index = r * 3 + c;
            let pill = if months {
                let month = Month {
                    year,
                    number: index as u8 + 1,
                };
                let enabled = month.index() <= Month::LATEST.index();
                period_pill(
                    &format!("rate-date-month-{}", month.number),
                    &format!("{} {year}", month.name()),
                    month.short_name(),
                    p,
                    month == calendar.days,
                    enabled,
                    Action::PickMonth(month),
                )
            } else {
                let choice = FIRST_YEAR + index as u16;
                let text = choice.to_string();
                period_pill(
                    &format!("rate-date-year-{choice}"),
                    &text,
                    &text,
                    p,
                    choice == year,
                    true,
                    Action::PickYear(choice),
                )
            };
            line = line.child(pill.h(pill_height).radius(pill_height / 2.0));
        }
        grid = grid.child(line);
    }
    col()
        .key(if months {
            "rate-date-months"
        } else {
            "rate-date-years"
        })
        .role("group")
        .label(if months { "Months" } else { "Years" })
        .w_full()
        .gap(gap)
        .child(header)
        .child(grid)
}
