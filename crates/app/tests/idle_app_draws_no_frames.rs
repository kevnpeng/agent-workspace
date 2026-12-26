use gpui_kit::{TestAppContext, VisualTestContext};
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(100);
const FRAMES_PER_HOUR: u32 = 36_000;

#[gpui_kit::test]
fn an_idle_app_draws_no_frames(cx: &mut TestAppContext) {
    cx.update(app::start);
    cx.run_until_parked();
    let window = *cx.windows().first().expect("the app opened no window");
    let cx = &mut VisualTestContext::from_window(window, cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let drawn_at_startup = frames_drawn(cx);
    assert!(drawn_at_startup > 0, "the window never drew");

    for _ in 0..FRAMES_PER_HOUR {
        cx.executor().advance_clock(FRAME);
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    assert_eq!(
        frames_drawn(cx) - drawn_at_startup,
        0,
        "the app drew frames during an idle hour"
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
