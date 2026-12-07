use super::*;

fn role(stream: bool, schema: Option<&'static str>) -> RoleSpec {
    RoleSpec { system_prompt: "Sei nett.".into(), schema, stream }
}

#[test]
fn args_follow_the_settings_and_the_role() {
    let settings = ProviderSettings { model: "opus", effort: "high", ..ProviderSettings::new(&ClaudeCode) };
    let partner = ClaudeCode.args(&role(true, None), &settings, None);
    let at = |name: &str| partner.iter().position(|arg| arg == name).map(|ix| partner[ix + 1].as_str());
    assert_eq!(at("--model"), Some("opus"));
    assert_eq!(at("--effort"), Some("high"));
    assert_eq!(at("--system-prompt"), Some("Sei nett."));
    assert!(partner.iter().any(|arg| arg == "--include-partial-messages"));
    assert!(!partner.iter().any(|arg| arg == "--json-schema" || arg == "--resume"));

    let tutor = ClaudeCode.args(&role(false, Some("{}")), &settings, Some("s-1"));
    assert!(!tutor.iter().any(|arg| arg == "--include-partial-messages"));
    assert_eq!(tutor[tutor.len() - 2..], ["--resume", "s-1"]);
    assert!(tutor.windows(2).any(|pair| pair == ["--json-schema", "{}"]));
}

#[test]
fn parses_into_provider_events() {
    let parse = |line: &str| ClaudeCode.parse(line);
    assert_eq!(
        parse(r#"{"type":"system","subtype":"init","session_id":"abc"}"#),
        Some(ProviderEvent::Started { session: Some("abc".into()) })
    );
    assert_eq!(parse(r#"{"type":"system","subtype":"api_retry"}"#), Some(ProviderEvent::Retrying));
    assert_eq!(parse(r#"{"type":"system","subtype":"status"}"#), None);
    assert_eq!(
        parse(
            r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"Hal"}}}"#
        ),
        Some(ProviderEvent::TextDelta("Hal".into()))
    );
    assert_eq!(
        parse(r#"{"type":"assistant","error":"authentication_failed"}"#),
        Some(ProviderEvent::Error(ChatError::NotLoggedIn))
    );
    assert_eq!(parse(r#"{"type":"assistant"}"#), None);
    assert_eq!(
        parse(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":17}}"#),
        Some(ProviderEvent::Error(ChatError::RateLimited { resets_at: Some(17) }))
    );
    assert_eq!(parse(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"}}"#), None);
    assert_eq!(
        parse(r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#),
        Some(ProviderEvent::TurnEnd(TurnEnd {
            success: false,
            text: None,
            structured: None,
            reason: "error_during_execution".into()
        }))
    );
}

#[test]
fn reads_the_version() {
    assert_eq!(parse_version("2.1.4 (Claude Code)\n"), Some("2.1.4".into()));
    assert_eq!(parse_version("0.37.0 (claude26)\n2.1.311 (Claude Code)\n"), Some("2.1.311".into()));
    assert_eq!(parse_version("error: unknown option"), None);
    assert_eq!(parse_version(""), None);
}

#[test]
fn looks_for_claude_exe_on_windows() {
    let path = std::env::join_paths(["/a", "/b"]).unwrap();
    let home = PathBuf::from("/home/me");
    let windows = candidates(Some(path.clone()), Some(home.clone()), true);
    assert_eq!(windows[0], Path::new("/a").join("claude.exe"));
    assert!(windows.iter().all(|path| path.file_name() == Some("claude.exe".as_ref())));
    assert_eq!(windows.last(), Some(&home.join(".local").join("bin").join("claude.exe")));

    let unix = candidates(Some(path), Some(home.clone()), false);
    assert_eq!(unix[..2], [Path::new("/a").join("claude"), Path::new("/b").join("claude")]);
    assert!(unix.contains(&PathBuf::from("/opt/homebrew/bin/claude")));
    assert!(unix.contains(&home.join(".local").join("bin").join("claude")));
}
