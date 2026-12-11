//! Test only: lesson Markdown as the mobile app reads it, a tree of [`Block`]s and
//! [`Inline`]s. `mobile/lib/content/markdown.ts` builds the same tree with micromark, and both are
//! tested against the cases in `helpers/parity/lessons/`.
//!
//! Only what the lessons use is mapped: headings, paragraphs, emphasis, tables, lists, line
//! breaks, `> **Tipp:**` callouts and quoted texts (a job ad, a flat listing). Anything else
//! is an error naming what was found, so a lesson can't start using Markdown the mobile app
//! doesn't render (`tests::lessons_use_markdown_the_phone_draws`).

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde::Serialize;

/// The `> **Label:**` callouts lessons may use.
pub const CALLOUTS: [&str; 1] = ["Tipp"];

/// A block of a lesson body or a `Lesen` text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Block {
    /// `##` to `####`; a body's `##` headings are its sections.
    Heading {
        level: u8,
        content: Vec<Inline>,
    },
    Paragraph {
        content: Vec<Inline>,
    },
    /// A list; each item is its own blocks, usually one paragraph.
    List {
        ordered: bool,
        items: Vec<Vec<Block>>,
    },
    /// Every row has as many cells as `header`; a cell is a line of inlines.
    Table {
        header: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
    },
    /// A `> **Tipp:** …` box, without its label.
    Tip {
        content: Vec<Block>,
    },
    /// Any other blockquote: a text quoted as an example, such as a job ad.
    Quote {
        content: Vec<Block>,
    },
}

/// Text inside a block: a plain string, or styled or broken text.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Inline {
    /// `*…*`
    Emphasis { content: Vec<Inline> },
    /// `**…**`
    Strong { content: Vec<Inline> },
    /// A hard line break.
    Break,
    /// Plain text, most of a lesson, so a bare string.
    #[serde(untagged)]
    Text(String),
}

/// Parses Markdown into blocks.
pub fn blocks(source: &str) -> Result<Vec<Block>, String> {
    let mut events = Parser::new_ext(source, Options::ENABLE_TABLES).peekable();
    Builder { events: &mut events }.blocks(None)
}

/// Parses an exercise hint, which the desktop shows as Markdown in parentheses. Parsing it
/// in them keeps a hint such as `3.` from reading as a list.
pub fn hint(hint: &str) -> Result<Vec<Inline>, String> {
    let blocks = blocks(&format!("({hint})"))?;
    let [Block::Paragraph { content }] = blocks.as_slice() else {
        return Err(format!("hint `{hint}`: expected one line of text"));
    };
    let mut content = content.clone();
    if let Some(Inline::Text(text)) = content.first_mut() {
        text.remove(0);
    }
    if let Some(Inline::Text(text)) = content.last_mut() {
        text.pop();
    }
    content.retain(|inline| !matches!(inline, Inline::Text(text) if text.is_empty()));
    Ok(content)
}

struct Builder<'a, 'b, I: Iterator<Item = Event<'b>>> {
    events: &'a mut std::iter::Peekable<I>,
}

impl<'b, I: Iterator<Item = Event<'b>>> Builder<'_, 'b, I> {
    /// Blocks up to `end` (or the end of input). Loose inline content, as in a tight list
    /// item, becomes a paragraph.
    fn blocks(&mut self, end: Option<TagEnd>) -> Result<Vec<Block>, String> {
        let mut blocks = Vec::new();
        let mut loose: Vec<Inline> = Vec::new();
        loop {
            let event = match self.events.next() {
                None if end.is_none() => break,
                None => return Err(format!("unterminated {end:?}")),
                Some(Event::End(tag)) if Some(tag) == end => break,
                Some(event) => event,
            };
            let block = match event {
                Event::Start(Tag::Paragraph) => Block::Paragraph { content: self.inlines(TagEnd::Paragraph)? },
                Event::Start(Tag::Heading { level, id: None, classes, attrs })
                    if classes.is_empty() && attrs.is_empty() =>
                {
                    let content = self.inlines(TagEnd::Heading(level))?;
                    let level = match level {
                        HeadingLevel::H2 => 2,
                        HeadingLevel::H3 => 3,
                        HeadingLevel::H4 => 4,
                        other => return Err(format!("unsupported Markdown: a level {other} heading")),
                    };
                    Block::Heading { level, content }
                }
                Event::Start(Tag::List(start)) => {
                    if start.is_some_and(|start| start != 1) {
                        return Err(format!("a list starting at {}", start.unwrap_or_default()));
                    }
                    let mut items = Vec::new();
                    while let Some(Event::Start(Tag::Item)) = self.events.peek() {
                        self.events.next();
                        items.push(self.blocks(Some(TagEnd::Item))?);
                    }
                    match self.events.next() {
                        Some(Event::End(TagEnd::List(_))) => {}
                        other => return Err(format!("unexpected {other:?} in a list")),
                    }
                    Block::List { ordered: start.is_some(), items }
                }
                Event::Start(Tag::Table(alignments)) => {
                    if alignments.iter().any(|a| *a != pulldown_cmark::Alignment::None) {
                        return Err("an aligned table column (`:--`)".into());
                    }
                    self.table()?
                }
                Event::Start(Tag::BlockQuote(None)) => self.blockquote()?,
                Event::SoftBreak | Event::HardBreak | Event::Text(_) | Event::Start(Tag::Emphasis | Tag::Strong)
                    if end == Some(TagEnd::Item) =>
                {
                    // A tight list item's text comes without a paragraph around it.
                    self.inline(event, &mut loose)?;
                    continue;
                }
                other => return Err(unsupported(&other)),
            };
            flush(&mut loose, &mut blocks);
            blocks.push(block);
        }
        flush(&mut loose, &mut blocks);
        Ok(blocks)
    }

