//! Settings section (⌘,): the Data page (what's stored, backing up and
//! restoring) and the Voice page (voice, pace, hidden text, speech models).
//! See `docs/design/backup.md`.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    menu::{DropdownMenu as _, PopupMenuItem},
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::*;

use crate::stats;
use crate::store::Store;
use crate::store::backup::{self, BackupInfo};
use crate::ui::backup::{self as backup_ui, OnRestored, REVEAL};
use crate::ui::voice::{self, VoiceSettings, VoiceSetup, installed_voices};
use crate::voice::models::VOICES;
use crate::voice::tts::Pace;

/// Asks the root view to rebuild the panes, after a restore from this pane.
pub struct Restored;

pub struct SettingsPane {
    voice_setup: Entity<VoiceSetup>,
    /// The open tab: 0 is Data, 1 is Voice.
    page: usize,
    /// What the Data page shows, for the store revision it was read at.
    data: Option<(u64, Rc<Data>)>,
    _setup_subscription: Subscription,
}

impl EventEmitter<Restored> for SettingsPane {}

/// What the Data page shows.
struct Data {
    /// `1,956 answers, 13 lesson runs and 8 chats`, or why it couldn't be read.
    contents: String,
    /// `December 3, 2026, 09:12, to Oh My Deutsch 2026-12-03.db`.
    last_backup: Option<String>,
    copies: Vec<SafetyCopy>,
}

struct SafetyCopy {
    path: PathBuf,
    /// When the restore that made it happened.
    made: String,
    info: BackupInfo,
}

/// `December 3, 2026, 09:12`.
fn when(store: &Store, at: i64) -> String {
    store.local_time(at).map(|(day, time)| format!("{}, {time}", stats::date_label(day))).unwrap_or_default()
}

impl Data {
    fn read(store: &Store, backups_dir: &std::path::Path) -> Self {
        let contents = match store.summary() {
            Ok(info) => backup_ui::counts(&info),
            Err(err) => format!("couldn’t read your progress ({err})"),
        };
        let last_backup = store.last_backup().ok().flatten().map(|last| {
            let name = last.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            format!("{}, to {name}", when(store, last.at))
        });
        // A copy that no longer opens as a backup is left out rather than offered.
        let copies = backup::safety_copies(backups_dir)
            .into_iter()
            .filter_map(|copy| {
                let info = backup::inspect(&copy.path).ok()?;
                let (year, month, day, time) = copy.made;
                Some(SafetyCopy {
                    path: copy.path,
                    made: format!("{}, {time}", stats::civil_label(year, month, day)),
                    info,
                })
            })
            .collect();
        Self { contents, last_backup, copies }
    }
}

impl SettingsPane {
    /// `voice_setup` is the speech models' download state, shared with the Voice pane.
    pub fn new(voice_setup: Entity<VoiceSetup>, cx: &mut Context<Self>) -> Self {
        let subscription = cx.subscribe(&voice_setup, |_, _, _, cx| cx.notify());
        Self { voice_setup, page: 0, data: None, _setup_subscription: subscription }
    }

    /// Opens the Voice tab, for `examples/screenshots.rs`.
    #[cfg(feature = "screenshots")]
    pub fn show_voice(&mut self, cx: &mut Context<Self>) {
        self.page = 1;
        cx.notify();
    }

    fn data(&mut self, cx: &App) -> Rc<Data> {
        let store = cx.global::<Store>();
        if self.data.as_ref().is_none_or(|(revision, _)| *revision != store.revision()) {
            self.data = Some((store.revision(), Rc::new(Data::read(store, &backup_ui::backups_dir(cx)))));
        }
        self.data.as_ref().expect("filled above").1.clone()
    }

    fn render_data(&mut self, cx: &mut Context<Self>) -> Div {
        let data = self.data(cx);
        let pane = cx.entity().downgrade();
        let on_restored: OnRestored = Rc::new(move |_, cx| {
            let _ = pane.update(cx, |_, cx| cx.emit(Restored));
        });

        let location = crate::store::data_dir();
        let progress = row(
            "Your progress",
            format!("{}, kept in {}.", data.contents, voice::tilde(&location)),
            button("show-progress-file", REVEAL)
                .on_click(move |_, _, cx| cx.reveal_path(&location.join("progress.db"))),
            cx,
        );

        let backed_up = match &data.last_backup {
            Some(last) => format!("Last backup: {last}."),
            None => "No backups yet. Save a copy somewhere safe, like iCloud Drive or a USB stick.".to_string(),
        };
        let back_up = row(
            "Back up",
            backed_up,
            button("back-up-now", "Back Up Now…").on_click(|_, window, cx| backup_ui::back_up(window, cx)),
            cx,
        );

        let restore = row(
            "Restore",
            "Replace your progress with a backup. Your current progress is saved first.",
            button("restore-from-backup", "Restore from Backup…").on_click({
                let on_restored = on_restored.clone();
                move |_, window, cx| backup_ui::restore(on_restored.clone(), window, cx)
            }),
            cx,
        );

        let copies = data.copies.iter().enumerate().map(|(ix, copy)| {
            let (data, on_restored) = (data.clone(), on_restored.clone());
            let id = copy.path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            let restore =
                Button::new(SharedString::from(id)).ghost().small().label("Restore…").on_click(move |_, window, cx| {
                    let copy = &data.copies[ix];
                    let safety_dir = backup_ui::backups_dir(cx);
                    backup_ui::confirm_restore(
                        copy.path.clone(),
                        safety_dir,
                        &copy.info,
                        on_restored.clone(),
                        window,
                        cx,
                    );
                });
            row(
                format!("Before the restore on {}", copy.made),
                format!("{}.", capitalized(&backup_ui::counts(&copy.info))),
                restore,
                cx,
            )
        });

        v_flex()
            .gap_6()
            .child(intro(
                "Your progress lives in one file on this computer. Back it up to keep it safe or move it.",
                cx,
            ))
            .child(progress)
            .child(back_up)
            .child(restore)
            .children(copies)
    }

