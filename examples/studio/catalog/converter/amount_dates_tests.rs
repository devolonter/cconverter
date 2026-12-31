use super::*;
use rune::{ElementInfo, Env, Key, KeyEvent, Mods, Runtime, TouchPhase};
use std::time::Duration;

fn preview(demo: Demo, size: (f32, f32), dark: bool) -> Runtime<Demo> {
    let mut rt = Runtime::new(demo, view, size, Env::new(dark, 1.0));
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

fn center(rt: &Runtime<Demo>, key: &str) -> (f32, f32) {
    let [x, y, w, h] = element(rt, key).rect;
    (x + w / 2.0, y + h / 2.0)
}

fn settle(rt: &mut Runtime<Demo>) {
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn advance_hold_until_calendar_opens(rt: &mut Runtime<Demo>) {
    for _ in 0..45 {
        rt.frame(1.0 / 60.0);
        if rt.find("rate-date-panel").is_some() {
            return;
        }
    }
    panic!("Holding the currency did not open its calendar");
}

fn assert_picker_is_covered(rt: &Runtime<Demo>) {
    let [px, py, pw, ph] = element(rt, "picker").rect;
    let [x, y, w, h] = element(rt, "rate-date-panel").rect;
    assert_eq!((x, w, y + h), (px, pw, py + ph));
    assert!(y <= py);
    assert!(element(rt, "picker").inert);
    let back = element(rt, "rate-date-close");
    assert_eq!(back.accessible_name.as_deref(), Some("Back to currencies"));
    assert!(back.rect[0] > x + w * 0.7);
    assert!(element(rt, "rate-date-heading").rect[0] < x + w * 0.2);
}

fn hold_card(rt: &mut Runtime<Demo>, card: &str) {
    let (x, y) = center(rt, card);
    rt.pointer_down(x, y);
    advance_hold_until_calendar_opens(rt);
    rt.pointer_up(x, y);
    settle(rt);
}

fn choose(rt: &mut Runtime<Demo>, trigger: &str, card: &str, date: &str) {
    rt.click(trigger);
    settle(rt);
    hold_card(rt, card);
    rt.click(date);
    settle(rt);
}

fn choose_calculation_date(rt: &mut Runtime<Demo>, date: &str) {
    rt.click("calculation-rate-date");
    settle(rt);
    rt.click(date);
    settle(rt);
}

fn dated_history_expression(size: (f32, f32), dark: bool) -> Runtime<Demo> {
    let mut rt = preview(Demo::default(), size, dark);
    choose(&mut rt, "term-0", "recent-USD", "rate-date-day-10");
    choose(&mut rt, "term-2", "recent-EUR", "rate-date-week-ago");
    rt
}

#[test]
fn explicit_captions_align_under_digits_and_inherited_amounts_are_unlabelled() {
    for (size, dark) in [(414.0, 896.0), (320.0, 568.0)]
        .into_iter()
        .flat_map(|size| [true, false].map(|dark| (size, dark)))
    {
        let rt = dated_history_expression(size, dark);
        let [_, y, _, h] = element(&rt, "expression").rect;
        for (index, date) in [(0, "Jan 10"), (2, "Jan 24")] {
            let digits = element(&rt, &format!("amount-digits-{index}")).rect;
            let label = element(&rt, &format!("amount-date-{index}"));
            assert_eq!(label.text.as_deref(), Some(date));
            let [x, top, _, height] = label.rect;
            assert_eq!(x, digits[0]);
            assert!(
                top > digits[1] && top + height <= y + h,
                "{size:?}: {:?}, {digits:?}, {y}, {h}",
                label.rect
            );
        }
        assert_eq!(
            element(&rt, "term-2").rect[1],
            element(&rt, "term-1").rect[1]
        );
        assert!(rt.find("amount-date-4").is_none());
        assert_eq!(caption(&rt, "rate-date-scope"), "Today");
        assert_eq!(caption(&rt, "result"), "1,209.57");
    }
}

#[test]
fn mouse_hold_preserves_search_and_commits_the_currency_and_date_together() {
    let mut rt = dated_history_expression((414.0, 896.0), true);
    let original = rt.state.tokens.clone();
    rt.click("term-2");
    settle(&mut rt);
    rt.key(KeyEvent::from(Key::Text("GBP".into())));
    rt.frame(0.0);
    let (x, y) = center(&rt, "pick-GBP");
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.frame(0.1);
    rt.pointer_move(x + 8.0, y + 3.0);
    rt.frame(0.6);
    assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · GBP 85");
    rt.pointer_up(x + 8.0, y + 3.0);
    settle(&mut rt);
    assert!(rt.state.tokens == original);
    assert_picker_is_covered(&rt);
    rt.key(KeyEvent::from(Key::Escape));
    settle(&mut rt);
    assert!(rt.find("rate-date-panel").is_none());
    assert!(element(&rt, "pick-GBP").focused);
    assert_eq!(rt.state.query.text, "GBP");
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 24");

    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::SHIFT,
    });
    settle(&mut rt);
    rt.click("rate-date-day-12");
    settle(&mut rt);
    assert!(rt.find("picker").is_none());
    assert!(rt.find("rate-date-panel").is_none());
    assert!(element(&rt, "term-2").focused);
    assert!(rt.state.tokens[2] == Token::Amount(Some(GBP), "85".into()));
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 12");
}

