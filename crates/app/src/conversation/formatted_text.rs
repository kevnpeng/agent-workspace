use gpui_kit::{
    App, ElementId, ImageCacheError, ImageSource, IntoElement, SharedString, Styled,
    base::text::{Link, TextView},
};
use std::{io, sync::Arc};

pub fn formatted_text(id: impl Into<ElementId>, text: SharedString) -> impl IntoElement {
    TextView::markdown(id, text)
        .w_full()
        .image_source(|_| never_loaded())
        .link(only_to_the_web)
}

fn never_loaded() -> ImageSource {
    ImageSource::Custom(Arc::new(|_, _| {
        let reason = io::Error::other("images in replies are not loaded");
        Some(Err(ImageCacheError::Io(Arc::new(reason))))
    }))
}

fn only_to_the_web(link: &Link, _: &App) -> Option<Link> {
    let address = link.url.to_ascii_lowercase();
    let is_web = address.starts_with("https://") || address.starts_with("http://");
    is_web.then(|| link.clone())
}
