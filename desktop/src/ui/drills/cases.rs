//! Cases drill: a sentence with a gap and a cue word under it; pick the declined form in a 4×4
//! grid of cases by genders, see why. See `docs/design/cases.md`.
//!
//! Keyboard: a case key (`N`, `A`, `D`, `G`) picks the row, then a gender key (`M`, `F`, `N`,
//! `P`) answers with that cell, so `N` means Nominativ first and Neutrum second; Esc lets go of
//! the row. The arrow keys move a cursor over the cells and Space answers with it. ⌘E reveals
//! the hint before answering; Enter or Space continue after.
//!
//! The cells are not Tab stops: each has its keys, and a focused button would also activate on
//! Enter or Space, answering twice.

use gpui_kit::component::{
    ActiveTheme as _, IconName, Selectable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    tag::Tag,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::kit::{self, Outcome};
use super::{NewSession, RevealHint};
use crate::content;
use crate::content::cases::{self, Case, Cell, Gender};
use crate::practice::Drill;
use crate::practice::cases::{Judgement, Question};
use crate::practice::session::Session;
use crate::practice::setup::{Catalog, CatalogItem, Facet, FacetOption, Setup};
use crate::store::{Attempt, Store};

actions!(
    cases_drill,
    [
        KeyN,
        KeyA,
        KeyD,
        KeyG,
        KeyM,
        KeyF,
        KeyP,
        LetGo,
        CursorUp,
        CursorDown,
        CursorLeft,
        CursorRight,
        PickCursor,
        Continue
    ]
);

const CONTEXT: &str = "CasesDrill";

/// Registers the drill's key bindings; called once at startup via [`super::init`].
pub(super) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("n", KeyN, Some(CONTEXT)),
        KeyBinding::new("a", KeyA, Some(CONTEXT)),
        KeyBinding::new("d", KeyD, Some(CONTEXT)),
        KeyBinding::new("g", KeyG, Some(CONTEXT)),
        KeyBinding::new("m", KeyM, Some(CONTEXT)),
        KeyBinding::new("f", KeyF, Some(CONTEXT)),
        KeyBinding::new("p", KeyP, Some(CONTEXT)),
        KeyBinding::new("escape", LetGo, Some(CONTEXT)),
        KeyBinding::new("up", CursorUp, Some(CONTEXT)),
        KeyBinding::new("down", CursorDown, Some(CONTEXT)),
        KeyBinding::new("left", CursorLeft, Some(CONTEXT)),
        KeyBinding::new("right", CursorRight, Some(CONTEXT)),
        KeyBinding::new("space", PickCursor, Some(CONTEXT)),
        KeyBinding::new("enter", Continue, Some(CONTEXT)),
    ]);
}

/// The key that picks a row.
fn case_key(case: Case) -> &'static str {
    match case {
        Case::Nom => "n",
        Case::Akk => "a",
        Case::Dat => "d",
        Case::Gen => "g",
    }
}

/// The key that picks a column once a row is picked.
fn gender_key(gender: Gender) -> &'static str {
    match gender {
        Gender::Masc => "m",
        Gender::Fem => "f",
        Gender::Neut => "n",
        Gender::Plural => "p",
    }
}

