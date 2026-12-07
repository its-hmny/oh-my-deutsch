//! Pieces both chat views build from, typed and spoken: the engine's event pump,
//! keeping the message scroller in step with the [`Transcript`], and the shared
//! parts of the screen (title row, alerts, retry and verdict lines).

use async_channel::Receiver;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _,
    alert::Alert,
    button::{Button, ButtonVariants as _},
    h_flex,
    message_scroller::MessageScrollerState,
    tag::Tag,
};
use gpui_kit::*;

use super::ConversationEvent;
use super::feedback::{self, drill_link};
use crate::chat::transcript::{Change, Transcript};
use crate::chat::{ChatError, ChatEvent, Feedback, Issue, Status};
use crate::store;
use crate::ui::providers;

/// Passes the engine's events to the view until the engine or the view goes away.
pub fn pump<V: 'static>(
    events: Option<Receiver<ChatEvent>>,
    cx: &mut Context<V>,
    on_event: fn(&mut V, ChatEvent, &mut Context<V>),
) -> Option<Task<()>> {
    let events = events?;
    Some(cx.spawn(async move |this, cx| {
        while let Ok(event) = events.recv().await {
            if this.update(cx, |this, cx| on_event(this, event, cx)).is_err() {
                break;
            }
        }
    }))
}

/// Tells the scroller what changed in the transcript, and redraws.
pub fn sync<V: 'static>(scroller: &Entity<MessageScrollerState>, change: Change, cx: &mut Context<V>) {
    scroller.update(cx, |state, cx| {
        let _ = match change {
            Change::Added(count) => state.append(count, cx),
            Change::Changed(index) => state.remeasure_items(index..index + 1, cx),
            Change::Removed(index) => state.splice(index..index + 1, 0, cx),
        };
    });
    cx.notify();
}

/// Back to the chat list, the title and the level.
pub fn title_row(
    back: &'static str,
    transcript: &Transcript,
    on_back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    h_flex()
        .gap_2()
        .child(Button::new(back).ghost().small().icon(IconName::ChevronLeft).label("All chats").on_click(on_back))
        .child(div().font_weight(FontWeight::MEDIUM).child(transcript.title.clone()))
        .child(Tag::secondary().small().child(transcript.level.as_str()))
}

/// The chat's problems: it couldn't start, the provider isn't signed in, the usage
/// limit, a store error. `prefix` keeps the element ids apart.
pub fn alerts(prefix: &str, transcript: &Transcript, cx: &App) -> Vec<AnyElement> {
    let id = |name: &str| SharedString::from(format!("{prefix}-{name}"));
    let mut alerts = Vec::new();
    if let Some(error) = &transcript.start_error {
        alerts.push(Alert::error(id("start-error"), format!("Couldn't start the chat. {error}")).into_any_element());
    }
    if let Some(ChatError::NotLoggedIn) = transcript.banner {
        let provider = providers::backend(cx).provider;
        let text = format!("{} isn't signed in. {} Then retry.", provider.name(), provider.sign_in_hint());
        alerts.push(Alert::warning(id("login"), text).into_any_element());
    }
    if let Status::RateLimited { resets_at } = transcript.status {
        alerts.push(Alert::info(id("limit"), rate_limit_text(resets_at)).into_any_element());
    }
    if let Some(error) = &transcript.store_error {
        alerts.push(Alert::error(id("store-error"), error.clone()).into_any_element());
    }
    alerts
}

fn rate_limit_text(resets_at: Option<i64>) -> String {
    let Some(resets_at) = resets_at else { return "Usage limit reached. Try again later.".to_string() };
    let minutes = ((resets_at - store::now()).max(0) + 59) / 60;
    let wait = match minutes {
        0..=1 => "a minute".to_string(),
        2..=59 => format!("{minutes} min"),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    };
    format!("Usage limit reached. It resets in {wait}; your chat is saved.")
}

/// A small ghost Retry button.
fn retry(id: impl Into<ElementId>, on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Button {
    Button::new(id).ghost().xsmall().icon(IconName::RotateCw).label("Retry").on_click(on_retry)
}

/// Under a failed Partner reply.
pub fn reply_failed(
    id: impl Into<ElementId>,
    error: &ChatError,
    on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    h_flex()
        .gap_2()
        .text_color(cx.theme().danger)
        .child(format!("Couldn't get a reply. {error}"))
        .child(retry(id, on_retry))
}

/// Under a learner message the Tutor couldn't check.
pub fn feedback_failed(
    id: impl Into<ElementId>,
    on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    cx: &App,
) -> Div {
    h_flex().gap_2().text_color(cx.theme().muted_foreground).child("Feedback unavailable").child(retry(id, on_retry))
}

/// The verdict under a checked learner message, e.g. "2 errors".
pub fn verdict_line(feedback: &Feedback, cx: &App) -> Div {
    let (icon, color, title) = feedback::verdict(feedback, cx);
    h_flex().gap_1().text_color(color).child(Icon::new(icon).xsmall()).child(title)
}

/// "Practise in drill", for an issue that links to a drill item.
pub fn practise_button<V: EventEmitter<ConversationEvent>>(
    id: impl Into<ElementId>,
    issue: &Issue,
    cx: &Context<V>,
) -> Option<AnyElement> {
    drill_link(issue).map(|(drill, item)| {
        Button::new(id)
            .ghost()
            .xsmall()
            .label("Practise in drill")
            .on_click(
                cx.listener(move |_, _, _, cx| cx.emit(ConversationEvent::OpenDrill { drill, key: item.clone() })),
            )
            .into_any_element()
    })
}