#[test]
fn a_stationary_mouse_hold_requests_a_frame_when_the_native_window_is_idle() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    rt.set_system_reduced_motion(true);
    rt.set_system_caret_blink(None);
    rt.click("currency");
    settle(&mut rt);
    let (x, y) = center(&rt, "recent-EUR");
    rt.pointer_down(x, y);
    rt.frame(0.0);
    let wake = rt.next_wake().unwrap();
    assert!((Duration::from_millis(499)..=Duration::from_millis(501)).contains(&wake));
    rt.frame(0.499);
    assert!(rt.find("rate-date-panel").is_none());
    assert!(
        rt.next_wake()
            .is_some_and(|delay| delay <= Duration::from_millis(17))
    );
    rt.frame(0.002);
    assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · EUR 0");
    assert_eq!(caption(&rt, "result"), "0");

    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.find("rate-date-panel").is_some());
    assert_eq!(caption(&rt, "result"), "0");
    assert!(rt.next_wake().is_none());
}

#[test]
fn deliberate_mouse_drag_cancels_the_hold_even_if_the_pointer_returns() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    rt.click("1");
    rt.click("currency");
    settle(&mut rt);
    let [x, y, w, h] = element(&rt, "recent-EUR").rect;
    let y = y + h / 2.0;
    let inside = x + w / 2.0;
    let outside = x + w + 4.0;
    rt.pointer_move(inside, y);
    rt.pointer_down(inside, y);
    rt.frame(0.1);
    rt.pointer_move(outside, y);
    rt.frame(0.1);
    rt.pointer_move(inside, y);
    rt.frame(0.6);
    assert!(rt.find("rate-date-panel").is_none());
    rt.pointer_up(outside, y);
    settle(&mut rt);
    assert!(rt.find("picker").is_some());
    assert_eq!(caption(&rt, "result"), "3.92");
    rt.click("recent-EUR");
    settle(&mut rt);
    assert_eq!(caption(&rt, "result"), "4.25");
}

#[test]
fn scrolling_the_currency_list_cancels_the_held_currency() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    rt.click("1");
    rt.click("currency");
    settle(&mut rt);
    let (x, y) = center(&rt, "pick-CAD");
    rt.pointer_down(x, y);
    rt.frame(0.1);
    rt.wheel(x, y, -10.0);
    settle(&mut rt);
    assert!(rt.scroll_offset_f64("matches").unwrap().1 > 0.0);
    let [_, card_y, _, h] = element(&rt, "pick-CAD").rect;
    assert!((card_y..card_y + h).contains(&y));

    rt.frame(0.6);
    assert!(rt.find("rate-date-panel").is_none());
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert!(rt.find("picker").is_some());
    assert_eq!(caption(&rt, "result"), "3.92");
}

#[test]
fn touch_drag_scrolls_the_currency_list_without_opening_a_calendar() {
    let mut rt = preview(Demo::initial(), (320.0, 568.0), false);
    rt.click("1");
    rt.click("currency");
    settle(&mut rt);
    let (x, y) = center(&rt, "pick-CAD");
    rt.touch(1, TouchPhase::Started, x, y, 0.1);
    rt.frame(0.12);
    rt.touch(1, TouchPhase::Moved, x, y - 100.0, 0.25);
    rt.frame(0.6);
    assert!(rt.find("rate-date-panel").is_none());
    rt.touch(1, TouchPhase::Ended, x, y - 100.0, 0.9);
    settle(&mut rt);
    assert!(rt.find("picker").is_some());
    assert!(rt.scroll_offset_f64("matches").unwrap().1 > 0.0);
    assert_eq!(caption(&rt, "result"), "3.92");
}