    fn render_voice(&self, cx: &mut Context<Self>) -> Div {
        let settings = cx.global::<VoiceSettings>();
        let (chosen, pace, hide_text) = (settings.voice, settings.pace, settings.hide_text);
        let installed = installed_voices(cx);
        // The voice that plays: the chosen one, or the first installed if it's gone.
        let playing = installed.iter().find(|voice| voice.id == chosen).or(installed.first()).map(|voice| voice.id);
        // With nothing installed the menu is disabled, but still names the voice that will play.
        let listed = if installed.is_empty() { VOICES.iter().collect() } else { installed.clone() };
        let voice_options = listed.iter().map(|voice| (voice.id, voice.title)).collect();
        let voice = row(
            "Voice",
            if installed.is_empty() {
                "Download a voice below first."
            } else {
                "Who the Partner speaks with. A chat that's open keeps its voice; switch it there."
            },
            dropdown("voice-choice", voice_options, playing.unwrap_or(VOICES[0].id), installed.is_empty(), |id, cx| {
                if let Some(voice) = VOICES.iter().find(|voice| voice.id == id) {
                    voice::update_settings(cx, |settings| settings.voice = voice.id);
                }
            }),
            cx,
        );

        // 0.7× is left to a chat's "Slower", which plays one turn two steps down.
        let paces = Pace::ALL[1..].iter().map(|pace| (pace.label, pace.label)).collect();
        let pace = row(
            "Pace",
            "How fast the Partner speaks.",
            dropdown("voice-pace", paces, pace.label, false, |label, cx| {
                if let Some(pace) = Pace::ALL.iter().find(|pace| pace.label == label) {
                    voice::update_settings(cx, |settings| settings.pace = *pace);
                }
            }),
            cx,
        );

        let hide_text = row(
            "Hide text",
            "Listening practice: show the Partner's words only after they're spoken.",
            Switch::new("voice-hide-text")
                .checked(hide_text)
                .on_click(|hide: &bool, _, cx| voice::update_settings(cx, |settings| settings.hide_text = *hide)),
            cx,
        );

        v_flex()
            .gap_6()
            .child(intro("How the Partner sounds in a voice chat, and the speech models on this computer.", cx))
            .child(voice)
            .child(pace)
            .child(hide_text)
            .child(self.voice_setup.clone())
    }
}

/// The muted line that opens a tab.
fn intro(text: &'static str, cx: &App) -> Div {
    div().text_sm().text_color(cx.theme().muted_foreground).child(text)
}

/// One setting: its name and an explanation on the left, its control on the right.
fn row(
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
    control: impl IntoElement,
    cx: &App,
) -> Div {
    h_flex()
        .gap_6()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                .child(div().text_sm().text_color(cx.theme().muted_foreground).child(description.into())),
        )
        .child(div().flex_none().child(control))
}

/// An outline button for a setting's command.
fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).outline().small().label(label)
}

/// A button showing `value`'s label, with a menu of `options` (value, label).
fn dropdown(
    id: &'static str,
    options: Vec<(&'static str, &'static str)>,
    value: &'static str,
    disabled: bool,
    on_change: impl Fn(&str, &mut App) + 'static,
) -> impl IntoElement {
    let label = options.iter().find(|(option, _)| *option == value).map_or(value, |(_, label)| *label);
    let on_change = Rc::new(on_change);
    Button::new(id).outline().small().label(label).dropdown_caret(true).disabled(disabled).dropdown_menu_with_anchor(
        Anchor::TopRight,
        move |menu, _, _| {
            options.iter().fold(menu, |menu, (option, label)| {
                let (option, on_change) = (*option, on_change.clone());
                menu.item(
                    PopupMenuItem::new(*label).checked(option == value).on_click(move |_, _, cx| on_change(option, cx)),
                )
            })
        },
    )
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

impl Render for SettingsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.page == 0 { self.render_data(cx) } else { self.render_voice(cx) };
        let tabs = TabBar::new("settings-tabs")
            .underline()
            .selected_index(self.page)
            .children(["Data", "Voice"].map(|label| TabItem::new().label(label)))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.page = *ix;
                cx.notify();
            }));

        v_flex()
            .size_full()
            .child(
                v_flex()
                    .px_8()
                    .pt_8()
                    .gap_4()
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Settings"))
                    .child(tabs),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .id(if self.page == 0 { "settings-data" } else { "settings-voice" })
                    .child(div().px_8().py_6().max_w(px(760.)).child(body)),
            )
    }
}
