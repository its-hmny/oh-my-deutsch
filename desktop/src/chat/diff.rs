//! What the Tutor's correction changed in a learner's message, word by word.
//!
//! A small model corrects a message well, but lists its own changes badly: it
//! leaves some out and reports some that aren't there. So the check asks only
//! for the corrected message, and the changes are found here, by comparing the
//! two. The model then explains each change it is given.

use std::ops::Range;

use super::feedback::Category;

/// One place where the correction differs from the message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    /// The words as the learner wrote them, a literal slice of the message.
    pub original: String,
    /// What the correction has there, a literal slice of it.
    pub suggestion: String,
    /// The kind of change, when the words show it: the same words in another
    /// order, or only other capitals.
    pub category: Option<Category>,
}

/// The most changes one check explains; a message with more was mostly rewritten.
pub const MAX_CHANGES: usize = 8;

/// The changes from `text` to `corrected`, in the order they come in `text`.
///
/// Changes to punctuation alone are left out, and so are changes to capitals when
/// the message was `spoken`, since speech recognition makes those up. A word
/// moved a few places, like the verb in „weil ich habe geschlafen“, is one change
/// that spans the words it moved over.
pub fn changes(text: &str, corrected: &str, spoken: bool) -> Vec<Change> {
    let old = tokens(text);
    let new = tokens(corrected);
    let (a, b) = (words(&old, text), words(&new, corrected));
    let ops = diff(&a, &b);

    let mut spans = moves(&ops, &a, &b);
    let paired: Vec<usize> = spans.iter().flat_map(|span| span.ops.clone()).collect();
    let runs = runs(&ops, &paired);
    spans.extend(join_across_one(&ops, runs));

    let mut spans: Vec<Ranges> = spans
        .into_iter()
        .map(|span| span.ranges(&ops))
        .filter(|span| matters(span, &old, &new, &a, &b, spoken))
        .filter_map(|span| anchor(span, &ops))
        .collect();
    spans.sort_by_key(|span| (span.old.start, span.new.start));
    let spans = merge(spans);

    spans
        .into_iter()
        .take(MAX_CHANGES)
        .map(|span| Change {
            original: slice(text, &old, &span.old),
            suggestion: slice(corrected, &new, &span.new),
            category: category(&only_words(&old, &a, &span.old), &only_words(&new, &b, &span.new)),
        })
        .collect()
}

/// A word, or one punctuation mark, as a byte range.
struct Token {
    range: Range<usize>,
    word: bool,
}

fn words<'t>(tokens: &[Token], text: &'t str) -> Vec<&'t str> {
    tokens.iter().map(|token| &text[token.range.clone()]).collect()
}

fn tokens(text: &str) -> Vec<Token> {
    let in_word = |c: char| c.is_alphanumeric() || matches!(c, '-' | '\'' | '’');
    let mut tokens: Vec<Token> = Vec::new();
    for (at, c) in text.char_indices() {
        let end = at + c.len_utf8();
        if c.is_whitespace() {
            continue;
        }
        let word = in_word(c);
        match tokens.last_mut() {
            Some(last) if word && last.word && last.range.end == at => last.range.end = end,
            _ => tokens.push(Token { range: at..end, word }),
        }
    }
    tokens
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Same(usize, usize),
    Del(usize),
    Ins(usize),
}

