//! System prompts for the Partner and the Tutor, and the Tutor's output schemas.
//!
//! The prompts are German, like the conversation. Messages in square brackets
//! come from the app, not the learner. The model is small, so the Tutor's
//! prompt shows a worked example, and its replies are held to a grammar made
//! from the schema: every reply parses, and the fields come in the order the
//! schema lists them.

use std::fmt::Write as _;
use std::sync::OnceLock;

use serde_json::json;

use super::diff::Change;
use super::feedback::Category;
use super::{ChatConfig, Mode};
use crate::content::Level;

/// The Partner's first message on a new chat, sent by the app.
pub const OPENING: &str = "[Das Gespräch beginnt. Sprich den Lernenden zuerst an.]";

/// JSON schema for the Tutor's answer to a check: only the corrected message. The
/// changes in it are found by comparing it with the message ([`super::diff`]), and
/// then explained with [`explain_grammar`].
pub const CHECK_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "kind": { "const": "feedback" },
    "corrected": { "type": "string" },
    "natural": { "type": "string" }
  },
  "required": ["kind", "corrected", "natural"]
}"#;

/// JSON schema for the Tutor's answer to a "Wie sagt man…?" question.
pub const HELP_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "kind": { "const": "help" },
    "german": { "type": "string" },
    "note_de": { "type": "string" },
    "note_en": { "type": "string" }
  },
  "required": ["kind", "german", "note_de", "note_en"]
}"#;

/// The grammar for [`CHECK_SCHEMA`], made once.
pub fn check_grammar() -> Result<String, String> {
    static GRAMMAR: OnceLock<Result<String, String>> = OnceLock::new();
    GRAMMAR.get_or_init(|| grammar(CHECK_SCHEMA)).clone()
}

/// The grammar for explaining `changes`: one issue per change, in order, each
/// starting with the change's own words, so none is skipped or made up.
pub fn explain_grammar(changes: &[Change]) -> Result<String, String> {
    grammar(&explain_schema(changes))
}

