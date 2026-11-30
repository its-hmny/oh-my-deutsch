//! Building blocks shared by the Progress tabs: figures, sections, and the charts.

use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    chart::{AreaChart, BarChart, LineChart},
    h_flex,
    plot::shape::BarAlignment,
    progress::Progress,
    table::{Table, TableBody, TableCell, TableHead, TableHeader, TableRow},
    v_flex,
};
use gpui_kit::*;

use crate::stats::{Bucket, Category, Tally};

/// Height of one horizontal bar's row.
const BAR_ROW: f32 = 1.75;
/// Height of a time chart.
const TIME_CHART: f32 = 11.;

/// `"87%"`, or `"–"` without answers.
pub fn percent(tally: Tally) -> String {
    tally.percent().map_or_else(|| "–".to_string(), |percent| format!("{percent:.0}%"))
}

/// A row of headline numbers, each with a label above it.
pub fn figures(items: impl IntoIterator<Item = (&'static str, String)>, cx: &App) -> Div {
    h_flex().flex_wrap().gap_x_12().gap_y_4().children(items.into_iter().map(|(label, value)| {
        v_flex()
            .gap_1()
            .child(div().text_sm().text_color(cx.theme().muted_foreground).child(label))
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).child(value))
    }))
}

/// A titled block of a tab, with an optional one-line description.
pub fn section(title: &'static str, description: Option<String>, content: impl IntoElement, cx: &App) -> Div {
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .children(description.map(|text| div().text_sm().text_color(cx.theme().muted_foreground).child(text))),
        )
        .child(content)
}

/// Two sections side by side, sharing the width.
pub fn columns(left: impl IntoElement, right: impl IntoElement) -> Div {
    h_flex()
        .gap_8()
        .items_start()
        .child(div().flex_1().min_w_0().child(left))
        .child(div().flex_1().min_w_0().child(right))
}

/// Muted text standing in for a block with nothing to show.
pub fn empty(text: impl Into<SharedString>, cx: &App) -> Div {
    div().py_2().text_sm().text_color(cx.theme().muted_foreground).child(text.into())
}

/// The error a tab shows when the store can't be read.
pub fn error(err: impl std::fmt::Display, cx: &App) -> Div {
    div().text_sm().text_color(cx.theme().danger).child(format!("Couldn't load progress: {err}"))
}

/// Horizontal accuracy bars, one per category. Categories with too few
/// answers are drawn muted and say so, rather than being hidden.
pub fn accuracy_bars(id: &'static str, categories: &[Category], cx: &App) -> AnyElement {
    if categories.iter().all(|category| category.tally.answers == 0) {
        return empty("No answers in this period.", cx).into_any_element();
    }
    let (color, foreground, muted) = (cx.theme().chart_1, cx.theme().foreground, cx.theme().muted_foreground);
    let data: Vec<(SharedString, Tally)> =
        categories.iter().map(|category| (category.label.clone().into(), category.tally)).collect();
    let rows = data.len() as f32;
    let chart = BarChart::new(data)
        .id(id)
        .alignment(BarAlignment::Left)
        .band(|(label, _)| label.clone())
        // A bar's length would overstate a percentage from a handful of answers.
        .value(|(_, tally)| if tally.is_reliable() { f64::from(tally.percent().unwrap_or(0.)) } else { 0. })
        .label(|(_, tally)| if tally.is_reliable() { percent(*tally) } else { "too few answers".to_string() })
        .label_color(move |(_, tally)| if tally.is_reliable() { foreground } else { muted })
        .fill(move |_, _, _, _| color)
        .grid(false)
        .appear(false)
        .max_band_width(px(18.))
        .tooltip_value(|(_, tally), _| {
            format!("{} · {} of {} right", percent(*tally), tally.correct, tally.answers).into()
        });
    div().w_full().h(rems(BAR_ROW * rows + 0.5)).child(chart).into_any_element()
}

/// Horizontal count bars, e.g. items per Leitner box.
pub fn count_bars(id: &'static str, data: Vec<(SharedString, u32)>, cx: &App) -> Div {
    let color = cx.theme().chart_1;
    let rows = data.len() as f32;
    let chart = BarChart::new(data)
        .id(id)
        .alignment(BarAlignment::Left)
        .band(|(label, _)| label.clone())
        .value(|(_, count)| f64::from(*count))
        .label(|(_, count)| count.to_string())
        .fill(move |_, _, _, _| color)
        .grid(false)
        .appear(false)
        .max_band_width(px(18.))
        .tooltip_value(|(_, count), _| count.to_string().into());
    div().w_full().h(rems(BAR_ROW * rows + 0.5)).child(chart)
}

/// Vertical bars over time, one per bucket.
pub fn time_bars(id: &'static str, data: Vec<(Bucket, f32)>, format: fn(f32) -> String, cx: &App) -> Div {
    let color = cx.theme().chart_1;
    let labels = data.len().min(6);
    let data: Vec<(SharedString, SharedString, f32)> =
        data.into_iter().map(|(bucket, value)| (bucket.label.into(), bucket.title.into(), value)).collect();
    let chart = BarChart::new(data)
        .id(id)
        .band(|(label, _, _)| label.clone())
        .value(|(_, _, value)| f64::from(*value))
        .band_tick_count(labels)
        .grid(false)
        .appear(false)
        .fill(move |_, _, _, _| color)
        .tooltip_title(|(_, title, _)| title.clone())
        .tooltip_value(move |(_, _, value), _| format(*value).into());
    div().w_full().h(rems(TIME_CHART)).child(chart)
}

