//! The bundle's JSON layout: indented down to the lists, and each lesson, word or other
//! entry on one line. That keeps the file near its compact size while a changed lesson
//! is a one-line diff.

use std::io::{self, Write};

use serde::Serialize;
use serde_json::ser::{Formatter, Serializer};

/// Containers opened at this depth or deeper go on one line: the root is 1, `drills` 2,
/// `drills.nouns` 3 and each noun 4.
const FLAT_DEPTH: usize = 4;

pub fn to_string<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    let mut out = Vec::new();
    value.serialize(&mut Serializer::with_formatter(&mut out, Lines::default()))?;
    out.push(b'\n');
    Ok(String::from_utf8(out).expect("serde_json writes UTF-8"))
}

/// Strings, numbers and the rest are written as by `serde_json`'s compact formatter.
#[derive(Default)]
struct Lines {
    /// For each open container: whether it has had a value yet.
    open: Vec<bool>,
}

impl Lines {
    fn flat(&self) -> bool {
        self.open.len() >= FLAT_DEPTH
    }

    fn begin<W: ?Sized + Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        self.open.push(false);
        writer.write_all(bracket)
    }

    fn end<W: ?Sized + Write>(&mut self, writer: &mut W, bracket: &[u8]) -> io::Result<()> {
        let flat = self.flat();
        let had_values = self.open.pop().unwrap_or_default();
        if !flat && had_values {
            self.newline(writer)?;
        }
        writer.write_all(bracket)
    }

    fn item<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        if let Some(had_values) = self.open.last_mut() {
            *had_values = true;
        }
        if !first {
            writer.write_all(b",")?;
        }
        if self.flat() { Ok(()) } else { self.newline(writer) }
    }

    fn newline<W: ?Sized + Write>(&self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b"\n")?;
        writer.write_all(&b"  ".repeat(self.open.len()))
    }
}

impl Formatter for Lines {
    fn begin_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.begin(writer, b"[")
    }

    fn end_array<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.end(writer, b"]")
    }

    fn begin_array_value<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.item(writer, first)
    }

    fn end_array_value<W: ?Sized + Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        Ok(())
    }

    fn begin_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.begin(writer, b"{")
    }

    fn end_object<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.end(writer, b"}")
    }

    fn begin_object_key<W: ?Sized + Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.item(writer, first)
    }

    fn begin_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(if self.flat() { b":" } else { b": " })
    }

    fn end_object_value<W: ?Sized + Write>(&mut self, _writer: &mut W) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde::Serialize;

    // Structs rather than `json!`, whose key order depends on serde_json's features.
    #[derive(Serialize)]
    struct Root {
        version: &'static str,
        drills: Drills,
    }

    #[derive(Serialize)]
    struct Drills {
        nouns: Vec<Noun>,
        empty: Vec<Noun>,
    }

    #[derive(Serialize)]
    struct Noun {
        word: &'static str,
        tags: Vec<&'static str>,
    }

    #[test]
    fn indents_down_to_the_entries() {
        let value = Root {
            version: "1.0",
            drills: Drills {
                nouns: vec![Noun { word: "Hund", tags: vec!["a", "b"] }, Noun { word: "Katze", tags: vec![] }],
                empty: vec![],
            },
        };
        assert_eq!(
            super::to_string(&value).unwrap(),
            "{\n  \"version\": \"1.0\",\n  \"drills\": {\n    \"nouns\": [\n      \
             {\"word\":\"Hund\",\"tags\":[\"a\",\"b\"]},\n      {\"word\":\"Katze\",\"tags\":[]}\n    ],\n    \
             \"empty\": []\n  }\n}\n"
        );
    }
}