    fn table(&mut self) -> Result<Block, String> {
        let mut header = Vec::new();
        let mut rows = Vec::new();
        loop {
            match self.events.next() {
                Some(Event::Start(Tag::TableHead)) => header = self.cells(TagEnd::TableHead)?,
                Some(Event::Start(Tag::TableRow)) => {
                    let row = self.cells(TagEnd::TableRow)?;
                    if row.len() != header.len() {
                        return Err(format!("a table row with {} cells for {} columns", row.len(), header.len()));
                    }
                    rows.push(row);
                }
                Some(Event::End(TagEnd::Table)) => return Ok(Block::Table { header, rows }),
                other => return Err(format!("unexpected {other:?} in a table")),
            }
        }
    }

    fn cells(&mut self, end: TagEnd) -> Result<Vec<Vec<Inline>>, String> {
        let mut cells = Vec::new();
        loop {
            match self.events.next() {
                Some(Event::Start(Tag::TableCell)) => cells.push(self.inlines(TagEnd::TableCell)?),
                Some(Event::End(tag)) if tag == end => return Ok(cells),
                other => return Err(format!("unexpected {other:?} in a table row")),
            }
        }
    }

    /// A `> **Tipp:** …` callout, or a quoted text. A blockquote starting with another
    /// one-word label, such as `> **Achtung:**`, is an error: it would be a new kind of callout.
    fn blockquote(&mut self) -> Result<Block, String> {
        let mut content = self.blocks(Some(TagEnd::BlockQuote(None)))?;
        let Some(Block::Paragraph { content: first }) = content.first_mut() else {
            return Ok(Block::Quote { content });
        };
        let label = match first.first() {
            Some(Inline::Strong { content: label }) => match label.as_slice() {
                [Inline::Text(text)] => text.strip_suffix(':').filter(|l| l.chars().all(char::is_alphabetic)),
                _ => None,
            },
            _ => None,
        };
        match label {
            None => Ok(Block::Quote { content }),
            Some(label) if !CALLOUTS.contains(&label) => Err(format!("unknown callout `{label}`")),
            Some(_) => {
                first.remove(0);
                if let Some(Inline::Text(text)) = first.first_mut() {
                    *text = text.trim_start().to_string();
                    if text.is_empty() {
                        first.remove(0);
                    }
                }
                Ok(Block::Tip { content })
            }
        }
    }

    /// Inlines up to `end`.
    fn inlines(&mut self, end: TagEnd) -> Result<Vec<Inline>, String> {
        let mut out = Vec::new();
        loop {
            match self.events.next() {
                Some(Event::End(tag)) if tag == end => break,
                Some(event) => self.inline(event, &mut out)?,
                None => return Err(format!("unterminated {end:?}")),
            }
        }
        // Like a renderer: a paragraph doesn't start or end with spaces.
        if let Some(Inline::Text(text)) = out.last_mut() {
            *text = text.trim_end().to_string();
        }
        out.retain(|inline| !matches!(inline, Inline::Text(text) if text.is_empty()));
        Ok(out)
    }

    fn inline(&mut self, event: Event<'b>, out: &mut Vec<Inline>) -> Result<(), String> {
        match event {
            Event::Text(text) => push_text(out, &text),
            // A soft break reads as a space.
            Event::SoftBreak => push_text(out, " "),
            Event::HardBreak => out.push(Inline::Break),
            Event::Start(Tag::Emphasis) => out.push(Inline::Emphasis { content: self.inlines(TagEnd::Emphasis)? }),
            Event::Start(Tag::Strong) => out.push(Inline::Strong { content: self.inlines(TagEnd::Strong)? }),
            other => return Err(unsupported(&other)),
        }
        Ok(())
    }
}

/// Appends `text`, merging it into a preceding text run.
fn push_text(out: &mut Vec<Inline>, text: &str) {
    match out.last_mut() {
        Some(Inline::Text(last)) => last.push_str(text),
        _ => out.push(Inline::Text(text.to_string())),
    }
}

fn flush(loose: &mut Vec<Inline>, blocks: &mut Vec<Block>) {
    if !loose.is_empty() {
        blocks.push(Block::Paragraph { content: std::mem::take(loose) });
    }
}

fn unsupported(event: &Event) -> String {
    let what = match event {
        Event::Start(Tag::Link { dest_url, .. }) => format!("a link to {dest_url}"),
        Event::Start(Tag::Image { dest_url, .. }) => format!("an image, {dest_url}"),
        Event::Start(Tag::CodeBlock(_)) => "a code block".into(),
        Event::Start(tag) => format!("{tag:?}"),
        Event::Code(code) => format!("inline code `{code}`"),
        Event::Html(html) | Event::InlineHtml(html) => format!("HTML `{}`", html.trim()),
        Event::Rule => "a horizontal rule".into(),
        other => format!("{other:?}"),
    };
    format!("unsupported Markdown: {what}")
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod tests;
