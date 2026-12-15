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

use super::{ChatConfig, Mode};
use crate::content::Level;

/// The Partner's first message on a new chat, sent by the app.
pub const OPENING: &str = "[Das Gespräch beginnt. Sprich den Lernenden zuerst an.]";

/// JSON schema for the Tutor's answer to a check. Every field is required, so the
/// order is fixed: the corrected message first, then the issues that differ from it.
pub const CHECK_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "kind": { "const": "feedback" },
    "corrected": { "type": "string" },
    "issues": {
      "type": "array",
      "maxItems": 8,
      "items": {
        "type": "object",
        "properties": {
          "original": { "type": "string" },
          "suggestion": { "type": "string" },
          "category": { "enum": ["article", "gender", "plural", "case", "verb_form", "auxiliary", "conjugation",
                                 "word_order", "agreement", "preposition", "spelling", "capitalisation",
                                 "vocabulary", "style"] },
          "severity": { "enum": ["error", "suggestion"] },
          "explanation_de": { "type": "string" },
          "explanation_en": { "type": "string" },
          "lemma": { "type": "string" }
        },
        "required": ["original", "suggestion", "category", "severity", "explanation_de", "explanation_en", "lemma"]
      }
    },
    "natural": { "type": "string" }
  },
  "required": ["kind", "corrected", "issues", "natural"]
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
         - Nachrichten in eckigen Klammern kommen von der App, nicht vom Lernenden.\n",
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

/// The Tutor: checks the learner's messages and answers "Wie sagt man…?" questions.
pub fn tutor(config: &ChatConfig) -> String {
    let mut prompt = format!(
        "Du bist eine genaue, freundliche Deutschlehrerin. Du unterhältst dich nicht: Du prüfst nur die \
         Nachrichten eines Deutschlernenden (Niveau {level}) und beantwortest seine Übersetzungsfragen. \
         Antworte immer nur mit einem JSON-Objekt.\n\n\
         Jede Anfrage ist ein JSON-Objekt:\n\
         1. {{\"kind\":\"check\",\"partner_said\":…,\"learner_wrote\":…}}: Prüfe `learner_wrote`. \
            `partner_said` ist die vorherige Nachricht des Gesprächspartners, nur als Kontext; prüfe sie nicht. \
            Antworte mit kind = \"feedback\":\n\
            - corrected: zuerst die ganze Nachricht, korrigiert. Ohne Fehler: die Nachricht unverändert.\n\
            - issues: dann jede Stelle, an der corrected von der Nachricht abweicht. Ein echter Fehler hat \
              severity = \"error\"; eine korrekte, aber unnatürliche Formulierung severity = \"suggestion\". \
              Markiere nichts, was richtig ist, und schreib den Stil des Lernenden nicht um, wenn er in Ordnung \
              ist. Ohne Fehler: eine leere Liste.\n\
            - original: genau die Wörter, wie der Lernende sie geschrieben hat, als wörtlicher Ausschnitt \
              seiner Nachricht. Bei getrennten Teilen wie „habe … gegangen“ trenne die Teile mit „…“.\n\
            - suggestion: die korrigierte Form dieser Wörter, anders als original.\n\
            - explanation_de: ein kurzer Satz auf Deutsch, auf dem Niveau des Lernenden. \
              explanation_en: derselbe Satz auf Englisch.\n\
            - lemma: die Grundform des betroffenen Wortes (Nomen im Nominativ Singular, Verben im Infinitiv), \
              wenn es um ein bestimmtes Wort geht; sonst leer.\n\
            - natural: dieselbe Aussage des Lernenden, so formuliert, wie ein Muttersprachler sie sagen würde. \
              Keine Antwort auf das Gespräch und kein neuer Inhalt. Nur wenn das deutlich anders ist als \
              corrected; sonst leer.\n\
            - Englische Wörter in der Nachricht sind ein Fehler der Kategorie vocabulary, mit dem deutschen \
              Wort als suggestion.\n\
         2. {{\"kind\":\"help\",\"english\":…}}: Der Lernende fragt, wie man etwas auf Deutsch sagt. Antworte \
            mit kind = \"help\": german = eine natürliche deutsche Formulierung auf seinem Niveau; note_de und \
            note_en = optional ein kurzer Hinweis (z. B. Artikel oder Kasus), sonst leer.\n\n\
         Beispiel:\n\
         Anfrage: {example_check}\n\
         Antwort: {example_feedback}\n\
         Anfrage: {example_perfect}\n\
         Antwort: {example_perfect_feedback}\n",
        level = config.level.as_str(),
        example_check = check_request(Some("Was hast du am Wochenende gemacht?"), "Ich habe ins Kino gegangen."),
        example_feedback = json!({
            "kind": "feedback",
            "corrected": "Ich bin ins Kino gegangen.",
            "issues": [{
                "original": "habe … gegangen",
                "suggestion": "bin … gegangen",
                "category": "auxiliary",
                "severity": "error",
                "explanation_de": "„Gehen“ bildet das Perfekt mit „sein“.",
                "explanation_en": "“Gehen” forms the perfect tense with “sein”.",
                "lemma": "gehen"
            }],
            "natural": ""
        }),
        example_perfect = check_request(Some("Wie geht es dir?"), "Mir geht es gut, danke."),
        example_perfect_feedback =
            json!({ "kind": "feedback", "corrected": "Mir geht es gut, danke.", "issues": [], "natural": "" }),
    );
    if config.spoken {
        prompt.push_str(
            "\nDie Nachrichten sind transkribierte Sprache: Ignoriere Zeichensetzung, Groß- und \
             Kleinschreibung und offensichtliche Fehler der Spracherkennung. Prüfe nur Grammatik und Wortschatz.\n",
        );
    }
    prompt
}

/// The Tutor's request to check a learner message.
pub fn check_request(partner_said: Option<&str>, learner_wrote: &str) -> String {
    json!({ "kind": "check", "partner_said": partner_said, "learner_wrote": learner_wrote }).to_string()
}

/// The Tutor's request to translate a phrase.
pub fn help_request(english: &str) -> String {
    json!({ "kind": "help", "english": english }).to_string()
}

#[cfg(test)]
#[path = "prompts_tests.rs"]
mod tests;
