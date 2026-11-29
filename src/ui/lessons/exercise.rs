//! State of one run through a lesson's exercises: which items are in it, what
//! was answered, and the score. Rendering lives in [`super::lesson`].
//!
//! Every item gets one checked attempt, and only that attempt counts. Typed
//! answers judged wrong can be overridden with "I was right". A pair in a
//! `Zuordnen` group counts as correct when it was matched without a wrong guess.

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::content::lessons::{ExerciseGroup, ExerciseKind, Item, Lesson};
use crate::practice::{check::Verdict, lesson::check_typed};

/// What happened to one item so far.
pub enum Answer {
    Open,
    Typed {
        verdict: Verdict,
        revealed: bool,
        overridden: bool,
    },
    /// An option of a [`Item::Choice`], or `0` = richtig / `1` = falsch for an [`Item::TrueFalse`].
    Picked {
        option: usize,
        revealed: bool,
    },
    /// A [`Item::Pair`] was matched; `missed` if a wrong guess came first.
    Matched {
        missed: bool,
    },
}

pub struct RunItem {
    pub item: &'static Item,
    /// Text input of a [`Item::Typed`].
    pub input: Option<Entity<InputState>>,
    pub answer: Answer,
}

impl RunItem {
    pub fn is_answered(&self) -> bool {
        !matches!(self.answer, Answer::Open)
    }

    pub fn is_correct(&self) -> bool {
        match (&self.answer, self.item) {
            (Answer::Open, _) => false,
            (Answer::Typed { verdict, overridden, .. }, _) => verdict.is_correct() || *overridden,
            (Answer::Picked { option, .. }, Item::Choice { correct, .. }) => option == correct,
            (Answer::Picked { option, .. }, Item::TrueFalse { answer, .. }) => (*option == 0) == *answer,
            (Answer::Picked { .. }, _) => false,
            (Answer::Matched { missed }, _) => !missed,
        }
    }
}

/// The click-left-then-right board of a `Zuordnen` group.
pub struct Matching {
    /// Item indices in the order the right-hand sides are shown.
    pub right_order: Vec<usize>,
    /// The left item waiting for its match.
    pub selected: Option<usize>,
    /// The last wrong guess as `(left, right)` item indices, shown until the next click.
    pub wrong: Option<(usize, usize)>,
    missed: Vec<bool>,
}

pub struct RunGroup {
    pub group: &'static ExerciseGroup,
    pub items: Vec<RunItem>,
    pub matching: Option<Matching>,
}

impl RunGroup {
    pub fn is_complete(&self) -> bool {
        self.items.iter().all(RunItem::is_answered)
    }

    pub fn correct(&self) -> usize {
        self.items.iter().filter(|item| item.is_correct()).count()
    }
}

pub struct Run {
    /// `false` for a practice round of missed items, which isn't recorded.
    pub scored: bool,
    pub groups: Vec<RunGroup>,
    pub current: usize,
    _subscriptions: Vec<Subscription>,
}