/// The drill's items for its setup: every sentence with each of its cues, by case, trigger and cue.
pub(super) fn catalog() -> Catalog {
    let content = content::get();
    let (mut case_ids, mut trigger_ids, mut cue_ids) = (Vec::new(), Vec::new(), Vec::new());
    let items = content
        .case_items
        .iter()
        .map(|item| {
            let sentence = &content.case_sentences[item.sentence];
            let case = sentence.case();
            let group = sentence.trigger.group();
            let cue = cases::cue_group(&item.cue).unwrap_or("der");
            if !case_ids.contains(&case) {
                case_ids.push(case);
            }
            if !trigger_ids.contains(&group) {
                trigger_ids.push(group);
            }
            if !cue_ids.contains(&cue) {
                cue_ids.push(cue);
            }
            CatalogItem {
                key: item.key.clone(),
                level: sentence.level,
                facets: vec![("case", case.id()), ("trigger", group), ("cue", cue)],
            }
        })
        .collect();
    // Only the options some item has, in their natural order.
    let cases_offered = Case::ALL
        .into_iter()
        .filter(|case| case_ids.contains(case))
        .map(|case| FacetOption { id: case.id(), label: case.label() })
        .collect();
    let triggers = cases::TRIGGER_GROUPS
        .iter()
        .filter(|(id, _)| trigger_ids.contains(id))
        .map(|&(id, label)| FacetOption { id, label })
        .collect();
    let cues = cases::CUE_GROUPS
        .iter()
        .filter(|(id, _)| cue_ids.contains(id))
        .map(|&(id, label)| FacetOption { id, label })
        .collect();
    Catalog {
        items,
        facets: vec![
            Facet { id: "case", label: "Cases", options: cases_offered, multiple: true },
            Facet { id: "trigger", label: "Triggers", options: triggers, multiple: true },
            Facet { id: "cue", label: "Cue words", options: cues, multiple: true },
        ],
    }
}

fn question(key: &str) -> Question<'static> {
    Question::of(key).expect("session keys come from the case items")
}

enum Phase {
    Answering {
        hint_shown: bool,
        /// The row picked with a case key, waiting for a gender key.
        row: Option<Case>,
        /// The arrow keys' cell.
        cursor: Option<Cell>,
    },
    /// The answer is in and its feedback is on screen.
    Feedback { picked: Cell, hinted: bool },
}

impl Phase {
    fn answering() -> Self {
        Phase::Answering { hint_shown: false, row: None, cursor: None }
    }
}

pub struct CasesDrill {
    setup: Setup,
    focus_handle: FocusHandle,
    session: Option<Session>,
    phase: Phase,
    error: Option<SharedString>,
}

impl CasesDrill {
    /// A drill drawing its sessions from the items that match `setup`.
    pub fn new(setup: Setup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let mut this = Self { setup, focus_handle, session: None, phase: Phase::answering(), error: None };
        this.start_session(cx);
        this
    }

    fn start_session(&mut self, cx: &mut Context<Self>) {
        let keys = self.setup.keys(&catalog());
        match Session::new(Drill::Cases, keys, cx.global::<Store>(), self.setup.length) {
            Ok(mut session) => {
                if let Some(key) = super::take_pinned(Drill::Cases, cx) {
                    session.put_first(&key);
                }
                self.session = Some(session);
                self.error = None;
            }
            Err(err) => {
                self.session = None;
                self.error = Some(format!("Couldn't load your progress: {err}").into());
            }
        }
        self.phase = Phase::answering();
        cx.notify();
    }

