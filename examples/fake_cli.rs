//! A stand-in for `claude`, for the chat engine's tests in `src/chat/tests.rs`.
//! `cargo test` builds it next to the test executable, on every OS.
//!
//! Answers each stdin line with init, a delta and a result, or with structured
//! feedback when started with `--json-schema`, like the Tutor. With
//! `--resume missing` it fails like the real CLI does.

use std::io::{BufRead as _, Write as _};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let resumes_missing = args.windows(2).any(|pair| pair == ["--resume", "missing"]);
    let tutor = args.iter().any(|arg| arg == "--json-schema");

    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    let mut say = |line: &str| {
        writeln!(stdout, "{line}").unwrap();
        stdout.flush().unwrap();
    };

    if resumes_missing {
        let _ = stdin.lock().lines().next();
        say(r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#);
        std::process::exit(1);
    }
    for _ in stdin.lock().lines() {
        say(r#"{"type":"system","subtype":"init","session_id":"s-1"}"#);
        if tutor {
            say(
                r#"{"type":"result","subtype":"success","is_error":false,"structured_output":{"kind":"feedback","corrected":"Hallo!","issues":[]}}"#,
            );
        } else {
            say(
                r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hal"}}}"#,
            );
            say(r#"{"type":"result","subtype":"success","is_error":false,"result":"Hallo!"}"#);
        }
    }
}
