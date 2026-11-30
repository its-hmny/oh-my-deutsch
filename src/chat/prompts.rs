//! System prompts for the Partner and the Tutor, and the Tutor's output schema.
//!
//! The prompts are German, like the conversation. Messages in square brackets
//! come from the app, not the learner.

use std::fmt::Write as _;

use serde_json::json;

use super::{ChatConfig, Mode, Speaker};
use crate::content::Level;

/// The Partner's first message on a new chat, sent by the app.
pub const OPENING: &str = "[Das Gespräch beginnt. Sprich den Lernenden zuerst an.]";

/// How many earlier turns go into a re-seeded Partner prompt.
const SEED_TURNS: usize = 20;

/// JSON schema for the Tutor's output, passed with `--json-schema`.
pub const TUTOR_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "kind": { "enum": ["feedback", "help"] },
    "verdict": { "enum": ["perfect", "suggestions", "errors"] },
    "corrected": { "type": "string" },
    "natural": { "type": "string" },
    "issues": {
      "type": "array",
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
        "required": ["original", "suggestion", "category", "severity", "explanation_de", "explanation_en"]
      }
    },
    "german": { "type": "string" },
    "note_de": { "type": "string" },
    "note_en": { "type": "string" }
  },
  "required": ["kind"]
}"#;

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

    let seed = &config.history[config.history.len().saturating_sub(SEED_TURNS)..];
    if !seed.is_empty() {
        prompt.push_str("\nBisheriges Gespräch (mach genau dort weiter):\n");
        for (speaker, text) in seed {
            let who = match speaker {
                Speaker::Partner => "Du",
                Speaker::Learner => "Lernender",
            };
            let _ = writeln!(prompt, "{who}: {text}");
        }
    }
    prompt
}

/// The Tutor: checks the learner's messages and answers "Wie sagt man…?" questions.
pub fn tutor(config: &ChatConfig) -> String {
    let mut prompt = format!(
        "Du bist eine genaue, freundliche Deutschlehrerin. Du unterhältst dich nicht: Du prüfst nur die \
         Nachrichten eines Deutschlernenden (Niveau {level}) und beantwortest seine Übersetzungsfragen. \
         Antworte immer über das strukturierte Ausgabeformat.\n\n\
         Jede Anfrage ist ein JSON-Objekt:\n\
         1. {{\"kind\":\"check\",\"partner_said\":…,\"learner_wrote\":…}}: Prüfe `learner_wrote`. \
            `partner_said` ist die vorherige Nachricht des Gesprächspartners, nur als Kontext; prüfe sie nicht. \
            Antworte mit kind = \"feedback\":\n\
            - issues: jeder echte Fehler mit severity = \"error\"; korrekte, aber unnatürliche Formulierungen \
              mit severity = \"suggestion\". Markiere nichts, was richtig ist, und schreib den Stil des \
              Lernenden nicht um, wenn er in Ordnung ist.\n\
            - original: genau die Wörter, wie der Lernende sie geschrieben hat, als wörtlicher Ausschnitt \
              seiner Nachricht. Bei getrennten Teilen wie „habe … gegangen“ trenne die Teile mit „…“.\n\
            - suggestion: die korrigierte Form dieser Wörter.\n\
            - explanation_de: ein kurzer Satz auf Deutsch, auf dem Niveau des Lernenden. \
              explanation_en: derselbe Satz auf Englisch.\n\
            - lemma: die Grundform des betroffenen Wortes (Nomen im Nominativ Singular, Verben im Infinitiv), \
              wenn es um ein bestimmtes Wort geht.\n\
            - corrected: die ganze Nachricht, korrigiert. Ohne Fehler: die Nachricht unverändert.\n\
            - natural: dieselbe Aussage des Lernenden, so formuliert, wie ein Muttersprachler sie sagen würde. \
              Keine Antwort auf das Gespräch und kein neuer Inhalt. Nur wenn das deutlich anders ist als \
              corrected; sonst leer lassen.\n\
            - verdict: \"perfect\" ohne issues, \"errors\" bei mindestens einem Fehler, sonst \"suggestions\".\n\
            - Englische Wörter in der Nachricht sind ein Fehler der Kategorie vocabulary, mit dem deutschen \
              Wort als suggestion.\n\
         2. {{\"kind\":\"help\",\"english\":…}}: Der Lernende fragt, wie man etwas auf Deutsch sagt. Antworte \
            mit kind = \"help\": german = eine natürliche deutsche Formulierung auf seinem Niveau; note_de und \
            note_en = optional ein kurzer Hinweis (z. B. Artikel oder Kasus), sonst leer.\n",
        level = config.level.as_str()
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
mod tests {
    use super::*;
    use crate::chat::feedback::Category;

    #[test]
    fn schema_is_valid_json() {
        serde_json::from_str::<serde_json::Value>(TUTOR_SCHEMA).unwrap();
    }

    #[test]
    fn partner_prompt_includes_scenario_focus_and_seed() {
        let scenario = crate::content::get().scenario("cafe").unwrap();
        let config = ChatConfig {
            focus: vec![Category::Case],
            history: vec![(Speaker::Partner, "Was darf es sein?".into())],
            ..ChatConfig::new(Level::A1, Mode::RolePlay(scenario))
        };
        let prompt = partner(&config);
        assert!(prompt.contains(&scenario.learner_goal));
        assert!(prompt.contains("Akkusativ"));
        assert!(prompt.contains("Du: Was darf es sein?"));
    }
}