    fn current(&self) -> Option<Question<'static>> {
        self.session.as_ref()?.current().map(question)
    }

    /// Answers with `cell`, if it has a form.
    fn pick(&mut self, cell: Cell, cx: &mut Context<Self>) {
        let (&Phase::Answering { hint_shown, .. }, Some(question)) = (&self.phase, self.current()) else { return };
        if question.form_at(cell).is_none() {
            return;
        }
        self.phase = Phase::Feedback { picked: cell, hinted: hint_shown };
        cx.notify();
    }

    /// A letter key: a case picks the row, then a gender answers. `N` is Nominativ without a row
    /// and Neutrum with one.
    fn letter(&mut self, case: Option<Case>, gender: Option<Gender>, cx: &mut Context<Self>) {
        let Phase::Answering { row, cursor, .. } = &mut self.phase else { return };
        match (*row, case, gender) {
            (Some(picked), _, Some(gender)) => {
                self.pick(Cell { case: picked, gender }, cx);
                return;
            }
            (_, Some(case), _) => {
                *row = Some(case);
                *cursor = Some(Cell { case, gender: cursor.map_or(Gender::Masc, |cell| cell.gender) });
            }
            _ => return,
        }
        cx.notify();
    }

    fn let_go(&mut self, _: &LetGo, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { row, cursor, .. } = &mut self.phase {
            *row = None;
            *cursor = None;
            cx.notify();
        }
    }

    /// Moves the arrow keys' cursor by a row and a column, starting at the picked row.
    fn move_cursor(&mut self, rows: isize, columns: isize, cx: &mut Context<Self>) {
        let Phase::Answering { row, cursor, .. } = &mut self.phase else { return };
        let start = cursor.unwrap_or(Cell { case: row.unwrap_or(Case::Nom), gender: Gender::Masc });
        let step = |ix: usize, by: isize| (ix as isize + by).clamp(0, 3) as usize;
        let moved = if cursor.is_none() {
            start
        } else {
            Cell {
                case: Case::ALL[step(start.case as usize, rows)],
                gender: Gender::ALL[step(start.gender as usize, columns)],
            }
        };
        *cursor = Some(moved);
        *row = Some(moved.case);
        cx.notify();
    }

    fn pick_cursor(&mut self, _: &PickCursor, window: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Answering { cursor: Some(cell), .. } => self.pick(cell, cx),
            Phase::Answering { .. } => {}
            Phase::Feedback { .. } => self.on_continue(&Continue, window, cx),
        }
    }

    /// Records the answer on screen and shows the next item, or the summary.
    fn advance(&mut self, cx: &mut Context<Self>) {
        let Phase::Feedback { picked, hinted } = self.phase else { return };
        let (Some(question), Some(session)) = (self.current(), self.session.as_mut()) else { return };
        let answer = picked.id();
        let attempt =
            Attempt { correct: question.judge(picked).is_correct(), answer: &answer, hinted, ..Default::default() };
        if let Err(err) = session.finish_current(cx.global_mut::<Store>(), attempt) {
            self.error = Some(format!("Couldn't save your answer: {err}").into());
        }
        self.phase = Phase::answering();
        cx.notify();
    }

    fn on_continue(&mut self, _: &Continue, _: &mut Window, cx: &mut Context<Self>) {
        match self.phase {
            Phase::Feedback { .. } => self.advance(cx),
            Phase::Answering { .. } if self.current().is_none() => self.start_session(cx),
            Phase::Answering { .. } => {}
        }
    }

    fn on_new_session(&mut self, _: &NewSession, _: &mut Window, cx: &mut Context<Self>) {
        if self.current().is_none() {
            self.start_session(cx);
        }
    }

    fn reveal_hint(&mut self, _: &RevealHint, _: &mut Window, cx: &mut Context<Self>) {
        if let Phase::Answering { hint_shown, .. } = &mut self.phase {
            *hint_shown = true;
            cx.notify();
        }
    }

    /// The sentence, wrapping word by word, with the gap and its cue word.
    fn render_sentence(&self, question: &Question, cx: &App) -> Div {
        let theme = cx.theme();
        let (before, after) = question.sentence.split();
        let word = |word: &str| div().child(word.to_string());
        let filled = match self.phase {
            Phase::Feedback { .. } => Some(question.form()),
            Phase::Answering { .. } => None,
        };
        let slot = div()
            .min_w(rems(5.))
            .px_2()
            .border_b_2()
            .border_color(if filled.is_some() { theme.success } else { theme.border })
            .text_color(theme.success)
            .flex()
            .justify_center()
            // A blank slot keeps the line's height.
            .child(filled.unwrap_or_else(|| "\u{00a0}".to_string()));
        let gap = v_flex()
            .items_center()
            .child(slot)
            .child(div().text_sm().text_color(theme.muted_foreground).child(format!("({})", question.cue)));
        h_flex()
            .flex_wrap()
            .items_start()
            .gap_x_2()
            .gap_y_1()
            .text_2xl()
            .font_weight(FontWeight::MEDIUM)
            .children(before.split_whitespace().map(word))
            .child(gap)
            .children(after.split_whitespace().map(word))
    }

    fn render_prompt(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let hint = match self.phase {
            Phase::Answering { hint_shown, .. } => {
                let reveal = cx.listener(|this, _, window, cx| this.reveal_hint(&RevealHint, window, cx));
                Some(kit::hint(hint_shown, question.hint(), reveal, cx))
            }
            Phase::Feedback { .. } => None,
        };
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .justify_between()
                    .child(self.render_sentence(question, cx))
                    .child(Tag::secondary().small().flex_none().child(question.sentence.level.as_str())),
            )
            .child(h_flex().min_h_8().children(hint))
    }

    /// The 4×4 grid: a header row of genders, then a row per case.
    fn render_grid(&self, question: &Question, cx: &mut Context<Self>) -> Div {
        let muted = cx.theme().muted_foreground;
        let (row, cursor) = match self.phase {
            Phase::Answering { row, cursor, .. } => (row, cursor),
            Phase::Feedback { .. } => (None, None),
        };
        let label_width = rems(8.);
        // A row is picked: the gender keys are live.
        let header = h_flex().gap_2().child(div().w(label_width).flex_none()).children(Gender::ALL.map(|gender| {
            h_flex()
                .flex_1()
                .justify_center()
                .gap_1p5()
                .text_sm()
                .text_color(muted)
                .child(gender.label())
                .child(kit::kbd(gender_key(gender)))
        }));
        let rows = Case::ALL.map(|case| {
            let picked_row = row == Some(case);
            let label = h_flex()
                .w(label_width)
                .flex_none()
                .gap_1p5()
                .text_sm()
                .when(picked_row, |label| label.font_weight(FontWeight::SEMIBOLD))
                .text_color(if picked_row { cx.theme().foreground } else { muted })
                .child(case.label())
                .child(kit::kbd(case_key(case)));
            h_flex()
                .gap_2()
                .rounded(cx.theme().radius)
                .when(picked_row, |row| row.bg(cx.theme().muted))
                .child(label)
                .children(Gender::ALL.map(|gender| self.render_cell(question, Cell { case, gender }, cursor, cx)))
        });
        v_flex().gap_2().child(header).children(rows)
    }

    fn render_cell(&self, question: &Question, cell: Cell, cursor: Option<Cell>, cx: &mut Context<Self>) -> Div {
        let id = SharedString::from(format!("cell-{}", cell.id()));
        let Some(form) = question.form_at(cell) else {
            // No form here (ein in the plural): nothing to pick.
            return div()
                .flex_1()
                .h_10()
                .flex()
                .items_center()
                .justify_center()
                .text_color(cx.theme().muted_foreground)
                .child("–");
        };
        let button = Button::new(id)
            .tab_stop(false)
            .w_full()
            .label(form)
            .on_click(cx.listener(move |this, _, _, cx| this.pick(cell, cx)));
        let mut dimmed = false;
        let button = match self.phase {
            Phase::Answering { .. } => button.outline().selected(cursor == Some(cell)),
            Phase::Feedback { picked, .. } => {
                let expected = question.expected();
                match (cell == expected, cell == picked) {
                    (true, _) => button.success().selected(true),
                    (false, true) => match question.judge(picked) {
                        Judgement::Slip { .. } => button.warning().selected(true),
                        _ => button.danger().selected(true),
                    },
                    // The right row and column stay, so the chain reads off the grid.
                    (false, false) => {
                        dimmed = cell.case != expected.case && cell.gender != expected.gender;
                        button.outline()
                    }
                }
            }
        };
        div().flex_1().when(dimmed, |cell| cell.opacity(0.4)).child(button)
    }

    fn render_feedback(&self, question: &Question<'static>, picked: Cell, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme();
        let verdict = match question.judge(picked) {
            Judgement::Correct => kit::verdict(&Outcome::Correct, cx),
            Judgement::Slip { .. } => v_flex().child(crate::ui::kit::judgement(
                IconName::CircleAlert,
                theme.warning,
                "Right word, wrong reason",
            )),
            Judgement::Wrong { .. } => kit::verdict(&Outcome::Wrong, cx),
        };
        let diagnosis = v_flex().gap_1().children(question.diagnosis(picked).into_iter().map(|line| div().child(line)));

        let mut details = kit::details(cx).child(
            v_flex()
                .gap_0p5()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(question.filled()))
                .child(div().text_sm().text_color(theme.muted_foreground).child(question.sentence.en.clone())),
        );
        for (label, value) in question.chain() {
            details = details.child(kit::detail(label, div().child(value), cx));
        }
        if let Some((sentence, why)) = question.compare() {
            let value = v_flex()
                .child(div().italic().child(sentence))
                .child(div().text_sm().text_color(theme.muted_foreground).child(why));
            details = details.child(kit::detail("Compare", value, cx));
        }

        let next = cx.listener(|this, _, _, cx| this.advance(cx));
        v_flex()
            .gap_4()
            .child(v_flex().gap_2().child(verdict).child(diagnosis))
            .child(details)
            .child(kit::actions(next, None::<fn(&ClickEvent, &mut Window, &mut App)>))
    }

    fn render_item(&self, session: &Session, question: &Question<'static>, cx: &mut Context<Self>) -> Div {
        v_flex()
            .gap_6()
            .child(kit::header("cases", session, cx))
            .child(self.render_prompt(question, cx))
            .child(self.render_grid(question, cx))
            .children(match self.phase {
                Phase::Feedback { picked, .. } => Some(self.render_feedback(question, picked, cx)),
                Phase::Answering { .. } => None,
            })
    }

    fn render_summary(&self, session: &Session, cx: &mut Context<Self>) -> Div {
        let review = session
            .missed()
            .iter()
            .map(|key| {
                let question = question(key);
                (question.filled(), question.chain()[0].1.clone())
            })
            .collect();
        let new_session = cx.listener(|this, _, _, cx| this.start_session(cx));
        kit::summary(Drill::Cases, session, review, new_session, cx)
    }
}