/// First-try accuracy over time; buckets without answers are left out.
pub fn accuracy_line(id: &'static str, data: Vec<(Bucket, Tally)>, cx: &App) -> AnyElement {
    let data: Vec<(SharedString, SharedString, Tally)> = data
        .into_iter()
        .filter(|(_, tally)| tally.answers > 0)
        .map(|(bucket, tally)| (bucket.label.into(), bucket.title.into(), tally))
        .collect();
    if data.len() < 2 {
        return empty("Practise on at least two days to see a trend.", cx).into_any_element();
    }
    let labels = data.len().min(6);
    let chart = LineChart::new(data)
        .id(id)
        .x(|(label, _, _)| label.clone())
        .y(|(_, _, tally)| f64::from(tally.percent().unwrap_or(0.)))
        .y_domain(0., 100.)
        .y_padding(0., 0.)
        .appear(false)
        .y_axis(true)
        .y_tick_count(3)
        .y_tick_format(|value| format!("{value:.0}%"))
        .x_tick_count(labels)
        .linear()
        .dot()
        .stroke(cx.theme().chart_1)
        .tooltip_title(|(_, title, _)| title.clone())
        .tooltip_value(|(_, _, tally), _| format!("{} of {} right", tally.correct, tally.answers).into());
    div().w_full().h(rems(TIME_CHART)).child(chart).into_any_element()
}

/// An area over time, e.g. mastered items.
pub fn count_area(id: &'static str, data: Vec<(Bucket, u32)>, cx: &App) -> Div {
    let color = cx.theme().chart_1;
    let labels = data.len().min(6);
    let data: Vec<(SharedString, SharedString, u32)> =
        data.into_iter().map(|(bucket, count)| (bucket.label.into(), bucket.title.into(), count)).collect();
    let chart = AreaChart::new(data)
        .id(id)
        .x(|(label, _, _)| label.clone())
        .y(|(_, _, count)| f64::from(*count))
        // Not stepped: a step would draw today's count with no width at the trailing edge.
        .linear()
        .y_padding(0., 0.)
        .appear(false)
        .stroke(color)
        .fill(color.opacity(0.2))
        .y_axis(true)
        .y_tick_count(3)
        .x_tick_count(labels)
        .tooltip_title(|(_, title, _)| title.clone())
        .tooltip_value(|(_, _, count), _, _| format!("{count} mastered").into());
    div().w_full().h(rems(TIME_CHART)).child(chart)
}

/// A labelled progress bar with its numbers on the trailing edge.
pub fn progress_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    value: f32,
    numbers: String,
    cx: &App,
) -> Div {
    h_flex()
        .gap_4()
        .child(div().w(rems(10.)).flex_none().text_sm().child(label.into()))
        .child(div().flex_1().min_w_0().child(Progress::new(id).small().value(value)))
        .child(
            div()
                .w(rems(13.))
                .flex_none()
                .text_sm()
                .text_right()
                .text_color(cx.theme().muted_foreground)
                .child(numbers),
        )
}

/// A column of [`table`]: its heading, a fixed width in rems (or a share of
/// the rest), and whether it holds numbers (right-aligned).
pub struct Column {
    pub title: &'static str,
    pub width: Option<f32>,
    pub numeric: bool,
}

impl Column {
    pub fn text(title: &'static str) -> Self {
        Self { title, width: None, numeric: false }
    }

    pub fn number(title: &'static str) -> Self {
        Self { title, width: Some(5.), numeric: true }
    }
}

/// A small read-only table; each row holds one string per column.
pub fn table(id: impl Into<SharedString>, columns: &[Column], rows: Vec<Vec<String>>, cx: &App) -> AnyElement {
    let id = id.into();
    let body_is_empty = rows.is_empty();
    let head = TableRow::new().children(columns.iter().map(|column| {
        let head = TableHead::new().child(column.title);
        let head = if column.numeric { head.text_right() } else { head };
        match column.width {
            Some(width) => head.w(rems(width)).flex_none(),
            None => head,
        }
    }));
    let body = TableBody::new().children(rows.into_iter().enumerate().map(|(ix, row)| {
        TableRow::new().id(ElementId::NamedInteger(id.clone(), ix as u64)).children(columns.iter().zip(row).map(
            |(column, value)| {
                let cell = if column.numeric {
                    TableCell::new().text_right().child(value)
                } else {
                    TableCell::new().min_w_0().child(div().min_w_0().truncate().child(value))
                };
                match column.width {
                    Some(width) => cell.w(rems(width)).flex_none(),
                    None => cell,
                }
            },
        ))
    }));
    if body_is_empty {
        return empty("Nothing in this period.", cx).into_any_element();
    }
    Table::new().small().child(TableHeader::new().child(head)).child(body).into_any_element()
}