/// The edit from `a` to `b` that keeps the most tokens. Within a stretch of
/// changes, deletions come first.
fn diff(a: &[&str], b: &[&str]) -> Vec<Op> {
    let (n, m) = (a.len(), b.len());
    // kept[i][j]: the most tokens a[i..] and b[j..] have in common, in order.
    let mut kept = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            kept[i][j] = if a[i] == b[j] { kept[i + 1][j + 1] + 1 } else { kept[i + 1][j].max(kept[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut ops = Vec::with_capacity(n + m);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            ops.push(Op::Same(i, j));
            (i, j) = (i + 1, j + 1);
        } else if i < n && (j == m || kept[i + 1][j] >= kept[i][j + 1]) {
            ops.push(Op::Del(i));
            i += 1;
        } else {
            ops.push(Op::Ins(j));
            j += 1;
        }
    }
    ops
}

/// A change, as positions in the list of ops, before it becomes token ranges.
#[derive(Debug)]
struct Span {
    ops: Vec<usize>,
}

/// A change as token ranges of the message (`old`) and the correction (`new`).
#[derive(Clone, Debug)]
struct Ranges {
    old: Range<usize>,
    new: Range<usize>,
    /// The ops it covers, first to last.
    ops: Range<usize>,
}

impl Span {
    /// The token ranges the span's ops cover, along with the kept tokens between them.
    fn ranges(&self, ops: &[Op]) -> Ranges {
        let first = *self.ops.iter().min().expect("a span has ops");
        let last = *self.ops.iter().max().expect("a span has ops");
        let (mut old, mut new) = (Vec::new(), Vec::new());
        for (at, op) in ops.iter().enumerate().take(last + 1).skip(first) {
            // Another change's ops in between belong to that change.
            if !self.ops.contains(&at) && !matches!(op, Op::Same(..)) {
                continue;
            }
            match *op {
                Op::Same(i, j) => {
                    old.push(i);
                    new.push(j);
                }
                Op::Del(i) => old.push(i),
                Op::Ins(j) => new.push(j),
            }
        }
        let range = |at: &[usize]| match (at.iter().min(), at.iter().max()) {
            (Some(&start), Some(&end)) => start..end + 1,
            _ => 0..0,
        };
        Ranges { old: range(&old), new: range(&new), ops: first..last + 1 }
    }
}

/// How many kept tokens a moved word may jump over.
const MOVE_REACH: usize = 3;

/// Words deleted in one place and inserted a few kept tokens away: each pair is a
/// span from one to the other.
fn moves(ops: &[Op], a: &[&str], b: &[&str]) -> Vec<Span> {
    let mut used = vec![false; ops.len()];
    let mut spans = Vec::new();
    for p in 0..ops.len() {
        let Op::Del(i) = ops[p] else { continue };
        if used[p] || !a[i].chars().any(char::is_alphanumeric) {
            continue;
        }
        let kept_between = |q: usize| ops[p.min(q)..p.max(q)].iter().filter(|op| matches!(op, Op::Same(..))).count();
        let partner = (0..ops.len())
            .filter(|&q| !used[q] && matches!(ops[q], Op::Ins(j) if b[j] == a[i]))
            .filter(|&q| (1..=MOVE_REACH).contains(&kept_between(q)))
            .min_by_key(|&q| q.abs_diff(p));
        if let Some(q) = partner {
            used[p] = true;
            used[q] = true;
            spans.push(Span { ops: vec![p, q] });
        }
    }
    spans
}

/// Stretches of changed ops with no kept token between them, leaving out the ops in `paired`.
fn runs(ops: &[Op], paired: &[usize]) -> Vec<Vec<usize>> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    let mut open = false;
    for (at, op) in ops.iter().enumerate() {
        if matches!(op, Op::Same(..)) {
            open = false;
        } else if !paired.contains(&at) {
            match runs.last_mut() {
                Some(run) if open => run.push(at),
                _ => runs.push(vec![at]),
            }
            open = true;
        }
    }
    runs
}

/// Joins two runs with one kept token between them when either only deletes or
/// only inserts: „ich habe“ → „bin ich“ is one change, not „habe“ gone and „bin“ added.
fn join_across_one(ops: &[Op], runs: Vec<Vec<usize>>) -> Vec<Span> {
    let one_sided = |run: &[usize]| {
        run.iter().all(|&at| matches!(ops[at], Op::Del(_))) || run.iter().all(|&at| matches!(ops[at], Op::Ins(_)))
    };
    let mut spans: Vec<Span> = Vec::new();
    let mut last_run: Option<Vec<usize>> = None;
    for run in runs {
        if let (Some(previous), Some(span)) = (&last_run, spans.last_mut()) {
            let (end, start) = (*previous.last().expect("runs aren't empty"), run[0]);
            let kept = ops[end + 1..start].iter().filter(|op| matches!(op, Op::Same(..))).count();
            if kept == 1 && (one_sided(previous) || one_sided(&run)) {
                span.ops.extend(&run);
                last_run = Some(run);
                continue;
            }
        }
        spans.push(Span { ops: run.clone() });
        last_run = Some(run);
    }
    spans
}