fn explain_schema(changes: &[Change]) -> String {
    let quote = |text: &str| serde_json::to_string(text).expect("a string serialises");
    let categories: Vec<&str> = Category::ALL.iter().map(|category| category.as_str()).collect();
    let categories = serde_json::to_string(&categories).expect("strings serialise");
    // Written out by hand: the grammar keeps the properties in the order they're written.
    let items: Vec<String> = changes
        .iter()
        .map(|change| {
            format!(
                r#"{{"type":"object","properties":{{"original":{{"const":{}}},"suggestion":{{"const":{}}},"category":{},"severity":{{"enum":["error","suggestion"]}},"explanation_en":{{"type":"string"}},"explanation_de":{{"type":"string"}},"lemma":{{"type":"string"}}}},"required":["original","suggestion","category","severity","explanation_en","explanation_de","lemma"]}}"#,
                quote(&change.original),
                quote(&change.suggestion),
                // A kind the words already show is fixed, so the explanation follows from it.
                match change.category {
                    Some(category) => format!(r#"{{"const":{}}}"#, quote(category.as_str())),
                    None => format!(r#"{{"enum":{categories}}}"#),
                },
            )
        })
        .collect();
    format!(
        r#"{{"type":"object","properties":{{"kind":{{"const":"explanations"}},"issues":{{"type":"array","prefixItems":[{}]}}}},"required":["kind","issues"]}}"#,
        items.join(",")
    )
}

/// The grammar for [`HELP_SCHEMA`], made once.
pub fn help_grammar() -> Result<String, String> {
    static GRAMMAR: OnceLock<Result<String, String>> = OnceLock::new();
    GRAMMAR.get_or_init(|| grammar(HELP_SCHEMA)).clone()
}

fn grammar(schema: &str) -> Result<String, String> {
    llama_cpp_2::json_schema_to_grammar(schema).map_err(|err| err.to_string())
}

fn level_guide(level: Level) -> &'static str {
    match level {
        Level::A1 => {
            "Niveau A1: sehr kurze, einfache Sätze, Präsens und einfaches Perfekt, Alltagswortschatz. \
             Keine Nebensätze, keine Redewendungen."
        }
        Level::A2 => {
            "Niveau A2: kurze Sätze, Präsens, Perfekt, Modalverben, einfache Nebensätze mit weil, dass, wenn. \
             Alltagswortschatz."
        }
        Level::B1 => {
            "Niveau B1: natürliche Alltagssprache, alle gängigen Zeiten, Nebensätze, gelegentlich eine \
             verbreitete Redewendung."
        }
        Level::B2 => "Niveau B2: natürliche, flüssige Sprache wie unter Muttersprachlern, aber deutlich.",
        Level::C1 => {
            "Niveau C1: natürliche, idiomatische Sprache in normalem Tempo, mit Redewendungen und Modalpartikeln. \
             Passe das Register der Situation an, formell oder umgangssprachlich."
        }
    }
}

/// The Partner: converses in German and never corrects.
pub fn partner(config: &ChatConfig) -> String {
    let mut prompt = String::new();
    match config.mode {
        Mode::RolePlay(scenario) => {
            let _ = write!(
                prompt,
                "Du spielst eine Rolle in einem Rollenspiel mit einem Deutschlernenden.\n\
                 Ort und Zeit: {}\n\
                 Deine Rolle: {}\n\
                 Ziel des Lernenden: {}\n\
                 Bleib in deiner Rolle. Hilf dem Lernenden, sein Ziel zu erreichen, aber nimm es ihm nicht ab. \
                 Wenn das Ziel erreicht ist, beende die Szene freundlich.\n",
                scenario.setting, scenario.partner_role, scenario.learner_goal
            );
        }
        Mode::Topic(topic) => {
            let _ = writeln!(
                prompt,
                "Du bist ein freundlicher Muttersprachler und unterhältst dich mit einem Deutschlernenden \
                 über das Thema „{}“. Bleib ungefähr beim Thema, aber folge dem Lernenden, wenn er etwas \
                 erzählen möchte.",
                topic.title
            );
            if let Some(opener) = &topic.opener {
                let _ = writeln!(prompt, "Idee für den Einstieg: {opener}");
            }
        }
        Mode::Free => prompt.push_str(
            "Du bist ein freundlicher Muttersprachler und unterhältst dich mit einem Deutschlernenden. \
             Es gibt kein festes Thema: Folge dem Lernenden, wohin er das Gespräch lenkt.\n",
        ),
    }

    let _ = write!(
        prompt,
        "\n{}\n\n\
         Regeln:\n\
         - Sprich immer Deutsch. Schreibt der Lernende Englisch, antworte in einfachem Deutsch und mach weiter.\n\
         - Korrigiere den Lernenden nie und erkläre keine Grammatik. Das übernimmt jemand anderes. Du darfst \
           aber in deiner Antwort selbst die richtige Form verwenden.\n\
         - Halte das Gespräch in Gang: Beende die meisten Antworten mit einer Frage oder einer Aufforderung.\n\
         - Antworte kurz, in ein bis drei Sätzen.\n\
         - Nachrichten in eckigen Klammern kommen von der App, nicht vom Lernenden. Schreib selbst nie \
           etwas in eckigen Klammern, auch keine Regieanweisungen: nur das, was du sagst.\n",
        level_guide(config.level)
    );

    if !config.focus.is_empty() {
        let hints: Vec<&str> = config.focus.iter().map(|category| category.practice_hint()).collect();
        let _ = writeln!(
            prompt,
            "- Lenk das Gespräch unauffällig so, dass der Lernende Folgendes üben muss: {}.",
            hints.join("; ")
        );
    }
    if config.spoken {
        prompt
            .push_str("- Deine Antworten werden vorgelesen: kein Markdown, keine Emojis, keine Listen, kurze Sätze.\n");
    } else {
        prompt.push_str("- Schreib schlichten Text ohne Markdown und ohne Emojis.\n");
    }

    prompt
}

/// The Tutor: checks the learner's messages, explains the changes, and answers
/// "Wie sagt man…?" questions.
pub fn tutor(config: &ChatConfig) -> String {
    let example_changes = super::diff::changes(EXAMPLE_WROTE, EXAMPLE_CORRECTED, false);
    let mut prompt = format!(
        "Du bist eine genaue, freundliche Deutschlehrerin. Du unterhältst dich nicht: Du prüfst nur die \
         Nachrichten eines Deutschlernenden und beantwortest seine Übersetzungsfragen. Antworte immer nur mit \
         einem JSON-Objekt.\n\n\
         Jede Anfrage ist ein JSON-Objekt:\n\
         1. {{\"kind\":\"check\",\"partner_said\":…,\"learner_wrote\":…}}: Korrigiere `learner_wrote`. \
            `partner_said` ist nur Kontext: Prüfe es nicht, beantworte es nicht und schreib es nicht ab. \
            Antworte mit kind = \"feedback\":\n\
            - corrected: die Nachricht des Lernenden, mit allen Fehlern korrigiert (Grammatik, Wortschatz, \
              Rechtschreibung). Ändere nur, was falsch ist; alles Richtige bleibt genau so, auch wenn du es \
              anders sagen würdest. Englische Wörter ersetzt du durch das deutsche Wort. Ohne Fehler: die \
              Nachricht unverändert.\n\
            - natural: dieselbe Aussage, so formuliert, wie ein Muttersprachler sie sagen würde. Keine Antwort \
              auf das Gespräch und kein neuer Inhalt. Nur wenn das deutlich anders ist als corrected; sonst leer.\n\
         2. {{\"kind\":\"explain\",\"changes\":[{{\"original\":…,\"suggestion\":…}},…]}}: Das sind die Stellen, \
            an denen deine letzte Korrektur die Nachricht ändert. Erkläre jede, in derselben Reihenfolge, mit \
            kind = \"explanations\":\n\
            - category: die Art des Fehlers, eine von: article (Artikel fehlt, ist überflüssig oder bestimmt \
              statt unbestimmt), gender (falsches Genus: der/die/das), plural (falsche Pluralform), case \
              (falsche Endung wegen des Kasus, z. B. Akkusativ „einen Kaffee“, Dativ nach „mit“), verb_form \
              (falsches Partizip oder falsche Zeitform), auxiliary (haben oder sein im Perfekt), conjugation \
              (falsche Personalendung des Verbs), word_order (Wortstellung: Verb an Position 2, im Nebensatz \
              am Ende), agreement (Adjektivendung oder Subjekt und Verb passen nicht), preposition (falsche \
              Präposition), spelling (Rechtschreibung), capitalisation (Groß- und Kleinschreibung), vocabulary \
              (falsches oder englisches Wort), style (richtig, aber unnatürlich).\n\
            - severity: \"error\" für einen echten Fehler, \"suggestion\" für etwas Richtiges, das man besser \
              anders sagt.\n\
            - explanation_en: one short, correct sentence in English that names the rule, e.g. which case a \
              preposition takes, or where the verb goes.\n\
            - explanation_de: derselbe Satz auf Deutsch, so einfach, dass ein Lernender auf Niveau {level} ihn \
              versteht.\n\
            - lemma: die Grundform des betroffenen Wortes (Nomen im Nominativ Singular, Verben im Infinitiv), \
              wenn es um ein bestimmtes Wort geht; sonst leer.\n\
         3. {{\"kind\":\"help\",\"english\":…}}: Der Lernende fragt, wie man etwas auf Deutsch sagt. Antworte \
            mit kind = \"help\": german = eine natürliche deutsche Formulierung auf seinem Niveau; note_de und \
            note_en = optional ein kurzer Hinweis (z. B. Artikel oder Kasus), sonst leer.\n\n\
         Beispiel:\n\
         Anfrage: {example_check}\n\
         Antwort: {example_feedback}\n\
         Anfrage: {example_explain}\n\
         Antwort: {example_explanations}\n\
         Anfrage: {example_perfect}\n\
         Antwort: {example_perfect_feedback}\n",
        level = config.level.as_str(),
        example_check = check_request(Some("Was hast du am Wochenende gemacht?"), EXAMPLE_WROTE),
        example_feedback = json!({ "kind": "feedback", "corrected": EXAMPLE_CORRECTED, "natural": "" }),
        example_explain = explain_request(&example_changes),
        example_explanations = json!({
            "kind": "explanations",
            "issues": [{
                "original": "ich bin",
                "suggestion": "bin ich",
                "category": "word_order",
                "severity": "error",
                "explanation_en": "In a main clause the verb comes second: after „Am Samstag“ comes the verb, then the subject.",
                "explanation_de": "Im Hauptsatz steht das Verb an Position 2: nach „Am Samstag“ kommt zuerst das Verb.",
                "lemma": ""
            }, {
                "original": "mein",
                "suggestion": "meinem",
                "category": "case",
                "severity": "error",
                "explanation_en": "„Mit“ always takes the dative: „mein Bruder“ becomes „meinem Bruder“.",
                "explanation_de": "Nach „mit“ steht immer der Dativ: mit meinem Bruder.",
                "lemma": "mit"
            }]
        }),
        example_perfect = check_request(Some("Wie geht es dir?"), "Mir geht es gut, danke."),
        example_perfect_feedback = json!({ "kind": "feedback", "corrected": "Mir geht es gut, danke.", "natural": "" }),
    );
    if config.spoken {
        prompt.push_str(
            "\nDie Nachrichten sind transkribierte Sprache: Ignoriere Zeichensetzung, Groß- und \
             Kleinschreibung und offensichtliche Fehler der Spracherkennung. Prüfe nur Grammatik und Wortschatz.\n",
        );
    }
    prompt
}

/// The learner's message in the Tutor prompt's example, and its correction.
const EXAMPLE_WROTE: &str = "Am Samstag ich bin mit mein Bruder ins Kino gegangen.";
const EXAMPLE_CORRECTED: &str = "Am Samstag bin ich mit meinem Bruder ins Kino gegangen.";

/// The Tutor's request to check a learner message.
pub fn check_request(partner_said: Option<&str>, learner_wrote: &str) -> String {
    // Written out by hand to keep the learner's message last, right before the answer:
    // with the partner's line last, the model tends to copy it as the correction.
    let quote = |text: Option<&str>| serde_json::to_string(&text).expect("a string serialises");
    format!(
        r#"{{"kind":"check","partner_said":{},"learner_wrote":{}}}"#,
        quote(partner_said),
        quote(Some(learner_wrote))
    )
}

/// The Tutor's request to explain the changes its last correction made.
pub fn explain_request(changes: &[Change]) -> String {
    let changes: Vec<_> =
        changes.iter().map(|change| json!({ "original": change.original, "suggestion": change.suggestion })).collect();
    json!({ "kind": "explain", "changes": changes }).to_string()
}

/// The Tutor's request to translate a phrase.
pub fn help_request(english: &str) -> String {
    json!({ "kind": "help", "english": english }).to_string()
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;
