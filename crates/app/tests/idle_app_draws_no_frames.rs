use gpui_kit::{TestAppContext, VisualTestContext};
use std::time::Duration;

const HOUR: Duration = Duration::from_secs(60 * 60);

#[gpui_kit::test]
fn an_idle_app_draws_no_frames(cx: &mut TestAppContext) {
    cx.update(app::start);
    cx.run_until_parked();
    let [window] = cx.windows()[..] else {
        panic!("the app should open one window");
    };
    let cx = &mut VisualTestContext::from_window(window, cx);
    assert!(frames_drawn(cx) > 0, "the window never drew");

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert_idle_for_an_hour(cx, "active");
    cx.deactivate_window();
    assert_idle_for_an_hour(cx, "inactive");
}

fn assert_idle_for_an_hour(cx: &mut VisualTestContext, window_state: &str) {
    let drawn_before = frames_drawn(cx);
    cx.executor().advance_clock(HOUR);
    let drawn = frames_drawn(cx) - drawn_before;
    let requested = cx.update(|window, cx| window.simulate_next_frame(cx));
    assert_eq!(drawn, 0, "the {window_state} window drew frames");
    assert_eq!(requested, 0, "the {window_state} window asked for a frame");
    assert!(
        !timers_are_waiting(cx),
        "a timer keeps running while the window is {window_state}"
    );
}

fn frames_drawn(cx: &mut VisualTestContext) -> u64 {
    cx.update(|window, _| {
        window
            .frame_duration_snapshot()
            .draw_duration_histogram
            .len()
    })
}

fn timers_are_waiting(cx: &VisualTestContext) -> bool {
    cx.executor()
        .dispatcher()
        .as_test()
        .expect("the test simulates time")
        .scheduler()
        .has_pending_tasks()
}
