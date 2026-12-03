use super::*;

#[test]
fn parses_the_messages_we_use() {
    let init = r#"{"type":"system","subtype":"init","session_id":"abc","cwd":"/tmp","tools":[]}"#;
    assert!(matches!(parse(init), Some(Message::System(System { session_id: Some(id), .. })) if id == "abc"));

    let delta = r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hal"}}}"#;
    assert!(matches!(
        parse(delta),
        Some(Message::StreamEvent { event: StreamEvent::ContentBlockDelta { delta: Delta::TextDelta { text } } })
            if text == "Hal"
    ));

    let result =
        r#"{"type":"result","subtype":"success","is_error":false,"result":"{\"n\":1}","structured_output":{"n":1}}"#;
    let Some(Message::Result(result)) = parse(result) else { panic!("not a result") };
    assert!(result.is_success());
    assert_eq!(result.structured_output, Some(json!({ "n": 1 })));

    let limit = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1700000000}}"#;
    assert!(matches!(
        parse(limit),
        Some(Message::RateLimitEvent { rate_limit_info: RateLimitInfo { resets_at: Some(1700000000), .. } })
    ));

    assert!(matches!(parse(r#"{"type":"control_response","response":{}}"#), Some(Message::Other)));
    assert!(parse("not json").is_none());
}
