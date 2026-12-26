use gpui_kit::QuitMode;

fn main() {
    gpui_kit::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(app::start);
}
