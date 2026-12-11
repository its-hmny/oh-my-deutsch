use super::*;

/// 2026-11-30, a Monday.
const TODAY: i64 = 20_787;

#[test]
fn calendar() {
    assert_eq!(civil(0), (1970, 1, 1));
    assert_eq!(civil(TODAY), (2026, 11, 30));
    assert_eq!(civil(TODAY + 1), (2026, 12, 1));
    assert_eq!(weekday(TODAY), "Mon");
    assert_eq!(day_label(TODAY), "Nov 30");
    assert_eq!(date_label(TODAY + 3), "December 3, 2026");
    assert_eq!(days_ago(TODAY, TODAY - 1), "yesterday");
    assert_eq!(days_ago(TODAY, TODAY - 34), "34 days ago");
}

#[test]
fn day_buckets() {
    let period = Period::new(Range::Week, TODAY, None);
    let buckets = period.buckets();
    assert_eq!(buckets.len(), 7);
    assert_eq!(buckets[6], Bucket { label: "Nov 30".into(), title: "Mon, Nov 30".into() });
    assert_eq!(period.bucket_of(TODAY), Some(6));
    assert_eq!(period.bucket_of(TODAY - 6), Some(0));
    assert_eq!(period.bucket_of(TODAY - 7), None);
}

#[test]
fn week_buckets_end_today() {
    let period = Period::new(Range::Quarter, TODAY, None);
    let buckets = period.buckets();
    assert_eq!(buckets.len(), 13);
    assert_eq!(buckets[12].title, "Nov 24 – Nov 30");
    assert_eq!(period.bucket_of(TODAY - 6), Some(12));
    assert_eq!(period.bucket_of(TODAY - 7), Some(11));
    assert_eq!(period.bucket_of(period.from), Some(0));
}

#[test]
fn all_time_picks_its_unit_from_the_span() {
    assert_eq!(Period::new(Range::All, TODAY, None).buckets().len(), 1);
    assert_eq!(Period::new(Range::All, TODAY, Some(TODAY - 9)).buckets().len(), 10);
    assert_eq!(Period::new(Range::All, TODAY, Some(TODAY - 100)).unit, Unit::Week);

    let year = Period::new(Range::All, TODAY, Some(TODAY - 365));
    let buckets = year.buckets();
    assert_eq!(buckets.first().map(|b| b.label.as_str()), Some("Nov 2025"));
    assert_eq!(buckets.last().map(|b| b.title.as_str()), Some("November 2026"));
    assert_eq!(year.bucket_of(TODAY), Some(buckets.len() - 1));
}

#[test]
fn categories_sort_weakest_first() {
    let category = |label: &str, answers, correct| Category { label: label.into(), tally: Tally { answers, correct } };
    let mut categories = vec![category("few", 2, 0), category("good", 10, 9), category("weak", 10, 4)];
    weakest_first(&mut categories);
    let labels: Vec<_> = categories.iter().map(|c| c.label.as_str()).collect();
    assert_eq!(labels, ["weak", "good", "few"]);
}

#[test]
fn civil_labels() {
    assert_eq!(civil_label(2026, 11, 28), "November 28, 2026");
    assert_eq!(civil_label(2026, 13, 1), "? 1, 2026");
}
