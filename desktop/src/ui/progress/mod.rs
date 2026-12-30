//! Progress section: an overview, lessons, and one tab per drill, over a
//! chosen time range. It only shows information; practice happens in Drills
//! and Lessons. See `docs/design/stats.md`.
//!
//! The numbers come from [`crate::stats`]. The open tab's report is cached
//! until the tab, the range, the day or the store changes, so hovering a chart
//! (which redraws the window) doesn't query the database every frame.

mod drill;
mod lessons;
mod overview;
mod widgets;

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, h_flex,
    scroll::ScrollableElement as _,
    tab::{Tab as TabItem, TabBar},
    v_flex,
};
use gpui_kit::*;

use crate::practice::Drill;
use crate::stats::{self, Range};
use crate::store::{self, Store};

/// A tab of the Progress section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Overview,
    Drill(Drill),
    Lessons,
}

impl Tab {
    const ALL: [Tab; 9] = [
        Tab::Overview,
        Tab::Lessons,
        Tab::Drill(Drill::Articles),
        Tab::Drill(Drill::Cases),
        Tab::Drill(Drill::PrefixVerbs),
        Tab::Drill(Drill::IrregularVerbs),
        Tab::Drill(Drill::VocabularyEnDe),
        Tab::Drill(Drill::VocabularyDeEn),
        Tab::Drill(Drill::LessonReview),
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Drill(drill) => drill_label(drill),
            Tab::Lessons => "Lessons",
        }
    }

    /// Keys the tab's scroll position.
    fn id(self) -> &'static str {
        match self {
            Tab::Overview => "progress-overview",
            Tab::Drill(Drill::Articles) => "progress-articles",
            Tab::Drill(Drill::PrefixVerbs) => "progress-prefix-verbs",
            Tab::Drill(Drill::IrregularVerbs) => "progress-irregular-verbs",
            Tab::Drill(Drill::VocabularyEnDe) => "progress-vocabulary-en-de",
            Tab::Drill(Drill::VocabularyDeEn) => "progress-vocabulary-de-en",
            Tab::Drill(Drill::LessonReview) => "progress-lesson-review",
            Tab::Drill(Drill::Cases) => "progress-cases",
            Tab::Lessons => "progress-lessons",
        }
    }

    /// The chart color for the tab's subject. The Overview's vocabulary bars reuse each drill's color, so
    /// a drill keeps one color across tabs.
    fn color(self, cx: &App) -> Hsla {
        let theme = cx.theme();
        match self {
            Tab::Overview => theme.chart_1,
            // The vocabulary drills' words and the review's items come from the lessons, and the
            // theme has five chart colors.
            Tab::Lessons | Tab::Drill(Drill::VocabularyEnDe | Drill::VocabularyDeEn | Drill::LessonReview) => {
                theme.chart_2
            }
            // Cases decline the articles, so they share the Articles drill's color.
            Tab::Drill(Drill::Articles | Drill::Cases) => theme.chart_3,
            Tab::Drill(Drill::PrefixVerbs) => theme.chart_4,
            Tab::Drill(Drill::IrregularVerbs) => theme.chart_5,
        }
    }
}

fn drill_label(drill: Drill) -> &'static str {
    match drill {
        Drill::Articles => "Articles",
        Drill::PrefixVerbs => "Prefix verbs",
        Drill::IrregularVerbs => "Irregular verbs",
        Drill::VocabularyEnDe => "Vocab EN → DE",
        Drill::VocabularyDeEn => "Vocab DE → EN",
        Drill::LessonReview => "Lesson review",
        Drill::Cases => "Cases",
    }
}

enum Report {
    Overview(stats::Overview),
    Drill(stats::drill::DrillReport),
    Lessons(stats::lessons::LessonsReport),
}

/// What a cached report was computed for: tab, range, store revision, day.
type CacheKey = (Tab, Range, u64, i64);

pub struct ProgressPane {
    tab: Tab,
    range: Range,
    cache: Option<(CacheKey, store::Result<Report>)>,
}

impl ProgressPane {
    pub fn new(_: &mut Window, _: &mut Context<Self>) -> Self {
        Self { tab: Tab::Overview, range: Range::default(), cache: None }
    }

    /// Opens a tab, for `helpers/screenshots`.
    #[cfg(feature = "screenshots")]
    pub fn show(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    fn report(&mut self, store: &Store) -> &store::Result<Report> {
        let today = store.today().unwrap_or_default();
        let key = (self.tab, self.range, store.revision(), today);
        if self.cache.as_ref().is_none_or(|(cached, _)| *cached != key) {
            let report = match self.tab {
                Tab::Overview => stats::overview(store, self.range).map(Report::Overview),
                Tab::Drill(drill) => stats::drill::report(store, drill, self.range).map(Report::Drill),
                Tab::Lessons => stats::lessons::report(store, self.range).map(Report::Lessons),
            };
            self.cache = Some((key, report));
        }
        &self.cache.as_ref().expect("filled above").1
    }

    /// The section tabs, and the range selector shown next to the title.
    fn render_tabs(&self, cx: &mut Context<Self>) -> (TabBar, TabBar) {
        let tab_ix = Tab::ALL.iter().position(|tab| *tab == self.tab).unwrap_or_default();
        let range_ix = Range::ALL.iter().position(|range| *range == self.range).unwrap_or_default();
        let ranges = TabBar::new("progress-range")
            .segmented()
            .small()
            .selected_index(range_ix)
            .children(Range::ALL.map(|range| TabItem::new().label(range.label())))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.range = Range::ALL[*ix];
                cx.notify();
            }));
        let tabs = TabBar::new("progress-tabs")
            .underline()
            .selected_index(tab_ix)
            .children(Tab::ALL.map(|tab| TabItem::new().label(tab.label())))
            .on_click(cx.listener(|this, ix: &usize, _, cx| {
                this.tab = Tab::ALL[*ix];
                cx.notify();
            }));
        (tabs, ranges)
    }
}

impl Render for ProgressPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (tabs, ranges) = self.render_tabs(cx);
        let tab = self.tab;
        let body = match self.report(cx.global::<Store>()) {
            Ok(Report::Overview(report)) => overview::render(report, tab.color(cx), cx),
            Ok(Report::Drill(report)) => drill::render(report, tab.color(cx), cx),
            Ok(Report::Lessons(report)) => lessons::render(report, tab.color(cx), cx),
            Err(err) => widgets::error(err, cx),
        };

        v_flex()
            .size_full()
            .child(
                v_flex()
                    .px_8()
                    .pt_8()
                    .gap_4()
                    .child(
                        h_flex()
                            .flex_wrap()
                            .items_end()
                            .justify_between()
                            .gap_4()
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Progress"))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child("How your German is coming along."),
                                    ),
                            )
                            .child(ranges),
                    )
                    .child(tabs),
            )
            .child(div().flex_1().min_h_0().overflow_y_scrollbar().id(tab.id()).child(div().px_8().py_6().child(body)))
    }
}
