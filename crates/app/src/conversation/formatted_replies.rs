use gpui_kit::{
    App, AppContext, Entity, ImageCacheError, ImageSource, IntoElement, Styled,
    base::text::{Link, TextView, TextViewState},
};
use std::{io, sync::Arc};

const MORE_THAN_FIT_ON_A_SCREEN: usize = 200;

#[derive(Default)]
pub struct FormattedReplies {
    by_last_drawn: Vec<FormattedReply>,
}

struct FormattedReply {
    entry: usize,
    text: Entity<TextViewState>,
}

impl FormattedReplies {
    pub fn show(&mut self, entry: usize, text: &str, cx: &mut App) -> impl IntoElement + use<> {
        let replies = &mut self.by_last_drawn;
        let reply = match replies.iter().position(|reply| reply.entry == entry) {
            Some(position) => replies.remove(position),
            None => FormattedReply {
                entry,
                text: cx.new(|cx| TextViewState::markdown(text, cx)),
            },
        };
        reply.text.update(cx, |shown, cx| shown.set_text(text, cx));
        let view = TextView::new(&reply.text)
            .w_full()
            .image_source(|_| never_loaded())
            .link(only_to_the_web);
        replies.push(reply);
        self.forget_the_oldest_if_full(cx);
        view
    }

    pub fn is_formatted(&self, entry: usize, cx: &App) -> bool {
        self.by_last_drawn
            .iter()
            .find(|reply| reply.entry == entry)
            .is_none_or(|reply| !reply.text.read(cx).is_parsing())
    }

    fn forget_the_oldest_if_full(&mut self, cx: &App) {
        let replies = &mut self.by_last_drawn;
        if replies.len() > MORE_THAN_FIT_ON_A_SCREEN
            && let Some(oldest) = replies
                .iter()
                .position(|reply| !reply.text.read(cx).is_parsing())
        {
            replies.remove(oldest);
        }
    }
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