#[test]
fn compact_touch_hold_covers_the_picker_and_applies_inherited_date() {
    let mut rt = dated_history_expression((320.0, 568.0), false);
    rt.set_system_reduced_motion(true);
    rt.click("term-0");
    settle(&mut rt);
    let stationary = ["picker", "from", "expression", "result"].map(|key| element(&rt, key).rect);
    let (x, y) = center(&rt, "recent-EUR");
    rt.touch(1, TouchPhase::Started, x, y, 0.1);
    advance_hold_until_calendar_opens(&mut rt);
    assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · EUR 250");
    let sheet = element(&rt, "rate-date-panel");
    assert_eq!(sheet.rect, sheet.target);
    rt.touch(1, TouchPhase::Ended, x, y, 0.8);
    settle(&mut rt);
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    assert!(rt.state.tokens[0] == Token::Amount(Some(USD), "250".into()));
    assert_picker_is_covered(&rt);
    assert_eq!(
        stationary,
        ["picker", "from", "expression", "result"].map(|key| element(&rt, key).rect)
    );
    let [_, from_y, _, from_height] = element(&rt, "from").rect;
    let [_, term_y, _, term_height] = element(&rt, "term-2").rect;
    let y = sheet.rect[1];
    assert!(from_y + from_height <= y);
    assert!(term_y + term_height <= y || y <= term_y);

    let (x, y) = center(&rt, "rate-date-content");
    rt.wheel(x, y, -500.0);
    settle(&mut rt);
    rt.click("rate-date-inherit");
    settle(&mut rt);
    assert!(rt.find("picker").is_none());
    assert!(rt.state.tokens[0] == Token::Amount(Some(EUR), "250".into()));
    assert!(rt.find("amount-date-0").is_none());
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 24");
}

#[test]
fn calendar_back_keeps_the_picker_and_a_short_tap_preserves_the_override() {
    let mut rt = dated_history_expression((414.0, 896.0), false);
    rt.click("term-2");
    settle(&mut rt);
    hold_card(&mut rt, "recent-EUR");
    assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · EUR 85");
    assert_picker_is_covered(&rt);
    assert_eq!(
        element(&rt, "rate-date-panel").rect,
        element(&rt, "picker").rect
    );
    rt.click("rate-date-close");
    settle(&mut rt);
    assert!(rt.find("rate-date-panel").is_none());
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 24");
    rt.click("recent-GBP");
    settle(&mut rt);
    assert!(rt.find("picker").is_none());
    assert!(rt.state.tokens[2] == Token::Amount(Some(GBP), "85".into()));
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 24");
}

#[test]
fn returning_from_the_calendar_restores_scrolled_list_and_held_currency_focus() {
    let mut rt = dated_history_expression((414.0, 896.0), true);
    rt.click("term-2");
    settle(&mut rt);
    let (x, y) = center(&rt, "matches");
    rt.wheel(x, y, -900.0);
    settle(&mut rt);
    let original_card = element(&rt, "pick-ZAR").rect;
    let original_scroll = rt.scroll_offset_f64("matches").unwrap();
    assert!(original_scroll.1 > 0.0);
    hold_card(&mut rt, "pick-ZAR");
    assert_picker_is_covered(&rt);
    assert_eq!(rt.scroll_offset_f64("matches"), Some(original_scroll));
    rt.key(KeyEvent::from(Key::Escape));
    settle(&mut rt);
    rt.frame(0.3);
    assert_eq!(rt.scroll_offset_f64("matches"), Some(original_scroll));
    assert_eq!(element(&rt, "pick-ZAR").rect, original_card);
    assert!(element(&rt, "pick-ZAR").focused);
}

#[test]
fn calendar_slides_in_and_back_left_without_moving_the_picker_or_calculator() {
    let mut rt = dated_history_expression((414.0, 896.0), true);
    rt.click("term-2");
    settle(&mut rt);
    let keys = ["picker", "from", "expression", "result", "keypad"];
    let stationary = keys.map(|key| element(&rt, key).rect);
    let (x, y) = center(&rt, "recent-EUR");
    rt.pointer_down(x, y);
    advance_hold_until_calendar_opens(&mut rt);
    rt.pointer_up(x, y);
    rt.frame(0.06);
    let moving = element(&rt, "rate-date-panel");
    assert!(
        -moving.rect[2] < moving.rect[0] && moving.rect[0] < 0.0,
        "{:?}",
        moving.rect
    );
    assert_eq!(moving.opacity, 1.0);
    assert_eq!(moving.fill, Palette::new(true).panel);
    assert_eq!(moving.rect[1], stationary[0][1]);
    assert_eq!(keys.map(|key| element(&rt, key).rect), stationary);
    settle(&mut rt);
    assert_picker_is_covered(&rt);

    rt.key(KeyEvent::from(Key::Escape));
    rt.frame(0.08);
    let exiting = rt
        .elements()
        .into_iter()
        .find(|el| el.exiting && el.key.as_deref() == Some("rate-date-panel"))
        .unwrap();
    assert!(-exiting.rect[2] < exiting.rect[0] && exiting.rect[0] < 0.0);
    assert_eq!(exiting.opacity, 1.0);
    assert_eq!(exiting.rect[1], stationary[0][1]);
    assert_eq!(keys.map(|key| element(&rt, key).rect), stationary);
    settle(&mut rt);
    assert!(rt.find("rate-date-panel").is_none());
    assert!(element(&rt, "recent-EUR").focused);
}

