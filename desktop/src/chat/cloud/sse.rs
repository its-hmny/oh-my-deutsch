//! Server-sent events, as both providers stream their replies: `event:` and
//! `data:` lines, one blank line after each event.

use std::io::{self, BufRead};

#[derive(Debug, Default, PartialEq)]
pub struct Event {
    /// The `event:` line, when there is one (Anthropic sends one, OpenAI doesn't).
    pub name: Option<String>,
    /// The `data:` lines, joined with newlines.
    pub data: String,
}

/// Reads events off a stream, one at a time, so a reply can stop part way.
pub struct Events<R> {
    reader: R,
    line: String,
}

impl<R: BufRead> Events<R> {
    pub fn new(reader: R) -> Self {
        Self { reader, line: String::new() }
    }

    /// The next event, or `None` at the end of the stream.
    pub fn next_event(&mut self) -> io::Result<Option<Event>> {
        let mut event = Event::default();
        let mut has_data = false;
        loop {
            self.line.clear();
            if self.reader.read_line(&mut self.line)? == 0 {
                // A last event without its blank line still counts.
                return Ok(has_data.then_some(event));
            }
            let line = self.line.trim_end_matches(['\r', '\n']);
            if line.is_empty() {
                if has_data {
                    return Ok(Some(event));
                }
                event = Event::default();
                continue;
            }
            // A line starting with a colon is a comment, e.g. a keep-alive.
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => event.name = Some(value.to_string()),
                "data" => {
                    if has_data {
                        event.data.push('\n');
                    }
                    event.data.push_str(value);
                    has_data = true;
                }
                _ => {}
            }
        }
    }
}