impl Run {
    /// A scored run through every exercise of the lesson.
    pub fn full<V: 'static>(lesson: &'static Lesson, window: &mut Window, cx: &mut Context<V>) -> Self {
        let groups = lesson.exercises.iter().map(|group| (group, group.items.iter().collect())).collect();
        Self::new(true, groups, window, cx)
    }

    /// A practice round of the items missed in `self`. A `Zuordnen` group with a
    /// miss comes back whole, since matching needs the other pairs.
    pub fn missed<V: 'static>(&self, window: &mut Window, cx: &mut Context<V>) -> Self {
        let groups = self
            .groups
            .iter()
            .filter_map(|run_group| {
                let items: Vec<_> = if run_group.matching.is_some() {
                    if run_group.correct() == run_group.items.len() {
                        return None;
                    }
                    run_group.items.iter().map(|item| item.item).collect()
                } else {
                    run_group.items.iter().filter(|item| !item.is_correct()).map(|item| item.item).collect()
                };
                (!items.is_empty()).then_some((run_group.group, items))
            })
            .collect();
        Self::new(false, groups, window, cx)
    }

    fn new<V: 'static>(
        scored: bool,
        groups: Vec<(&'static ExerciseGroup, Vec<&'static Item>)>,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let groups = groups
            .into_iter()
            .map(|(group, items)| {
                let matching = (group.kind == ExerciseKind::Zuordnen).then(|| {
                    let mut right_order: Vec<usize> = (0..items.len()).collect();
                    fastrand::shuffle(&mut right_order);
                    Matching { right_order, selected: None, wrong: None, missed: vec![false; items.len()] }
                });
                let items = items
                    .into_iter()
                    .map(|item| {
                        let input = matches!(item, Item::Typed { .. }).then(|| {
                            let placeholder = if group.kind == ExerciseKind::Luecke && gap_count(item) > 1 {
                                "Answers, separated by commas"
                            } else {
                                "Your answer"
                            };
                            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
                        });
                        RunItem { item, input, answer: Answer::Open }
                    })
                    .collect();
                RunGroup { group, items, matching }
            })
            .collect();
        Self { scored, groups, current: 0, _subscriptions: Vec::new() }
    }

    /// Every text input with its `(group, item)` position.
    pub fn inputs(&self) -> impl Iterator<Item = (usize, usize, &Entity<InputState>)> {
        self.groups.iter().enumerate().flat_map(|(g, group)| {
            group.items.iter().enumerate().filter_map(move |(i, item)| item.input.as_ref().map(|input| (g, i, input)))
        })
    }

    /// Keeps a subscription to one of the run's inputs alive as long as the run.
    pub fn keep(&mut self, subscription: Subscription) {
        self._subscriptions.push(subscription);
    }

    pub fn group(&self) -> &RunGroup {
        &self.groups[self.current]
    }

    pub fn is_last_group(&self) -> bool {
        self.current + 1 == self.groups.len()
    }

    pub fn total(&self) -> usize {
        self.groups.iter().map(|group| group.items.len()).sum()
    }

    pub fn correct(&self) -> usize {
        self.groups.iter().map(RunGroup::correct).sum()
    }

    /// Checks the typed answer of item `i` of group `g`; returns whether it was checked.
    pub fn check_typed(&mut self, g: usize, i: usize, cx: &App) -> bool {
        let kind = self.groups[g].group.kind;
        let item = &mut self.groups[g].items[i];
        let (Answer::Open, Item::Typed { accepted, .. }, Some(input)) = (&item.answer, item.item, &item.input) else {
            return false;
        };
        let text = input.read(cx).value();
        if text.trim().is_empty() {
            return false;
        }
        let verdict = check_typed(kind, &text, accepted);
        item.answer = Answer::Typed { verdict, revealed: false, overridden: false };
        true
    }

    pub fn pick(&mut self, g: usize, i: usize, option: usize) {
        let item = &mut self.groups[g].items[i];
        if !item.is_answered() {
            item.answer = Answer::Picked { option, revealed: false };
        }
    }

    pub fn reveal(&mut self, g: usize, i: usize) {
        match &mut self.groups[g].items[i].answer {
            Answer::Typed { revealed, .. } | Answer::Picked { revealed, .. } => *revealed = true,
            _ => {}
        }
    }

    pub fn override_correct(&mut self, g: usize, i: usize) {
        if let Answer::Typed { overridden, .. } = &mut self.groups[g].items[i].answer {
            *overridden = true;
        }
    }

    pub fn select_left(&mut self, g: usize, i: usize) {
        if let Some(matching) = &mut self.groups[g].matching {
            matching.wrong = None;
            matching.selected = (matching.selected != Some(i)).then_some(i);
        }
    }

    /// Matches the selected left item with the right-hand side of item `right`.
    pub fn select_right(&mut self, g: usize, right: usize) {
        let group = &mut self.groups[g];
        let Some(matching) = &mut group.matching else { return };
        let Some(left) = matching.selected.take() else { return };
        if same_right(group.items[left].item, group.items[right].item) {
            matching.wrong = None;
            group.items[left].answer = Answer::Matched { missed: matching.missed[left] };
            // Two pairs with the same right-hand side are interchangeable.
            if left != right
                && let Some(slot) = matching.right_order.iter().position(|&index| index == left)
                && let Some(other) = matching.right_order.iter().position(|&index| index == right)
            {
                matching.right_order.swap(slot, other);
            }
        } else {
            matching.missed[left] = true;
            matching.wrong = Some((left, right));
        }
    }
}

fn same_right(a: &Item, b: &Item) -> bool {
    matches!((a, b), (Item::Pair { right: a, .. }, Item::Pair { right: b, .. }) if a == b)
}

fn gap_count(item: &Item) -> usize {
    match item {
        Item::Typed { prompt, .. } => prompt.matches("___").count(),
        _ => 0,
    }
}