#[test]
fn sixth_week_is_reachable_with_a_fixed_back_button_on_short_screens() {
    for size in [(414.0, 896.0), (320.0, 568.0), (320.0, 420.0)] {
        let mut rt = preview(Demo::default(), size, true);
        rt.click("term-2");
        settle(&mut rt);
        hold_card(&mut rt, "recent-EUR");
        let header = element(&rt, "rate-date-close").rect;
        rt.click("rate-date-prev-month");
        settle(&mut rt);
        let day = element(&rt, "rate-date-day-31");
        assert_eq!(day.accessible_name.as_deref(), Some("December 31, 2024"));
        if size.1 >= 568.0 {
            assert_eq!(day.visible, day.rect);
        } else {
            let (x, y) = center(&rt, "rate-date-content");
            rt.wheel(x, y, -900.0);
            settle(&mut rt);
            let day = element(&rt, "rate-date-day-31");
            assert_eq!(day.visible, day.rect);
        }
        assert_eq!(element(&rt, "rate-date-close").rect, header);
        rt.click("rate-date-day-31");
        settle(&mut rt);
        assert_eq!(caption(&rt, "amount-date-2"), "Dec 31, 2024");
    }
}

#[test]
fn a_prior_year_caption_stays_with_its_amount_when_wrapping() {
    let mut demo = Demo::default();
    demo.tokens
        .extend([Token::Op("+"), Token::Amount(None, "123456789".into())]);
    let mut rt = preview(demo, (320.0, 568.0), true);
    rt.click("currency");
    settle(&mut rt);
    hold_card(&mut rt, "recent-EUR");
    rt.click("rate-date-prev-month");
    settle(&mut rt);
    rt.click("rate-date-day-2");
    settle(&mut rt);
    assert_eq!(caption(&rt, "amount-date-6"), "Dec 2, 2024");
    let digits = element(&rt, "amount-digits-6").rect;
    let date = element(&rt, "amount-date-6").rect;
    let term = element(&rt, "term-6").rect;
    let first_term = element(&rt, "term-0").rect;
    let caret = element(&rt, "caret").rect;
    assert!(term[1] > first_term[1]);
    assert!(digits[1] >= term[1] && date[1] + date[3] <= term[1] + term[3]);
    assert_eq!(date[0], digits[0]);
    assert!(caret[0] - (digits[0] + digits[2]) <= 4.0);
}

#[test]
fn identical_amounts_use_their_own_dates_and_short_selection_preserves_the_override() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    for key in ["1", "00"] {
        rt.click(key);
    }
    choose(&mut rt, "currency", "recent-USD", "rate-date-day-10");
    for key in ["+", "1", "00"] {
        rt.click(key);
    }
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    assert!(rt.find("amount-date-2").is_none());
    assert_eq!(caption(&rt, "result"), "779.60");

    choose_calculation_date(&mut rt, "rate-date-week-ago");
    assert_eq!(caption(&rt, "result"), "778.00");
    assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.9040 PLN");
    rt.click("term-0");
    settle(&mut rt);
    assert_eq!(caption(&rt, "recent-rate-USD"), "3.8760");
    assert_eq!(caption(&rt, "recent-rate-EUR"), "4.2280");
    rt.click("recent-EUR");
    settle(&mut rt);
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    assert_eq!(caption(&rt, "result"), "813.20");
    rt.click("term-0");
    settle(&mut rt);
    hold_card(&mut rt, "recent-USD");
    let (x, y) = center(&rt, "rate-date-content");
    rt.wheel(x, y, -300.0);
    settle(&mut rt);
    rt.click("rate-date-inherit");
    settle(&mut rt);
    assert!(rt.find("amount-date-0").is_none());
    assert_eq!(caption(&rt, "result"), "780.80");

    rt.click("currency");
    settle(&mut rt);
    assert_eq!(caption(&rt, "recent-rate-USD"), "3.9040");
    rt.click("recent-EUR");
    settle(&mut rt);
    assert!(rt.find("amount-date-2").is_none());
    assert_eq!(caption(&rt, "result"), "814.60");
}