impl Render for CasesDrill {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match (self.session.as_ref(), self.current()) {
            (Some(session), Some(question)) => self.render_item(session, &question, cx),
            (Some(session), None) => self.render_summary(session, cx),
            (None, _) => div(),
        };

        div()
            .size_full()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &KeyN, _, cx| this.letter(Some(Case::Nom), Some(Gender::Neut), cx)))
            .on_action(cx.listener(|this, _: &KeyA, _, cx| this.letter(Some(Case::Akk), None, cx)))
            .on_action(cx.listener(|this, _: &KeyD, _, cx| this.letter(Some(Case::Dat), None, cx)))
            .on_action(cx.listener(|this, _: &KeyG, _, cx| this.letter(Some(Case::Gen), None, cx)))
            .on_action(cx.listener(|this, _: &KeyM, _, cx| this.letter(None, Some(Gender::Masc), cx)))
            .on_action(cx.listener(|this, _: &KeyF, _, cx| this.letter(None, Some(Gender::Fem), cx)))
            .on_action(cx.listener(|this, _: &KeyP, _, cx| this.letter(None, Some(Gender::Plural), cx)))
            .on_action(cx.listener(Self::let_go))
            .on_action(cx.listener(|this, _: &CursorUp, _, cx| this.move_cursor(-1, 0, cx)))
            .on_action(cx.listener(|this, _: &CursorDown, _, cx| this.move_cursor(1, 0, cx)))
            .on_action(cx.listener(|this, _: &CursorLeft, _, cx| this.move_cursor(0, -1, cx)))
            .on_action(cx.listener(|this, _: &CursorRight, _, cx| this.move_cursor(0, 1, cx)))
            .on_action(cx.listener(Self::pick_cursor))
            .on_action(cx.listener(Self::reveal_hint))
            .on_action(cx.listener(Self::on_continue))
            .on_action(cx.listener(Self::on_new_session))
            // Clicking empty space would otherwise drop focus and with it the shortcuts.
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_handle.focus(window, cx)))
            .child(kit::frame("cases", self.error.clone(), body))
    }
}