/// Whether the change is worth showing: not punctuation alone, nor capitals alone in speech.
fn matters(span: &Ranges, old: &[Token], new: &[Token], a: &[&str], b: &[&str], spoken: bool) -> bool {
    let (before, after) = (only_words(old, a, &span.old), only_words(new, b, &span.new));
    if before.is_empty() && after.is_empty() || before == after {
        return false;
    }
    let lower = |words: &[&str]| words.iter().map(|word| word.to_lowercase()).collect::<Vec<_>>();
    !spoken || lower(&before) != lower(&after)
}

/// What a change from `before` to `after` is, when the words alone show it.
fn category(before: &[&str], after: &[&str]) -> Option<Category> {
    let lower = |words: &[&str]| words.iter().map(|word| word.to_lowercase()).collect::<Vec<_>>();
    let sorted = |mut words: Vec<String>| {
        words.sort();
        words
    };
    if lower(before) == lower(after) {
        Some(Category::Capitalisation)
    } else if sorted(lower(before)) == sorted(lower(after)) {
        Some(Category::WordOrder)
    } else {
        None
    }
}

/// The words in `range`, without punctuation.
fn only_words<'t>(tokens: &[Token], text: &[&'t str], range: &Range<usize>) -> Vec<&'t str> {
    range.clone().filter(|&at| tokens[at].word).map(|at| text[at]).collect()
}

/// Gives a change that only adds or only removes words a kept neighbour, so both
/// sides have something to show: „ist wichtig“ → „ist es wichtig“ becomes „ist“ → „ist es“.
fn anchor(mut span: Ranges, ops: &[Op]) -> Option<Ranges> {
    if !span.old.is_empty() && !span.new.is_empty() {
        return Some(span);
    }
    let before = ops[..span.ops.start].iter().rev().find_map(|op| match *op {
        Op::Same(i, j) => Some((i, j)),
        _ => None,
    });
    let after = || {
        ops[span.ops.end..].iter().find_map(|op| match *op {
            Op::Same(i, j) => Some((i, j)),
            _ => None,
        })
    };
    let (i, j) = before.or_else(after)?;
    let widen = |range: &Range<usize>, at: usize| {
        if range.is_empty() { at..at + 1 } else { range.start.min(at)..range.end.max(at + 1) }
    };
    span.old = widen(&span.old, i);
    span.new = widen(&span.new, j);
    Some(span)
}

/// Joins changes that overlap in the message or in the correction.
fn merge(spans: Vec<Ranges>) -> Vec<Ranges> {
    let overlap = |a: &Range<usize>, b: &Range<usize>| a.start < b.end && b.start < a.end;
    let mut merged: Vec<Ranges> = Vec::new();
    for span in spans {
        match merged.iter_mut().find(|m| overlap(&m.old, &span.old) || overlap(&m.new, &span.new)) {
            Some(m) => {
                m.old = m.old.start.min(span.old.start)..m.old.end.max(span.old.end);
                m.new = m.new.start.min(span.new.start)..m.new.end.max(span.new.end);
            }
            None => merged.push(span),
        }
    }
    merged
}

/// The text the tokens in `range` cover, from the first one's start to the last one's end.
fn slice(text: &str, tokens: &[Token], range: &Range<usize>) -> String {
    text[tokens[range.start].range.start..tokens[range.end - 1].range.end].to_string()
}

#[cfg(test)]
#[path = "diff_tests.rs"]
mod tests;
