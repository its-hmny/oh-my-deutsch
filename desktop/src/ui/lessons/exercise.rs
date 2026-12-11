//! A run through a lesson's exercises with the text inputs of its typed items.
//! The run itself (answers, matching, score) is [`practice::lesson::Run`];
//! rendering lives in [`super::lesson`].

use std::ops::{Deref, DerefMut};

use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::content::lessons::{ExerciseKind, Item, Lesson};
use crate::practice::{self, lesson::gap_count};

pub use practice::lesson::{Answer, RunGroup, RunItem};

/// A [`practice::lesson::Run`] (reached through `Deref`) plus one text input per typed item.
pub struct Run {
    run: practice::lesson::Run<'static>,
    /// `inputs[g][i]` is the input of item `i` of group `g`, if it's typed.
    inputs: Vec<Vec<Option<Entity<InputState>>>>,
    _subscriptions: Vec<Subscription>,
}

impl Deref for Run {
    type Target = practice::lesson::Run<'static>;

    fn deref(&self) -> &Self::Target {
        &self.run
    }
}

impl DerefMut for Run {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.run
    }
}

impl Run {
    /// A scored run through every exercise of the lesson.
    pub fn full<V: 'static>(lesson: &'static Lesson, window: &mut Window, cx: &mut Context<V>) -> Self {
        Self::new(practice::lesson::Run::full(lesson), window, cx)
    }

    /// A practice round of the items missed in `self`.
    pub fn missed<V: 'static>(&self, window: &mut Window, cx: &mut Context<V>) -> Self {
        Self::new(self.run.missed(), window, cx)
    }

    fn new<V: 'static>(run: practice::lesson::Run<'static>, window: &mut Window, cx: &mut Context<V>) -> Self {
        let inputs = run
            .groups
            .iter()
            .map(|group| {
                group
                    .items
                    .iter()
                    .map(|item| {
                        matches!(item.item, Item::Typed { .. }).then(|| {
                            let placeholder = if group.group.kind == ExerciseKind::Luecke && gap_count(item.item) > 1 {
                                "Answers, separated by commas"
                            } else {
                                "Your answer"
                            };
                            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
                        })
                    })
                    .collect()
            })
            .collect();
        Self { run, inputs, _subscriptions: Vec::new() }
    }

    /// The text input of item `i` of group `g`, if it's typed.
    pub fn input(&self, g: usize, i: usize) -> Option<&Entity<InputState>> {
        self.inputs[g][i].as_ref()
    }

    /// Every text input with its `(group, item)` position.
    pub fn inputs(&self) -> impl Iterator<Item = (usize, usize, &Entity<InputState>)> {
        self.inputs.iter().enumerate().flat_map(|(g, group)| {
            group.iter().enumerate().filter_map(move |(i, input)| input.as_ref().map(|input| (g, i, input)))
        })
    }

    /// Keeps a subscription to one of the run's inputs alive as long as the run.
    pub fn keep(&mut self, subscription: Subscription) {
        self._subscriptions.push(subscription);
    }

    /// Checks what's typed in item `i` of group `g`; returns whether it was checked.
    pub fn check_typed(&mut self, g: usize, i: usize, cx: &App) -> bool {
        let Some(input) = self.input(g, i) else { return false };
        let text = input.read(cx).value();
        self.run.check_typed(g, i, &text)
    }
}
