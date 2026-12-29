use super::*;

#[test]
fn moves_and_capitals_say_what_they_are() {
    let kinds = |text, corrected| changes(text, corrected, false).into_iter().map(|c| c.category).collect::<Vec<_>>();
    assert_eq!(kinds("Heute ich gehe.", "Heute gehe ich."), [Some(Category::WordOrder)]);
    assert_eq!(kinds("ich will fernsehen", "Ich will fernsehen"), [Some(Category::Capitalisation)]);
    assert_eq!(kinds("Ich wohnen hier.", "Ich wohne hier."), [None]);
}

fn pairs(text: &str, corrected: &str) -> Vec<(String, String)> {
    changes(text, corrected, false).into_iter().map(|change| (change.original, change.suggestion)).collect()
}

fn expect(text: &str, corrected: &str, want: &[(&str, &str)]) {
    let want: Vec<(String, String)> = want.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    assert_eq!(pairs(text, corrected), want, "{text} → {corrected}");
}

#[test]
fn an_unchanged_message_has_no_changes() {
    expect("Ich trinke gern Kaffee.", "Ich trinke gern Kaffee.", &[]);
}

#[test]
fn a_replaced_word_is_one_change() {
    expect("Ich wohnen in Hamburg.", "Ich wohne in Hamburg.", &[("wohnen", "wohne")]);
    expect("Ich arbeite in ein buro.", "Ich arbeite in einem Büro.", &[("ein buro", "einem Büro")]);
}

#[test]
fn a_word_moved_over_its_neighbour_is_one_change() {
    expect("Heute ich gehe in den Park.", "Heute gehe ich in den Park.", &[("ich gehe", "gehe ich")]);
}

#[test]
fn a_verb_sent_to_the_end_spans_the_words_it_passed() {
    expect(
        "Ich bin müde, weil ich habe schlecht geschlafen.",
        "Ich bin müde, weil ich schlecht geschlafen habe.",
        &[("habe schlecht geschlafen", "schlecht geschlafen habe")],
    );
}

#[test]
fn a_move_and_other_fixes_stay_apart() {
    expect(
        "Gestern ich habe ein Kaffee getrinkt.",
        "Gestern habe ich einen Kaffee getrunken.",
        &[("ich habe", "habe ich"), ("ein", "einen"), ("getrinkt", "getrunken")],
    );
}

#[test]
fn a_swap_around_a_kept_word_is_one_change() {
    expect(
        "Am Samstag ich habe ins Kino gegangen.",
        "Am Samstag bin ich ins Kino gegangen.",
        &[("ich habe", "bin ich")],
    );
}

#[test]
fn an_added_or_dropped_word_takes_a_neighbour() {
    expect("Für mich ist wichtig.", "Für mich ist es wichtig.", &[("ist", "ist es")]);
    expect("Ich mag die Hunde.", "Ich mag Hunde.", &[("mag die", "mag")]);
}

#[test]
fn punctuation_alone_is_no_change() {
    expect("Ich denke dass es regnet", "Ich denke, dass es regnet.", &[]);
}

#[test]
fn capitals_count_in_writing_but_not_in_speech() {
    expect("ich will fernsehen", "Ich will fernsehen", &[("ich", "Ich")]);
    assert!(changes("ich will fernsehen", "Ich will fernsehen.", true).is_empty());
}

#[test]
fn umlauts_and_quotes_slice_cleanly() {
    expect("Er sagt „Grüss dich“.", "Er sagt „Grüß dich“.", &[("Grüss", "Grüß")]);
}

#[test]
fn a_rewrite_is_capped() {
    let text = "a b c d e f g h i j k l m n o p q r s t";
    let corrected = "a B c D e F g H i J k L m N o P q R s T";
    assert_eq!(changes(text, corrected, false).len(), MAX_CHANGES);
}
