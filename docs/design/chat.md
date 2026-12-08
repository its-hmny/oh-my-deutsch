# Conversation (text chat): design

Status: agreed with the owner on 2026-11-30 and built the same day on the
`design/chat` branch. [Implementation notes](#implementation-notes) lists the
spike results and where the build differs from the first draft.

The learner chats with Claude **in German** about a topic. Every learner message
gets two things:

1. a **reply** in German that keeps the conversation going, and
2. **feedback** on the learner's message: errors underlined, with a correction,
   a naturalness suggestion where useful, and a short explanation.

Anthropic models only, through the **Claude Code CLI** (`claude`) in its
stream-json mode. No SDK and no direct HTTP calls. A separate thread designs a
voice version (speech in, speech out) on top of the same engine; see
[Reuse by the voice feature](#reuse-by-the-voice-feature).

## Decisions

| Topic | Decision |
| --- | --- |
| Reply vs. feedback | Two roles, each its own long-lived `claude` process: the **Partner** converses, the **Tutor** corrects. |
| Models | Sonnet (`--model sonnet`) for both roles. Cost is not a concern for this personal app, so there are no budget guards. |
| Auth | The owner's Claude Code subscription (enterprise-managed OAuth login). No API key, so `--bare` is out; the lockdown uses the flags listed below. Usage limits are shown, not dollar amounts. |
| Strictness | Real errors (red) plus naturalness suggestions (amber). |
| Explanation language | German, with a "show in English" toggle. The Tutor returns both languages, so the toggle needs no extra call. |
| English help | A "Wie sagt man…?" box in the Feedback panel: type English, get German. Answered by the Tutor, so the Partner stays fully German. |
| Modes (all in v1) | Free chat, topic chat, role-play, topic of the day. |
| Scenarios and topics | Hand-curated TOML in `content/chat/`. Topic of the day is picked from it by date. |
| History | Every chat is kept until deleted, and can be resumed. |
| Resume | Store each process's Claude Code `session_id` in SQLite and resume with `claude --resume <id>`. Re-seed from the transcript only if that fails. |
| Mistakes → drills | Manual: an issue card offers "Practise in drill" when its word is in a drill. Nothing is recorded on its own. |
| Navigation | A new sidebar section, **Conversation**, after Lessons and Drills. |
| CLI missing | One calm message: "Sorry, Claude Code isn't available on this computer." |

## UX

### Layout

The Conversation pane has three states:

1. **Start screen:** a new-chat form (level, mode, topic) above the list of past
   chats.
2. **Chat screen:** the chat column, with a Feedback panel on the right.
3. **Unavailable:** the one-line "Claude Code isn't available" message, when the
   binary can't be found.

The chat column uses GPUI Kit's `MessageScroller` (virtualised, follows the tail,
"jump to latest" button) with `Message` and `Bubble`. The Partner is on the left
and the learner on the right. The Partner speaks first, so a new chat never
opens blank. Its reply streams in token by token, with a caret while it streams.

Input is a multi-line `Input` at the bottom. **Enter** sends, **Shift-Enter**
adds a line break, **Esc** stops a streaming reply. The input stays enabled
while the Partner replies; a message sent meanwhile is queued and goes out
next.

### Inline corrections

- Once the Tutor's feedback arrives, the learner's bubble re-renders with
  **wavy underlines** on each issue: `danger` colour for errors, `warning` for
  suggestions. This uses GPUI's `StyledText`/`InteractiveText` with underline
  highlights on character ranges.
- Below the bubble, a small verdict line: "✓ Perfekt" (success), "2
  suggestions" (warning) or "3 errors" (danger). While the Tutor is still
  working it reads "Checking…".
- **Hovering** an underline opens a `HoverCard`: `original → suggestion`, the
  category, and the one-line explanation.
- **Clicking** a bubble or an underline selects that message in the Feedback
  panel.

### Feedback panel

A fixed-width column on the right. It shows the selected learner message, or the
latest one when none is selected. It follows the drill kit's visual language:

- a `verdict`-style heading, with the same icon and colour scheme as the drills;
- one card per issue (`details`/`detail` style): `original → suggestion`,
  category tag, severity colour, explanation;
- **Corrected:** the full corrected sentence, and **Natürlicher:** a more
  natural phrasing when the Tutor has one;
- an **English** switch in the panel header that swaps every explanation and
  category label to English. The choice holds for every chat while the app
  runs;
- **Practise in drill** on a card whose `lemma` is a key in `nouns.toml`
  (article, gender and plural issues) or `irregular_verbs.toml` (verb-form and
  auxiliary issues). It opens that drill in a short session that contains this
  item first;
- at the bottom, the **Wie sagt man…?** box. The learner types English ("How do
  I say 'I'm allergic to nuts'?") and gets the German, with a short note. Help
  answers are listed in the panel and kept in the history, but never sent to the
  Partner.

The panel reuses the generic parts of `src/ui/drills/kit.rs` (`verdict`,
`details`, `detail`, `kbd`). Moving those parts to a shared `src/ui/kit.rs` is
proposed in [Proposed shared changes](#proposed-shared-changes).

### Starting a chat

- **Level:** A1–B2. The default is the highest level with lesson progress, or
  A1.
- **Mode:**
  - **Free chat:** the Partner opens with a friendly question and follows the
    learner wherever they go.
  - **Topic:** pick a topic card. The cards come from the lesson units'
    vocabulary and conversation lessons (Familie, Essen & Trinken, Tagesablauf,
    Hobbys…).
  - **Role-play:** pick a scenario card (Im Café, Beim Arzt, Wohnungsbesichtigung…).
    The Partner plays a role, and the learner has a goal shown at the top of
    the chat ("Bestell einen Kaffee und ein Stück Kuchen und bezahle.").
  - **Topic of the day:** one topic or scenario picked by date at the chosen
    level. The same choice holds all day.
- **Focus on my recurring mistakes:** checkboxes for the learner's top three
  issue categories from the last 14 days, all ticked by default. Ticked ones go
  into the Partner prompt (see [Prompts](#prompts)).
- **Start** (Enter).

### History

Below the start form, **Recent** lists past chats, newest first: title, mode and
level, date, number of turns, number of issues. Each row can **Resume** or
**Delete** (with a confirmation). The title is the topic or scenario name; free
chats are titled from the first Partner line.

### Error states

Errors are shown in the chat column as an `Alert` above the input. Chats are
saved as they go, so no error loses work.

| Situation | What the learner sees |
| --- | --- |
| CLI not found | The pane shows only: "Claude Code isn't installed. Install it from claude.ai/code." with *Check again* and *Open Settings* (Settings › Providers). |
| CLI didn't start | The same, with "Claude Code didn't start (<reason>)." |
| Not logged in | Start screen: "Claude Code isn't signed in. Run `claude auth login` in a terminal. Then come back here." In a chat: "… Then retry." |
| Usage limit reached | "Usage limit reached. Resets at 18:40." Sending is disabled until then. |
| API retrying | "Retrying…" under the streaming bubble. No alert. |
| Partner turn failed | The bubble shows "Couldn't get a reply · Retry". |
| Tutor failed | The verdict line shows "Feedback unavailable · Retry". The reply is unaffected. |

### Mockups

Chat screen:

```
┌ Sidebar ─┬───────────────────────────────────────────────────────────┬─ Feedback ─────────── [EN] ┐
│ Lessons  │ Im Café · A1 · Role-play                        [New chat]│ ✕ 1 error                  │
│ Drills   │ Ziel: Bestell einen Kaffee und ein Stück Kuchen.          │ ────────────────────────── │
│▸Convers. │───────────────────────────────────────────────────────────│ ┌ ein → einen ──── Kasus ┐ │
│          │  ┌──────────────────────────────────────┐                 │ │ „möchten“ braucht den  │ │
│          │  │ Guten Tag! Was darf ich Ihnen        │                 │ │ Akkusativ: der Kaffee →│ │
│          │  │ bringen?                             │                 │ │ einen Kaffee.          │ │
│          │  └──────────────────────────────────────┘                 │ │      [Practise in drill]│ │
│          │                  ┌──────────────────────────────────────┐ │ └────────────────────────┘ │
│          │                  │ Ich möchte ein Kaffee, bitte.        │ │ Corrected                  │
│          │                  │            ~~~                       │ │ Ich möchte einen Kaffee,   │
│          │                  └──────────────────────────────────────┘ │ bitte.                     │
│          │                                               ✕ 1 error   │                            │
│          │  ┌──────────────────────────────────────┐                 │                            │
│          │  │ Gern! Möchten Sie auch ein Stück     │                 │ ────────────────────────── │
│          │  │ Kuchen dazu?▍                        │                 │ Wie sagt man…?             │
│          │  └──────────────────────────────────────┘                 │ ┌────────────────────────┐ │
│          │───────────────────────────────────────────────────────────│ │ "with oat milk"        │ │
│          │ ┌───────────────────────────────────────────┐             │ └────────────────────────┘ │
│          │ │ Schreib auf Deutsch…                      │ [Send ⏎]    │ mit Hafermilch             │
│          │ └───────────────────────────────────────────┘             │                            │
└──────────┴───────────────────────────────────────────────────────────┴────────────────────────────┘
```

Hover card on an underline:

```
   Ich möchte ein Kaffee, bitte.
              ~~~
         ┌──────────────────────────────┐
         │ ein → einen           Kasus  │
         │ „möchten“ braucht den        │
         │ Akkusativ.                   │
         └──────────────────────────────┘
```

Start screen:

```
┌──────────────────────────────────────────────────────────────┐
│ New conversation                                             │
│ Level   [ A1 ● ][ A2 ][ B1 ][ B2 ]                           │
│ Mode    ( Free chat ) ( Topic ) ( Role-play ) ( Of the day ) │
│ Topic                                                        │
│  ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐         │
│  │ Familie  │ │ Essen &  │ │ Tages-   │ │ Hobbys & │  …      │
│  │          │ │ Trinken  │ │ ablauf   │ │ Freizeit │         │
│  └──────────┘ └──────────┘ └──────────┘ └──────────┘         │
│ Focus on   ☑ Hilfsverb (sein/haben)  ☑ Akkusativ  ☑ Wortstel.│
│                                                [ Start ⏎ ]   │
├──────────────────────────────────────────────────────────────┤
│ Recent                                                       │
│  Im Café · Role-play · A1 · today · 12 turns · 5 issues      │
│                                          [Resume] [Delete]   │
│  Meine Familie · Topic · A1 · Nov 27 · 8 turns · 2 issues    │
│                                          [Resume] [Delete]   │
└──────────────────────────────────────────────────────────────┘
```

Unavailable and usage limit:

```
┌──────────────────────────────────────────────┐   ┌───────────────────────────────────────────────┐
│                                              │   │ ⓘ Usage limit reached. Resets at 18:40.       │
│  Sorry, Claude Code isn't available on this  │   └───────────────────────────────────────────────┘
│  computer.                                   │
│                                              │
└──────────────────────────────────────────────┘
```

## Architecture

### Why two roles

Ways to get a reply and corrections out of each turn:

| Option | Reply streaming | Corrections | Verdict |
| --- | --- | --- | --- |
| One call, JSON described in the prompt | Poor: the reply is inside JSON | Unvalidated, sometimes malformed | No |
| One call with `--json-schema` | Poor: structured output arrives through an internal tool, as `input_json_delta`, not `text_delta` | Validated | No |
| One call, reply text then a `<corrections>` JSON trailer | Good | Unvalidated; a persona prompt that also teaches does both worse | Fallback only |
| Custom tool through an MCP server | Good | Validated | No: the app would have to host an MCP server |
| **Two roles: Partner and Tutor** | **Good:** plain `text_delta` | **Validated** with `--json-schema` | **Chosen** |

Two roles keep each prompt focused, stream the reply as plain text (which the
voice feature needs for text-to-speech), and validate the feedback against a
schema, with the CLI retrying invalid output itself. The extra cost of the
second process doesn't matter here.

### Module layout

```
content/chat/
  topics.toml        # topic cards for Topic mode and topic of the day
  scenarios.toml     # role-play scenarios
src/chat/            # the engine: no GPUI views, no SQL
  mod.rs             # Conversation, ChatConfig, Mode, ChatEvent, ChatError; topic of the day
  process.rs         # Process: spawn the CLI, write JSON lines, read stdout
  provider/          # Provider trait, ProviderSettings, Health, Backend; one module per provider
    claude/          # Claude Code: find the binary, auth check, arguments, stream-json → ProviderEvent
      protocol.rs    # serde types for the stream-json messages we use
  prompts.rs         # Partner and Tutor system prompts, the Tutor JSON schema
  feedback.rs        # Feedback, Issue, Category, Help; locating issue spans in the text
  transcript.rs      # Transcript: a chat's messages, applying events, saving them to the Store
src/ui/kit.rs        # shared with the drills: kbd, judgement, details, detail
src/ui/chat/         # GPUI views
  mod.rs             # ChatPane: start screen, history, unavailable state; ChatSettings
  kit.rs             # shared with VoiceView: event pump, title row, alerts, retry lines
  conversation/      # ConversationView: chat column, composer, Feedback panel, help box
  feedback.rs        # underlined learner text, verdicts, issue cards, drill links
```

Dependency direction follows the rest of the app: `ui → chat`, `ui → store`,
`chat → content` (topics and scenarios). `chat` never imports `ui`; only
`chat::transcript` imports `store`, to persist what the engine reports, the
same way `practice::session` drives the `Store` for drill views.

### Crates

GPUI doesn't run a tokio runtime. The engine uses plain `std::process` with
one reader thread per process, and sends its events over an `async-channel`
that the view awaits in a `cx.spawn` task. `serde_json` handles the protocol.
Both crates were already in `Cargo.lock` through GPUI, so they add no compile
time. (The first draft said `smol`; a blocking reader thread turned out
simpler, and `async-channel` is all of `smol` that's needed.)

### Engine API

```rust
pub struct ChatConfig {
    pub level: Level,
    pub mode: Mode,                       // Free | Topic(&Topic) | RolePlay(&Scenario)
    pub focus: Vec<Category>,             // recurring mistakes to steer towards
    pub spoken: bool,                     // true for the voice feature
    pub sessions: SessionIds,             // partner + tutor session ids to resume
    pub history: Vec<(Speaker, String)>,  // seeds a fresh Partner session if resume fails
}

impl Conversation {
    pub fn start(backend: &Backend, config: &ChatConfig) -> Result<(Conversation, Receiver<ChatEvent>), ChatError>;
    pub fn open(&mut self) -> TurnId;                                  // Partner's opening line
    pub fn send(&mut self, partner_said: Option<&str>, text: &str) -> TurnId;  // both roles
    pub fn reply(&mut self, text: &str) -> TurnId;                     // Partner only (retry)
    pub fn check(&mut self, partner_said: Option<&str>, text: &str) -> TurnId; // Tutor only (retry)
    pub fn ask_help(&mut self, english: &str) -> TurnId;               // Tutor only
    pub fn interrupt(&self);                                           // stop the streaming reply
    pub fn is_replying(&self) -> bool;
}

pub enum ChatEvent {
    Session { role: Role, id: String },           // store it for --resume
    ReplyDelta { turn: TurnId, text: String },
    ReplyDone { turn: TurnId, text: String },     // also after an interrupt, with the partial text
    Feedback { turn: TurnId, feedback: Feedback },
    Help { turn: TurnId, help: Help },
    TurnFailed { turn: TurnId, role: Role, error: ChatError },
    Status(Status),                               // Ok, Retrying, RateLimited { resets_at }
}

pub enum ChatError { CliMissing, NotLoggedIn, RateLimited { resets_at: Option<i64> }, Overloaded, ProcessExited, Failed(String) }
```

Retries get a fresh turn id, so a message loaded from history can be retried
too. Dropping the `Conversation` kills both processes; if the app quits
without dropping it, the CLI exits on its own when stdin closes.

The opening line is the Partner's reply to a synthetic first message that the
engine sends on start (on a new chat only), so it streams like any other turn.

### Providers

The engine doesn't know which CLI it runs. A `Provider` (`src/chat/provider/`)
finds and checks its CLI, builds the arguments for a role (`RoleSpec`: system
prompt, optional JSON schema, whether to stream), writes stdin lines, and turns
each stdout line into a `ProviderEvent` (`Started`, `Retrying`, `TextDelta`,
`Error`, `TurnEnd`). `RoleProcess` does the queueing, respawning and resume
fallback the same way for every provider. A `Backend` is a provider plus its
`ProviderSettings` (model, effort, a hand-picked binary); a conversation keeps
the backend it started with.

Claude Code is the only provider. Another one is a module implementing
`Provider` plus a line in `provider::all()`. Session ids are the provider's own
and aren't stored with the provider yet; a new provider must end a turn it
can't resume without `Started`, so the engine reseeds it from the history like
a lost session.

### The CLI process

Both roles spawn the same command with role-specific additions:

```
claude -p --verbose
  --output-format stream-json --input-format stream-json
  --model sonnet --effort low
  --system-prompt "<role prompt>"
  --tools "" --strict-mcp-config --disable-slash-commands --safe-mode
  --permission-mode dontAsk --permission-prompts none
  [--include-partial-messages]      # Partner only: token streaming
  [--json-schema '<schema>']        # Tutor only
  [--resume <session_id>]           # when reopening a chat
cwd: ~/Library/Application Support/oh-my-deutsch/chat/   (empty directory)
```

- `--system-prompt` **replaces** Claude Code's coding-agent prompt.
- `--tools ""`, `--strict-mcp-config` with no config, `--disable-slash-commands`
  and `--safe-mode` remove all tools, MCP servers, skills, hooks, plugins and
  CLAUDE.md. Managed (policy) settings still apply, which is fine.
- `--permission-mode dontAsk --permission-prompts none` means nothing can ever
  wait for a permission answer.
- The empty working directory keeps these sessions apart from coding sessions:
  they're stored under `~/.claude/projects/<slug of that dir>/`.
- `--bare` would be a tidier lockdown but only accepts `ANTHROPIC_API_KEY`,
  never the subscription login.
- The owner's shell alias for `claude` doesn't apply to a spawned process.

**Finding the binary.** A binary chosen in Settings › Providers wins. Otherwise,
since an app launched from Finder or a desktop launcher doesn't get the shell's `PATH`, try in order:
`claude` on the inherited `PATH`, `/opt/homebrew/bin/claude`,
`/usr/local/bin/claude`, `~/.local/bin/claude`, `~/.claude/local/claude`. On
Windows only `claude.exe` counts, on `PATH` or in `%USERPROFILE%\.local\bin`
(the native installer): npm's `claude.cmd` runs through `cmd.exe`, which can't
pass the multi-line system prompts. If nothing is found, `ChatError::CliMissing`
and the pane shows the unavailable message.

**Health check.** At launch, `ProviderStatus` (`src/ui/providers.rs`, shared by
Conversation, Voice and Settings) runs `claude --version` and
`claude auth status --json` off the UI thread; both are read only and cost
nothing. The result is `Ready`, `NotInstalled`, `SignedOut` or `Broken`. It runs
again on *Check again*, after the location changes, after a restore, and when
the learner opens Conversation or Voice while the last check wasn't `Ready`.
A wrapper script may print its own version first, so the line ending in
`(Claude Code)` wins.

**Settings › Providers.** One section per provider: Status (with *Check
again*), Location (found automatically, or *Choose…* by hand and *Use detected*
to go back), Model (Sonnet, Opus, Haiku) and Effort (Low, Medium, High). They're
saved as JSON in the `settings` table under `provider.<id>`. A new chat reads
them when it starts; an open chat keeps the ones it started with. There's no
on/off switch while there's only one provider; `ProviderSettings::enabled` is
there for when a second one arrives.

**Protocol subset** (`provider/claude/protocol.rs`, modelled on `sdk.d.ts` in
`@anthropic-ai/claude-agent-sdk` 0.3.x). Unknown message types and fields are
ignored, so newer CLIs keep working.

| Direction | Message | Used for |
| --- | --- | --- |
| stdin | `{"type":"user","message":{"role":"user","content":"…"}}` | Every learner turn and help request. |
| stdin | `{"type":"control_request","request_id":"…","request":{"subtype":"interrupt"}}` | Esc. The CLI answers with a `control_response`, then ends the turn with `error_during_execution`; the engine reports the partial text as `ReplyDone`. |
| stdout | `system` / `init` | `session_id` (stored for resume), `claude_code_version`. |
| stdout | `stream_event` with `content_block_delta` / `text_delta` | `ReplyDelta` (Partner). `thinking_delta` is ignored. |
| stdout | `assistant` | Its `error` field: `authentication_failed`, `rate_limit`, `overloaded`, `billing_error`, `model_not_found`… |
| stdout | `result` | End of turn. `subtype: success` with `result` (Partner text) or `structured_output` (Tutor). Error subtypes, including `error_max_structured_output_retries`, fail the turn. |
| stdout | `rate_limit_event` | `status: rejected` with `resetsAt` → `Status::RateLimited`. |
| stdout | `system` / `api_retry` | `Status::Retrying`. |

**Ordering.** Each process handles one turn at a time. The engine keeps a FIFO of
pending turn ids per process and matches each `result` to the oldest one. A
message sent while the Partner is still replying is written to stdin straight
away; the CLI queues it.

**Process death.** EOF on stdout or a non-zero exit fails the in-flight turn
(`ProcessExited`) and respawns the process with `--resume <session_id>`, so the
next turn has its memory.

### A turn

```
learner presses Enter
  ├─▶ Partner stdin: learner text
  │       stream_event text_delta …  ─▶ ReplyDelta …
  │       result (success)           ─▶ ReplyDone
  └─▶ Tutor stdin: {"kind":"check", "partner_said": <previous Partner line>, "learner_wrote": <text>}
          result.structured_output   ─▶ Feedback

view: saves the learner turn on send, the reply on ReplyDone, the issues on Feedback
```

The Tutor keeps its own session, so it also remembers the learner's earlier
messages. That helps with references ("er" = the brother mentioned two turns
ago) and with not repeating the same note every turn.

### Prompts

Prompts live in `prompts.rs` as German text. Each role gets one system prompt
built from the `ChatConfig`.

**Partner:**

- Persona: a friendly native speaker; in role-play, the scenario's role and
  setting.
- Level discipline: vocabulary and grammar the learner can follow at the CEFR
  level. A1 means short sentences, present tense, simple Perfekt, everyday
  words.
- Always German. If the learner writes English, reply in simple German and
  carry on.
- **Never correct the learner.** Feedback is someone else's job. Natural
  recasting (using the right form in the reply) is allowed.
- Keep the conversation going: end most replies with a question or a prompt to
  act. 1–3 sentences per reply.
- Focus categories: "Steer the conversation so the learner gets to practise
  these structures: …". For example, ask about yesterday when the focus is the
  Perfekt auxiliary.
- Role-play: the learner's goal; wrap up politely once it's reached.
- `spoken: true`: no markdown, no emoji, no lists, short sentences.

**Tutor:**

- Role: a precise German teacher who only checks the learner's text and never
  converses.
- Flag real errors as `error` and unnatural but correct phrasing as
  `suggestion`. Don't flag what's correct. Don't rewrite the learner's style
  when it's fine.
- Level-aware explanations, in German at the learner's level, with an English
  version.
- `original` must be an exact substring of the learner's text.
- Help requests (`kind: help`): give natural German for the English phrase, at
  the learner's level, with an optional short note.
- `spoken: true`: the text is transcribed speech, so ignore punctuation,
  capitalisation and obvious transcription slips.

### The Tutor's output schema

One schema covers both request kinds, passed with `--json-schema`:

```jsonc
{
  "kind": "feedback" | "help",
  // kind = feedback
  "verdict": "perfect" | "suggestions" | "errors",
  "corrected": "Ich möchte einen Kaffee, bitte.",   // the whole message, corrected
  "natural": "Einen Kaffee, bitte.",               // optional: how a native would say it
  "issues": [{
    "original": "ein",                             // exact substring of the learner's text
    "suggestion": "einen",
    "category": "article" | "gender" | "plural" | "case" | "verb_form" | "auxiliary"
              | "conjugation" | "word_order" | "agreement" | "preposition" | "spelling"
              | "capitalisation" | "vocabulary" | "style",
    "severity": "error" | "suggestion",
    "explanation_de": "„möchten“ braucht den Akkusativ: der Kaffee → einen Kaffee.",
    "explanation_en": "„möchten“ takes the accusative: der Kaffee → einen Kaffee.",
    "lemma": "Kaffee"                              // optional: dictionary form, for drill links
  }],
  // kind = help
  "german": "Ich bin allergisch gegen Nüsse.",
  "note_de": "…", "note_en": "…"                   // optional
}
```

**Locating spans.** The model is unreliable with character offsets, so
`feedback.rs` finds each `original` in the learner's text itself: an exact
search starting after the previous issue's match, then a case-insensitive one.
An issue that can't be found is still listed in the panel, just not underlined.
`original` values with `…` (discontinuous, like `habe … gegangen`) underline
each part.

### Errors and retries

| Cause | Detected by | `ChatError` / `Status` |
| --- | --- | --- |
| Binary not found | path search, or spawn returns `NotFound` | `CliMissing` |
| Not logged in | `claude auth status --json`; `assistant.error = authentication_failed` | `NotLoggedIn` |
| Usage limit | `rate_limit_event` with `status: rejected`; `assistant.error = rate_limit` | `RateLimited { resets_at }` |
| Transient API trouble | `system/api_retry` | `Status::Retrying` (the CLI retries) |
| Overloaded after retries | `assistant.error = overloaded` / `server_error` | `Overloaded` |
| Process died | EOF or non-zero exit | `ProcessExited`, then respawn with `--resume` |
| Bad Tutor output | `result` subtype `error_max_structured_output_retries`, or JSON that doesn't parse into `Feedback` | `Invalid` |

Retry resends the same text to the same role. Retrying the Partner is the only
way to get a second reply to the same message, so the failed bubble is replaced
rather than duplicated.

### Latency

- Both processes start as soon as a chat opens or resumes, which hides the CLI's
  1–2 s startup.
- The Partner's first token usually arrives in about a second. The Tutor runs
  in parallel and usually finishes around when the reply does.
- Claude Code applies prompt caching on its own; the system prompts are short
  and stable.
- `--effort low` keeps thinking short. Both roles need little reasoning, and
  the Tutor's accuracy comes from Sonnet, not long thinking.

## Persistence

### Resuming a chat

Each conversation stores the `session_id` of its Partner and its Tutor, taken
from the `system/init` message. Resume spawns both processes with
`--resume <id>` and the same flags. The CLI restores each session's memory, so
the Partner and the Tutor continue exactly where they left off.

**Fallback.** If a resume fails (the session file is gone, e.g. after
`claude purge`, or it's on another machine), start fresh sessions. Seed the
Partner's system prompt with a "Bisheriges Gespräch" block holding the last 20
turns from SQLite, and give the Tutor nothing. Then store the new session ids.

The transcript in SQLite stays the source of truth for the UI. Claude Code's
own session files only give the model its memory.

### Tables

Proposed for `store/`, which is owned by the coordinator:

```sql
CREATE TABLE conversations (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  mode TEXT NOT NULL,                -- free | topic | role_play | of_the_day
  topic TEXT,                        -- topic or scenario key, NULL for free chat
  level TEXT NOT NULL,               -- A1..B2
  partner_session TEXT,              -- Claude Code session ids, for --resume
  tutor_session TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE TABLE chat_turns (
  id INTEGER PRIMARY KEY,
  conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
  seq INTEGER NOT NULL,
  role TEXT NOT NULL,                -- learner | partner | help_question | help_answer
  text TEXT NOT NULL,
  feedback TEXT,                     -- learner turns: Tutor JSON (verdict, corrected, natural)
  at INTEGER NOT NULL
);
CREATE TABLE chat_issues (
  id INTEGER PRIMARY KEY,
  turn_id INTEGER NOT NULL REFERENCES chat_turns(id) ON DELETE CASCADE,
  original TEXT NOT NULL,
  suggestion TEXT NOT NULL,
  category TEXT NOT NULL,
  severity TEXT NOT NULL,            -- error | suggestion
  explanation_de TEXT NOT NULL,
  explanation_en TEXT NOT NULL,
  lemma TEXT,
  at INTEGER NOT NULL
);
```

`chat_issues` exists separately so recurring mistakes can be queried without
parsing JSON.

Proposed store methods:

- `create_conversation`, `set_sessions`, `append_turn`, `set_feedback`
  (writes the feedback JSON and the issues);
- `conversations()` for the Recent list (with turn and issue counts),
  `conversation_turns(id)`, `delete_conversation(id)`;
- `top_issue_categories(since, limit)` for the focus checkboxes;
- `set_chat_turn_text` fills in a Partner reply once it's complete (the row is
  created empty when the reply starts, so the order on disk matches the
  screen).

Help answers are stored as JSON (`german`, `note_de`, `note_en`) in
`chat_turns` with the role `help_answer`, right after their `help_question`.

### Recurring mistakes

- **Focus:** `top_issue_categories(now - 14 days, 3)` pre-fills the start
  screen's focus checkboxes. Ticked categories go into the Partner prompt.
- **Drills (manual):** "Practise in drill" appears on an issue card when its
  `lemma` is a key in a drill file and the category fits:
  - `article`, `gender`, `plural` → Articles drill (`nouns.toml`, key `word`);
  - `verb_form`, `auxiliary` → Irregular verbs (`irregular_verbs.toml`, key
    `infinitive`).

  The button opens that drill with the item first in the session. Nothing is
  written to the Leitner tables unless the learner then answers it in the drill.
- **Stats (later):** a `chat_stats()` query could feed a line on the Drills or
  a future stats screen ("This week: 34 messages, 21 perfect; most common:
  Akkusativ"). Not built yet.

## Content: topics and scenarios

Hand-curated, embedded like the drill files, and owned by the coordinator. Same
conventions: one inline table per line, `#` group headings, a comment block
documenting the fields, `key` is the identifier stored in `conversations.topic`
(never rename).

`content/chat/topics.toml`, top-level array `topics`:

```toml
{ key = "familie", title = "Meine Familie", level = "A1", lesson = "02-menschen-und-dinge/02-die-familie", opener = "Erzähl mir von deiner Familie!" },
```

| Field | Notes |
| --- | --- |
| `key` | Identifier. |
| `title` | Card title. |
| `level` | Lowest level the topic suits. |
| `lesson` | Optional lesson path, to suggest topics from lesson progress. |
| `opener` | Optional hint for the Partner's first line. |

`content/chat/scenarios.toml`, top-level array `scenarios`:

```toml
{ key = "cafe", title = "Im Café", level = "A1", setting = "Ein Café in Berlin, am Vormittag.", partner_role = "Kellner(in), freundlich, siezt", learner_goal = "Bestell einen Kaffee und ein Stück Kuchen und bezahle.", lesson = "04-essen-und-trinken/05-im-cafe-und-restaurant" },
```

| Field | Notes |
| --- | --- |
| `key`, `title`, `level`, `lesson` | As for topics. |
| `setting` | Where and when, given to the Partner. |
| `partner_role` | Who the Partner plays, including du/Sie. |
| `learner_goal` | Shown to the learner; the Partner wraps up once it's reached. |

**Topic of the day:** take all topics and scenarios at or below the chosen
level, sort them by key, and pick the entry at index
`days_since_epoch % count`. The pick is stable all day and needs no storage.

Starter set: about 12 topics from the A1 units' V/C lessons, and about 10
scenarios (Café, Supermarkt, Restaurant, Beim Arzt, Am Bahnhof,
Wohnungsbesichtigung, Neue Kollegen, Im Hotel, Nach dem Weg fragen, Telefonat
mit der Vermieterin).

## Reuse by the voice feature

The voice feature (speech-to-text → LLM → text-to-speech) builds on `src/chat/`
without changes:

- **Engine:** `Conversation::start` with `spoken: true`. The Partner prompt
  switches to short spoken sentences with no markdown or emoji. The Tutor
  treats input as transcribed speech and ignores punctuation, capitalisation and
  transcription slips.
- **Streaming:** `ReplyDelta` feeds a sentence splitter that hands each complete
  sentence to TTS, so speech starts before the reply is finished.
  `interrupt()` handles barge-in (the learner talks over the Partner).
- **Feedback:** the Tutor runs the same way. Voice can show the Feedback panel
  next to its transcript, or collect issues for an end-of-chat review.
- **Persistence:** the same tables. A `spoken` flag on `conversations` (or a
  `voice` mode) would distinguish voice chats in Recent, if the voice thread
  wants that.
- **UI pieces:** the Feedback panel and the issue hover card in
  `src/ui/chat/feedback.rs` take a `Feedback` value and don't depend on the
  chat column.
- **Not shared:** audio capture, STT, TTS and the voice screen. GPUI Kit has a
  `speech` module (`gpui-component/src/speech/`) that's worth a look.

## Shared changes

The owner asked this thread to make the shared changes too, for the
coordinator to cherry-pick. They are all on `design/chat`:

1. **Dependencies:** `async-channel` and `serde_json` in `Cargo.toml`.
2. **Store:** the three tables and the methods in [Tables](#tables), with a
   unit test.
3. **Content:** `content/chat/topics.toml` (12 topics) and `scenarios.toml`
   (11 scenarios), `content::Topic` / `Scenario`, `content::get().topics` /
   `.scenarios`, `Content::topic` / `scenario`, `Level::ALL` / `Level::parse`,
   and a test that keys are unique and lesson links exist. Content parse errors
   now name the path relative to `content/`.
4. **Navigation:** a `Conversation` section in `app.rs` (icon `Bot`, as GPUI
   Kit has no chat icon), holding the `ChatPane`; `main.rs` calls
   `ui::chat::init`.
5. **Shared kit:** `src/ui/kit.rs` holds `kbd`, `judgement`, `details` and
   `detail`; `src/ui/drills/kit.rs` re-exports them and its `verdict` uses
   `judgement`. `detail` now takes any `Into<SharedString>` label.
6. **Drill deep link:** `Session::put_first(key)`, and
   `DrillsPane::open_with_item(drill, key, …)`, which pins the item in a small
   `PinnedItem` global that each drill's `start_session` takes. That's a
   three-line change in each drill view.
7. **Docs:** ARCHITECTURE.md and the README status list.

## Implementation notes

### Spike results (2026-11-30, `claude` 2.1.311)

- `--json-schema` applies to **every** turn of a multi-turn stream-json
  session. Each result carries `structured_output` (and the same JSON as a
  string in `result`). The CLI produces it through a `StructuredOutput` tool,
  so the Tutor's output doesn't stream.
- `--resume <id>` works with the lockdown flags and restores the session's
  memory.
- A missing session (`--resume` with an unknown id) prints `No conversation
  found…` to stderr, emits a `result` with `error_during_execution` **before
  any `system/init`**, and exits 1. The engine treats "result before init on a
  resumed process" as a failed resume and re-seeds.
- The interrupt `control_request` works without an `initialize` request.
- `system/init` arrives once per turn, after the first user message, not at
  process start.
- `claude auth status --json` returns `{"loggedIn": true, …}`.
- The owner's enterprise setup authenticates through an `apiKeyHelper`, which
  `--safe-mode` keeps working.

### Verified in a real window

Run in an offscreen harness against the live CLI: start screen, topic chat,
streaming reply, Tutor feedback with wavy underlines (including a split phrase
`habe … gefahren`), suggestions in amber, the English switch, a "Wie sagt
man…?" answer, "Practise in drill" opening the Irregular verbs drill with
*fahren* first, the Recent list with recurring-mistake focus, and resuming a
chat with the Partner remembering earlier turns.

Not exercised in the UI: **Esc** on a streaming reply (replies were too short
to catch mid-stream; the interrupt itself was verified in the spike), the
usage-limit and not-signed-in banners, and the "isn't available" screen.

### Differences from the first draft

- `async-channel` and a reader thread instead of `smol`.
- No kill-after-2-seconds fallback for an interrupt; the CLI answers interrupts
  promptly.
- The EN toggle is a `Switch` labelled "English", so its state is visible.
- `chat_stats()` isn't built.
