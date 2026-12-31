use std::{cell::Cell, rc::Rc};

use rune::{Color, Cx, El, Stage, Story, Tx, col, el, row, text, tok};

pub const PHONE_SIZE: (f32, f32) = (414.0, 896.0);

const PRESETS: &[(&str, Option<(f32, f32)>)] = &[
    ("Phone · 414 × 896", Some(PHONE_SIZE)),
    ("Compact · 320 × 568", Some((320.0, 568.0))),
    ("Classic · 375 × 667", Some(crate::SIZE)),
    ("Large · 430 × 820", Some((430.0, 820.0))),
    ("Window", None),
];

pub fn screen_story<S: 'static>(
    name: &'static str,
    init: fn() -> S,
    view: fn(&S, &mut Cx<S>) -> El,
    explicit_size: bool,
) -> Story<S> {
    let selected = Rc::new(Cell::new(if explicit_size {
        None
    } else {
        Some(PHONE_SIZE)
    }));
    let viewport = selected.clone();
    Story::new(name, init, move |state, cx| match viewport.get() {
        Some(size) => framed_view(state, cx, view, size),
        None => view(state, cx),
    })
    .stage(Stage::Fill)
    .side(move |_, cx| {
        let theme = tok::theme(cx.system_dark());
        col()
            .w_full()
            .gap(2.0)
            .child(
                text("Viewport")
                    .font(tok::type_::SECTION)
                    .color(theme.text_secondary),
            )
            .children(PRESETS.iter().enumerate().map(|(index, &(label, size))| {
                let active = selected.get() == size;
                let selected = selected.clone();
                row()
                    .key(format!("viewport-{index}"))
                    .role("button")
                    .focusable(true)
                    .w_full()
                    .h(28.0)
                    .px(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if active {
                        theme.control_off
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(theme.hover)
                    .on_press(move |_: &mut S, tx: &mut Tx| {
                        selected.set(size);
                        tx.instant();
                    })
                    .child(text(label).font(tok::type_::LABEL).color(theme.text))
            }))
    })
}

fn framed_view<S: 'static>(
    state: &S,
    cx: &mut Cx<S>,
    view: fn(&S, &mut Cx<S>) -> El,
    (w, h): (f32, f32),
) -> El {
    let (area_w, area_h) = cx.window_size();
    let theme = tok::theme(cx.system_dark());
    let scale = ((area_w - 24.0).max(0.0) / w)
        .min((area_h - 24.0).max(0.0) / h)
        .min(1.0);

    // Let the view lay out at the device size before scaling the finished screen.
    cx.set_window_size((w, h));
    let content = view(state, cx);
    cx.set_window_size((area_w, area_h));

    col().w_full().h_full().child(
        el().key("screen-viewport")
            .absolute((area_w - w) / 2.0, (area_h - h) / 2.0)
            .size(w, h)
            .scale(scale)
            .clip_rounded(0.0)
            .outline(1.0, 0.0, theme.separator)
            .child(content.size(w, h)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, home};
    use cconverter::counter::{self, State};
    use rune::{App, AppSpec, ElementInfo, Env, Key, KeyEvent, Playground, Runtime};

    fn measuring_view(_: &(), cx: &mut Cx<()>) -> El {
        let (w, h) = cx.window_size();
        col()
            .w_full()
            .h_full()
            .center()
            .child(text(format!("{w}×{h}")).key("dimensions"))
    }

    fn measuring_playground(explicit_size: bool) -> Playground<()> {
        Playground::new()
            .bar(false)
            .story(screen_story(
                "Screens/Test",
                || (),
                measuring_view,
                explicit_size,
            ))
            .story(Story::new("Components/Test", || (), measuring_view).stage(Stage::Fill))
            .story(screen_story(
                "Screens/Counter",
                State::default,
                |s, cx| counter::view(s, cx.system_dark()),
                explicit_size,
            ))
    }

    fn runtime(playground: Playground<()>) -> Runtime<()> {
        let size = (1060.0, 800.0);
        App::new(AppSpec::new("Test Studio", size, || (), home))
            .playground(playground)
            .headless_runtime(size, Env::new(true, 1.0))
    }

    fn element(rt: &Runtime<()>, key: &str) -> ElementInfo {
        rt.elements()
            .into_iter()
            .find(|element| !element.exiting && element.key.as_deref() == Some(key))
            .unwrap()
    }

    fn stage(rt: &Runtime<()>) -> [f32; 4] {
        rt.elements()
            .into_iter()
            .find(|element| {
                !element.exiting
                    && element
                        .key
                        .as_deref()
                        .and_then(|key| key.strip_prefix("playground-stage-"))
                        .is_some_and(|generation| generation.parse::<u32>().is_ok())
            })
            .unwrap()
            .rect
    }

    fn assert_dimensions(rt: &Runtime<()>, expected: &str) {
        assert_eq!(element(rt, "dimensions").text.as_deref(), Some(expected));
    }

    fn assert_centered(rt: &Runtime<()>) {
        let [x, y, w, h] = stage(rt);
        let [fx, fy, fw, fh] = element(rt, "screen-viewport").rect;
        assert!(
            fx >= x && fy >= y && fx + fw <= x + w && fy + fh <= y + h,
            "{fx}, {fy}, {fw}, {fh} outside {x}, {y}, {w}, {h}"
        );
        assert!((fx + fw / 2.0 - x - w / 2.0).abs() <= 1.0);
        assert!((fy + fh / 2.0 - y - h / 2.0).abs() <= 1.0);
        assert!((fw / fh - 414.0 / 896.0).abs() < 0.005);
    }

    #[test]
    fn phone_uses_logical_size_and_fits_the_stage_after_resize() {
        let mut rt = runtime(measuring_playground(false));
        rt.open_playground("Screens/Test", None);
        assert_dimensions(&rt, "414×896");
        assert_centered(&rt);

        rt.set_viewport((800.0, 600.0), 1.0);
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        rt.frame(2.0 / 60.0);
        assert_dimensions(&rt, "414×896");
        assert_centered(&rt);
    }

    #[test]
    fn viewport_presets_are_selectable_and_the_counter_is_interactive() {
        let mut rt = runtime(measuring_playground(false));
        rt.open_playground("Screens/Test", None);
        rt.click("viewport-1");
        assert_dimensions(&rt, "320×568");
        rt.click("viewport-2");
        assert_dimensions(&rt, "375×667");
        rt.click("viewport-3");
        assert_dimensions(&rt, "430×820");
        rt.click("viewport-0");
        assert_dimensions(&rt, "414×896");
        rt.click("viewport-4");
        assert_dimensions(&rt, "594×800");
        assert!(rt.find("screen-viewport").is_none());

        rt.open_playground("Screens/Counter", None);
        assert_centered(&rt);
        rt.click("increment");
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("1")));
    }

    #[test]
    fn converter_starts_empty_and_commits_one_rate_date_inside_the_same_phone_frame() {
        let mut rt = runtime(catalog::playground(false));
        rt.open_playground(catalog::DEFAULT, None);
        assert_centered(&rt);
        assert!(element(&rt, "screen-viewport").clips);
        let caption = |rt: &Runtime<()>, key: &str| element(rt, key).text.unwrap();
        assert_eq!(caption(&rt, "result"), "0");
        assert_eq!(caption(&rt, "from-label"), "From");
        assert_eq!(caption(&rt, "to-label"), "To");
        assert_eq!(caption(&rt, "exchange-rate"), "1 USD = 3.9200 PLN");
        assert_eq!(caption(&rt, "rate-date-scope"), "Today");
        assert!(rt.find("term-0").is_none());

        let settle = |rt: &mut Runtime<()>| {
            rt.settle_all();
            rt.frame(1.0 / 60.0);
        };
        rt.click("from");
        settle(&mut rt);
        rt.click("recent-EUR");
        settle(&mut rt);
        rt.click("to");
        settle(&mut rt);
        let picker = element(&rt, "picker").rect;
        let phone = element(&rt, "screen-viewport").rect;
        assert!((picker[0] - phone[0]).abs() <= 1.0);
        assert!((picker[2] - phone[2]).abs() <= 1.0);
        assert!((picker[1] + picker[3] - phone[1] - phone[3]).abs() <= 1.0);
        rt.key(KeyEvent::from(Key::Text("GBP".into())));
        rt.click("pick-GBP");
        settle(&mut rt);
        assert!(rt.find("picker").is_none());

        for key in ["2", "0", "+", "5", "currency"] {
            rt.click(key);
        }
        settle(&mut rt);
        rt.click("recent-USD");
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), "20.92");
        assert_eq!(caption(&rt, "exchange-rate"), "1 EUR = 0.8500 GBP");
        let terms =
            |rt: &Runtime<()>| ["term-0", "term-1", "term-2"].map(|key| element(rt, key).rect);
        let expression = terms(&rt);

        rt.click("rate-date-icon");
        settle(&mut rt);
        assert_eq!(
            element(&rt, "rate-date-panel").rect,
            element(&rt, "keypad").rect
        );
        assert!(rt.find("rate-date-apply").is_none());
        rt.click("rate-date-day-10");
        settle(&mut rt);
        assert!(rt.find("rate-date-panel").is_none());
        assert!(element(&rt, "calculation-rate-date").focused);
        assert_eq!(caption(&rt, "result"), "21.07");
        assert_eq!(caption(&rt, "exchange-rate"), "1 EUR = 0.8569 GBP");
        assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");
        assert_eq!(terms(&rt), expression);

        for use_escape in [false, true] {
            rt.click("calculation-rate-date");
            settle(&mut rt);
            if use_escape {
                rt.key(KeyEvent::from(Key::Escape));
            } else {
                rt.click("rate-date-close");
            }
            settle(&mut rt);
            assert!(rt.find("rate-date-panel").is_none());
            assert!(element(&rt, "calculation-rate-date").focused);
            assert_eq!(caption(&rt, "rate-date-scope"), "Jan 10, 2025");
            assert_eq!(caption(&rt, "result"), "21.07");
            assert_eq!(terms(&rt), expression);
        }
        rt.click("extras-toggle");
        settle(&mut rt);
        rt.click("history");
        settle(&mut rt);
        assert_eq!(
            element(&rt, "history-panel").rect,
            element(&rt, "keypad").rect
        );
        rt.click("close");
        settle(&mut rt);
        assert_eq!(caption(&rt, "result"), "21.07");
    }

    #[test]
    fn scaled_converter_opens_its_amount_calendar_during_a_held_pointer_press() {
        let mut rt = runtime(catalog::playground(false));
        rt.set_viewport((1060.0, 800.0), 2.0);
        rt.open_playground(catalog::DEFAULT, None);
        assert!(element(&rt, "screen-viewport").rect[2] < PHONE_SIZE.0);
        rt.click("1");
        rt.click("currency");
        rt.settle_all();
        rt.frame(1.0 / 60.0);

        let [x, y, w, h] = element(&rt, "recent-EUR").rect;
        let (x, y) = (x + w / 2.0, y + h / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        assert!(
            rt.next_wake()
                .is_some_and(|delay| (0.39..=0.51).contains(&delay.as_secs_f64()))
        );
        rt.pointer_move(x + 8.0, y);
        rt.frame(0.6);
        rt.settle_all();
        rt.frame(1.0 / 60.0);
        assert_eq!(
            element(&rt, "rate-date-heading").text.as_deref(),
            Some("Rate date · EUR 1")
        );
        assert_eq!(element(&rt, "result").text.as_deref(), Some("3.92"));
        rt.pointer_up(x + 8.0, y);
        rt.frame(0.0);
        assert!(rt.find("rate-date-panel").is_some());
    }

    #[test]
    fn explicit_stage_size_and_component_previews_fill_the_stage() {
        let mut rt = runtime(measuring_playground(true));
        rt.open_playground("Screens/Test", None);
        assert_dimensions(&rt, "594×800");
        assert!(rt.find("screen-viewport").is_none());

        let mut rt = runtime(measuring_playground(false));
        rt.open_playground("Components/Test", None);
        assert_dimensions(&rt, "594×800");
        assert!(rt.find("screen-viewport").is_none());
        assert!(rt.find("viewport-0").is_none());
    }
}