#[test]
fn a_date_can_be_set_before_input_and_today_stays_pinned_after_a_shared_change() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    rt.click("currency");
    settle(&mut rt);
    hold_card(&mut rt, "recent-EUR");
    assert_eq!(caption(&rt, "rate-date-heading"), "Rate date · EUR 0");
    rt.click("rate-date-close");
    settle(&mut rt);
    rt.click("close");
    settle(&mut rt);
    assert!(rt.find("term-0").is_none());
    assert_eq!(caption(&rt, "result"), "0");

    choose(&mut rt, "currency", "recent-EUR", "rate-date-today");
    assert_eq!(caption(&rt, "amount-date-0"), "Today");
    rt.click("2");
    assert_eq!(caption(&rt, "result"), "8.50");
    rt.click("+");
    choose(&mut rt, "currency", "recent-GBP", "rate-date-day-10");
    assert_eq!(caption(&rt, "amount-date-2"), "Jan 10");
    rt.click("3");
    assert_eq!(caption(&rt, "result"), "23.30");

    choose_calculation_date(&mut rt, "rate-date-week-ago");
    assert_eq!(caption(&rt, "result"), "23.30");
    rt.click("term-0");
    settle(&mut rt);
    assert_eq!(caption(&rt, "recent-rate-EUR"), "4.2500");
    rt.click("close");
    settle(&mut rt);
    rt.click("currency");
    settle(&mut rt);
    assert_eq!(caption(&rt, "recent-rate-GBP"), "4.9340");
}

#[test]
fn deletion_clear_and_history_replacement_remove_only_obsolete_overrides() {
    let mut rt = preview(Demo::initial(), (414.0, 896.0), true);
    choose_calculation_date(&mut rt, "rate-date-week-ago");
    for key in ["1", "2"] {
        rt.click(key);
    }
    choose(&mut rt, "currency", "recent-USD", "rate-date-day-10");
    rt.click("delete");
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    assert_eq!(caption(&rt, "result"), "3.88");
    rt.click("delete");
    assert_eq!(caption(&rt, "result"), "—");
    rt.click("delete");
    assert!(rt.find("term-0").is_none());
    rt.click("1");
    assert!(rt.find("amount-date-0").is_none());
    assert_eq!(caption(&rt, "result"), "3.90");

    choose(&mut rt, "currency", "recent-USD", "rate-date-day-10");
    rt.click("clear");
    rt.click("1");
    assert!(rt.find("amount-date-0").is_none());
    assert_eq!(caption(&rt, "result"), "3.90");

    choose(&mut rt, "currency", "recent-USD", "rate-date-day-10");
    rt.click("extras-toggle");
    settle(&mut rt);
    rt.click("history");
    settle(&mut rt);
    rt.click("close");
    settle(&mut rt);
    assert_eq!(caption(&rt, "amount-date-0"), "Jan 10");
    rt.click("history");
    settle(&mut rt);
    rt.click("history-first");
    settle(&mut rt);
    assert!(rt.find("amount-date-0").is_none());
    assert_eq!(caption(&rt, "rate-date-scope"), "Jan 24, 2025");
    assert_eq!(caption(&rt, "result"), "1,217.15");
}

#[test]
fn percent_forgets_its_amount_date_and_discount_checks_each_currency_term() {
    let mut rt = preview(Demo::study(true), (414.0, 896.0), true);
    assert_eq!(caption(&rt, "result"), "1,207.13");
    choose(&mut rt, "term-1", "recent-USD", "rate-date-day-10");
    assert_eq!(caption(&rt, "result"), "—");

    choose_calculation_date(&mut rt, "rate-date-day-10");
    choose(&mut rt, "term-1", "recent-USD", "rate-date-today");
    assert_eq!(caption(&rt, "result"), "—");
    choose(&mut rt, "term-3", "recent-EUR", "rate-date-today");
    assert_eq!(caption(&rt, "result"), "1,207.13");

    rt.click("delete");
    choose(&mut rt, "currency", "recent-USD", "rate-date-day-12");
    assert_eq!(caption(&rt, "amount-date-6"), "Jan 12");
    rt.click("percent");
    assert!(rt.find("amount-date-6").is_none());
    assert_eq!(caption(&rt, "result"), "1,207.13");
    rt.click("delete");
    assert!(rt.find("amount-date-6").is_none());
    rt.click("currency");
    settle(&mut rt);
    assert_eq!(caption(&rt, "recent-rate-USD"), "3.8760");
}
