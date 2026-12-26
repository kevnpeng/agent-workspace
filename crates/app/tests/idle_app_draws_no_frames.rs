use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext};
use std::time::Duration;

const FRAME: Duration = Duration::from_millis(100);
const FRAMES_PER_MINUTE: u32 = 600;

#[gpui_kit::test]
fn an_idle_app_draws_no_frames(cx: &mut TestAppContext) {
    cx.update(app::start);
    cx.run_until_parked();
    let window = cx.windows()[0];
    run_for_a_minute(window, cx);

    let settled = frames_drawn(window, cx);
    assert!(settled > 0, "the window never appeared");
    run_for_a_minute(window, cx);
    assert_eq!(frames_drawn(window, cx), settled);
}

fn run_for_a_minute(window: AnyWindowHandle, cx: &mut TestAppContext) {
    for _ in 0..FRAMES_PER_MINUTE {
        cx.executor().advance_clock(FRAME);
        cx.run_until_parked();
        cx.update_window(window, |_, window, cx| window.simulate_next_frame(cx))
            .expect("the window is open");
    }
}

fn frames_drawn(window: AnyWindowHandle, cx: &mut TestAppContext) -> u64 {
    cx.update_window(window, |_, window, _| {
        window
            .frame_duration_snapshot()
            .draw_duration_histogram
            .len()
    })
    .expect("the window is open")
}
