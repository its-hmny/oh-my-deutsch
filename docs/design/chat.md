# Conversation (text chat): design

Status: agreed with the owner on 2026-11-30 and built the same day on the
`design/chat` branch, on Claude Code. Since 2026-12-15 (`desktop/local-model`)
it runs on a chat model on the learner's own computer instead; see
[The chat model](#the-chat-model). Since 2026-12-30 (`desktop/cloud-models`) a
cloud model can stand in for it, with the learner's own API key; see
[Cloud models](#cloud-models). [Implementation notes](#implementation-notes)
lists the spike results and where the build differs from the first draft.

The learner chats **in German** about a topic. Every learner message gets two
things:

1. a **reply** in German that keeps the conversation going, and
2. **feedback** on the learner's message: errors underlined, with a correction,
   a naturalness suggestion where useful, and a short explanation.

Both come from one open model, **Gemma 4 E4B** (Q4_0, about 4.6 GB), run in the
app's own process by llama.cpp, which is compiled into the app. The model file
is downloaded once, like the speech models; nothing else needs installing, and
nothing the learner writes leaves the computer. When chats outgrow a small model,
the learner can switch to Claude or ChatGPT in Settings › Chat model; then what
they write goes to that provider. A separate thread designs a
voice version (speech in, speech out) on top of the same engine; see
[Reuse by the voice feature](#reuse-by-the-voice-feature). What's left is in
[Still to do](#still-to-do).

## Decisions

| Topic | Decision |
| --- | --- |
| Reply vs. feedback | Two roles of one model: the **Partner** converses, the **Tutor** corrects. |
| Model | Gemma 4 E4B instruction-tuned, Q4_0, for both roles, run in-process with llama.cpp (`llama-cpp-2`, statically linked). Gemma 3 4B was tried first; E4B explains mistakes far better at the cost of more memory and slower checks (see [Real-model results](#real-model-results-2026-12-29)). Nothing bigger: the app has to run on an ordinary laptop. |
| Download | The GGUF file, once, from the ggml-org copy on Hugging Face, which needs no sign-in; checked against its SHA-256 like the speech models. The licence (Apache 2.0) is linked wherever the model is offered. |
| GPU | Metal on Apple Silicon, Vulkan on Windows and Linux (Intel, AMD and NVIDIA from one build; CUDA and ROCm would each grow the build and the download for one vendor). On by default, integrated GPUs included: on an Iris Xe it reads prompts about 10× faster than the 4-core CPU, writes as fast, and leaves the CPU free (see [GPU results](#gpu-results-2027-01-01)). Settings › Chat model shows where the model runs and has a switch for the CPU. Without a Vulkan loader, a working driver or enough memory, the model runs on the CPU. |
| Strictness | Real errors (red) plus naturalness suggestions (amber). |
| Explanation language | English only. It used to be German with an English switch, but writing every explanation twice made a check with mistakes about a third slower on a laptop's CPU, and naming the level in the prompt made the first check at each level re-read it. Chats saved before still hold the German (`explanation_de`). |
| English help | A "Wie sagt man…?" box in the Feedback panel: type English, get German. Answered by the Tutor, so the Partner stays fully German. |
| Modes (all in v1) | Free chat, topic chat, role-play, topic of the day. |
| Scenarios and topics | Hand-curated TOML in `content/chat/`. Topic of the day is picked from it by date. |
| History | Every chat is kept until deleted, and can be resumed. |
| Resume | The model keeps no sessions: a reopened chat sends the saved messages along, as every request does. |
| Mistakes → drills | Manual: an issue card offers "Practise in drill" when its word is in a drill. Nothing is recorded on its own. |
| Navigation | A new sidebar section, **Conversation**, after Lessons and Drills. |
| Model missing | The start screen shows the chat model's setup card, and Start stays disabled until it's downloaded. |
| Cloud models | An option, never the default: Anthropic (Claude) or OpenAI (ChatGPT), chosen in Settings › Chat model, called over HTTP with the learner's own API key. Not the Claude Code CLI again: that needed an install and a sign-in, its structured output didn't stream, and ChatGPT would have needed a second CLI. |
| Cloud defaults | Claude Haiku 5.5 and GPT-6 Luna, the cheapest of each; Sonnet 5.6 / Opus 5.6 and GPT-6.2 Sol / GPT-6.3 Astra are in the Model menu. |
| API keys | In the system keychain (`keyring`), one per provider; never in the progress database, so a backup never carries one. |
| Cost | Each chat counts the tokens its cloud requests used and shows the total in its header. No prices in the app: they change; Settings links to the provider's usage page. |

## UX

### Layout

The Conversation pane has three states:

1. **Start screen:** a new-chat form (level, mode, topic) above the list of past
   chats.
2. **Chat screen:** the chat column, with a Feedback panel on the right.
3. **Not set up:** until the chat model is downloaded, the start screen shows its
   setup card above the form, and Start is disabled.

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
| Model not downloaded | The start screen shows the "Set up the chat model" card with its download; Start is disabled. |
| Model loading | "Loading the model…" above the input until the first reply starts. No alert. |
| Model wouldn't load | An alert: "Couldn't load the chat model (<reason>)." |
| Cloud model, no key | The start screen shows "Set up Claude" (or ChatGPT) with **Open Settings**, which opens Settings › Chat model; Start is disabled. |
| Cloud model offline, key refused, rate-limited, out of credit, provider down | The failed bubble or verdict line says so ("Couldn't reach Anthropic. Check your internet connection."; "Anthropic's rate limit was reached. Try again in 20 seconds."), with Retry. A refused key and an empty account also show as an alert over the chat, since every turn fails the same way. |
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

Not set up yet (above the form):

```
┌─ Set up the chat model ──────────────────────────────────────┐
│ Conversation and Voice run on a chat model on this computer. │
│ It needs a one-time download of 4591 MB.                     │
│ Gemma 4 E4B                                                  │
│ Chat model · 4591 MB              Not installed  [Download]  │
│ Gemma 4 is licensed under the Apache License 2.0             │
│ Stored in ~/Library/…/models          [Download 4591 MB]     │
└──────────────────────────────────────────────────────────────┘
```

## Architecture

### Why two roles

Ways to get a reply and corrections out of each turn:

| Option | Reply streaming | Corrections | Verdict |
| --- | --- | --- | --- |
| One request, reply and corrections in one JSON | Poor: the reply is inside JSON | Held to a grammar | No |
| One request, reply text then a `<corrections>` JSON trailer | Good | Unconstrained; a persona prompt that also teaches does both worse, and a small model more so | No |
| **Two roles: Partner and Tutor** | **Good:** plain text | **Held to a grammar** made from a JSON schema | **Chosen** |

Two roles keep each prompt focused, stream the reply as plain text (which the
voice feature needs for text-to-speech), and hold the feedback to a schema.
They share one loaded model, so the second role costs no memory.

### Module layout

```
content/chat/
  topics.toml        # topic cards for Topic mode and topic of the day
  scenarios.toml     # role-play scenarios
src/models.rs        # the downloaded models (speech and chat): manifest, download, checksum, install
src/chat/            # the engine: no GPUI views, no SQL
  mod.rs             # Conversation, ChatConfig, Backend, Mode, ChatEvent, ChatError; the Partner and Tutor jobs
  engine.rs          # Engine: the model's lanes and their job queues; the Llm trait, Request, Schema
  llama.rs           # Llm on llama.cpp: loading, chat template, kept prompts, sampling, grammar
  cloud/             # Llm on a cloud model: Provider, the HTTP transport, keys (keychain)
    anthropic.rs     #   the Messages API: request body, SSE reply, errors
    openai.rs        #   Chat Completions: request body, SSE reply, errors
    sse.rs           #   server-sent events
  history.rs         # the Partner's messages and the window sent with each request
  prompts.rs         # Partner and Tutor system prompts, the Tutor's JSON schemas and grammars
  feedback.rs        # Feedback, Issue, Category, Help; locating issue spans; tidying a small model's answer
  transcript.rs      # Transcript: a chat's messages, applying events, saving them to the Store
src/ui/kit.rs        # shared with the drills: kbd, judgement, details, detail
src/ui/models.rs     # ModelSetup: the download card, for the chat model and for Voice
src/ui/chat_model.rs # ChatModelSettings: the provider and model chosen, the keys; the Backend a chat starts on
src/ui/chat/         # GPUI views
  mod.rs             # ChatPane: start screen, history, the chat model's setup card; ChatSettings
  kit.rs             # shared with VoiceView: event pump, title row, alerts, retry lines
  conversation/      # ConversationView: chat column, composer, Feedback panel, help box
  feedback.rs        # underlined learner text, verdicts, issue cards, drill links
```

Dependency direction follows the rest of the app: `ui → chat`, `ui → store`,
`chat → content` (topics and scenarios). `chat` never imports `ui`; only
`chat::transcript` imports `store`, to persist what the engine reports, the
same way `practice::session` drives the `Store` for drill views.

### Crates

GPUI doesn't run a tokio runtime. The engine runs the model on plain threads
and sends its events over an `async-channel` that the view awaits in a
`cx.spawn` task. Cloud models are called with `ureq` (blocking, rustls), which
the model downloads already used; the official Anthropic Rust SDK is async-only
and would have brought tokio, and OpenAI has no official Rust SDK, so both
adapters speak HTTP and parse the server-sent events themselves. `keyring`
holds the API keys: the Keychain on macOS, the Credential Manager on Windows,
the Secret Service over zbus on Linux (pure Rust, no libdbus). `llama-cpp-2` (MIT) compiles llama.cpp with CMake and links it
statically, with Metal on Apple Silicon and Vulkan elsewhere (the `vulkan`
feature, which needs the Vulkan SDK's headers, `glslc` and SPIRV-Headers to
build); its `common` feature adds llama.cpp's JSON-schema-to-grammar converter.
On Windows the Vulkan build needs three workarounds, which CI applies and the
README lists. SDK 1.4.309 ships no SPIRV-Headers CMake package, so they're
installed from their matching tag. Visual Studio's generator runs the shader
generator's install step before its configure step ends, so llama.cpp builds
with Ninja from the MSVC environment. And under a checkout's `target\`, a path
in the shader generator's CMake checks reaches the 260-character limit, so the
build folder must be short (and named `target`, which `piper-phonemize` looks
for). llama.cpp's C runtime is linked statically on
Windows through `LLAMA_STATIC_CRT` in `.cargo/config.toml`, like the rest of the
`.exe`. The crate builds llama.cpp for a portable CPU baseline, not for the
build machine.

### Engine API

```rust
pub struct ChatConfig {
    pub level: Level,
    pub mode: Mode,                       // Free | Topic(&Topic) | RolePlay(&Scenario)
    pub focus: Vec<Category>,             // recurring mistakes to steer towards
    pub spoken: bool,                     // true for the voice feature
    pub history: Vec<(Speaker, String)>,  // a reopened chat's messages
}

pub enum Backend { Local(PathBuf), Cloud(CloudConfig) }   // CloudConfig: provider, model, key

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
    ReplyDelta { turn: TurnId, text: String },
    ReplyDone { turn: TurnId, text: String },     // also after an interrupt, with the partial text
    Feedback { turn: TurnId, feedback: Feedback, left: usize },
    Help { turn: TurnId, help: Help },
    TurnFailed { turn: TurnId, role: Role, error: ChatError },
    Status(Status),                               // Ok, Loading
    Usage(Usage),                                 // a cloud request's tokens
}

pub enum ChatError {
    ModelMissing, LoadFailed(String), Stopped, Failed(String),
    // Cloud models, each naming the provider:
    NoKey, Offline, BadKey, RateLimited { retry_after }, OutOfCredit, Unavailable, Refused,
}
```

Retries get a fresh turn id, so a message loaded from history can be retried
too. Dropping the `Conversation` drops its replies still waiting.

The opening line is the Partner's reply to a synthetic first message
(`prompts::OPENING`), so it streams like any other turn.

### The chat model

**One thread, one queue.** `Engine` (`chat/engine.rs`) is a thread that loads
the model and then answers jobs one at a time, in the order they came, for
every open conversation (Conversation and Voice can each have one open). That
thread is the local model's one *lane*; a cloud model gets two (see
[Cloud models](#cloud-models)). The
first conversation to start loads the model; the last one to close unloads it.
Loading takes a few seconds, during which the chat shows "Loading the model…"
and its first turns wait in the queue. Each job reads its request when its turn
comes, checks after every token whether to go on (the reply was stopped, or the
chat closed), and reports pieces and the result back to its conversation. A job
dropped unanswered (the thread died) fails its turn with `Stopped`.

The model sits behind the `Llm` trait, so the engine and the conversation are
tested on a fake model (`chat/tests.rs`, `chat/engine_tests.rs`).

**llama.cpp** (`chat/llama.rs`). The model loads on the GPU when there is one
and Settings › Chat model allows it, and on the CPU otherwise. A graphics card
comes before a GPU built into the processor, and only one is used. On Apple's
and integrated GPUs, which share the computer's memory, every layer goes on the
GPU; on a graphics card, llama.cpp's `fit_params` works out how many layers fit
in its memory, leaving 512 MB, and the rest stay on the CPU. If loading the
model or creating the context fails on the GPU (out of memory, a driver that
won't), the model loads again on the CPU, with no devices at all, so nothing is
offloaded there. A driver that crashes in the middle of a reply still takes the
app down; llama.cpp aborts rather than returning an error. One context holds two sequences, one per role, 4,096 tokens
each. Each sequence remembers the tokens it last read; a request is turned into
the prompt with the model's chat template, and only the part after what the
sequence already holds is read. So the Partner's next turn reads just the new
messages, and every Tutor check reuses the system prompt. Gemma's sliding-window
layers forget old tokens unless the whole window is kept (`swa_full`), and
reusing a kept prompt needs them. The llama.cpp in `llama-cpp-sys-2` 0.1.161
runs Gemma 4 but has no built-in template for it, so `gemma4_prompt` writes its
turns (`<|turn>system … <turn|>`, thinking off) itself; any other model goes
through the template in its GGUF.

**The Vulkan loader** (`chat/vulkan.rs`). Linked as usual, llama.cpp's Vulkan
backend would make `libvulkan.so.1` or `vulkan-1.dll` a library the app can't
start without. It calls only four Vulkan functions by name and looks up the
rest through `vkGetInstanceProcAddr`, so the app defines those four itself and
opens the loader on first use. Without a loader, the functions llama.cpp calls
before it has an instance fail, its Vulkan backend doesn't register, and
llama.cpp runs on the CPU. The release workflow checks that the binary doesn't
link the loader, which a llama.cpp update calling a fifth function would do.

On the CPU the engine uses one thread per
physical core: on a 4-core, 8-thread i7, 4 threads wrote a token in about
105 ms and 8 threads in about 145 ms.

**Sampling.** The Partner samples with Gemma's recommended top-k 64 and top-p
0.95, at temperature 0.8. The Tutor picks greedily under a grammar. Applying a
grammar to all of Gemma's 262,000 tokens at every step is slow, so the model's
own pick is checked against the grammar first, and the grammar is applied to
the whole vocabulary only when it's refused.

**The Partner's history** (`chat/history.rs`). The model keeps no sessions, so
each Partner request carries the conversation: the system prompt, then the
messages. Only a window fits; it holds up to 40 messages and then jumps to the
last 20, so between jumps every request starts like the one before and the
model only reads what's new. A reply goes in right after the message it
answers, even when the learner wrote again before it came. Two unanswered
learner messages in a row are read as one. A window that starts with a Partner
line gets the opening message in front, since chat templates want the user to
speak first.

**The model file** (`src/models.rs`). The chat model is a single GGUF file,
downloaded to `<id>.partial` (resumable), checked against its SHA-256 and moved
to `models/<id>/model.gguf`, next to the speech models. `ui::models::ModelSetup`
is the download card, the same for the chat model and for Voice. Until the
chat model is installed, Conversation and Voice show its card on the start
screen; afterwards it's in Settings › Chat model.

### Cloud models

For when chats outgrow a 4B model: Claude or ChatGPT, with the learner's own API
key. The local model stays the default, free and private.

**One adapter per provider** (`chat/cloud/`). Everything that talks to a model
goes through `Llm::generate`, so a cloud model is one more `Llm`: `Cloud`, with a
`Transport` that's the network in the app and a fake in the tests. Each adapter
turns the `Request` into its provider's body, streams the reply, and turns
errors into `ChatError`s:

| | Anthropic | OpenAI |
| --- | --- | --- |
| API | Messages, `POST /v1/messages`, `anthropic-version: 2026-10-21` | Chat Completions, `POST /v1/chat/completions`: the shape other servers copy, should the app offer them later |
| Turns | system prompt apart, then `user` / `assistant` | `system`, `user`, `assistant` messages |
| Tutor's schema | `output_config.format` (`json_schema`) | `response_format` (`json_schema`, strict) |
| Thinking | adaptive, effort `low` (the 5.6 models can't turn it off) | `reasoning_effort: "low"` |
| Token limit | the request's, plus 4,000 for thinking | the same, as `max_completion_tokens` |
| Caching | top-level `cache_control`: the system prompt and the history before the last message | automatic |
| Usage | `message_start` and `message_delta`, cache reads and writes included | the last chunk (`stream_options.include_usage`) |
| Refusals | `stop_reason: "refusal"` → `Refused`; Sonnet and Opus ask for server-side `fallbacks: "default"`, and a `fallback` block restarts the reply | `delta.refusal` or `content_filter` → `Refused` |

No `temperature` is sent: the current Claude models refuse it, and the defaults
suit a chat.

**Schemas.** The cloud's structured outputs take `const` (Anthropic) or not
(OpenAI), and neither takes `prefixItems`, which the local explanations'
grammar is built from. So a `Schema` comes in two strengths: `exact`, for the
grammar, and `general`, for the cloud, with nothing pinned per request. Every
object closes its fields and requires all of them, as both providers want, and
the kinds are one-value `enum`s rather than `const`s. The explanations' general
schema is the same for every check, so the provider compiles it once (Anthropic
limits how often new schemas are compiled). What `exact` pinned is checked
after the fact, for both backends: the answer must have one issue per change,
and each issue gets its change's own words, and its kind when the words show
it (`pin` in `chat/mod.rs`).

**Reply and check side by side.** A cloud model can write two answers at once,
so a cloud `Engine` has two lanes, one per `Role`, each a thread with its own
queue and its own `Cloud`: the check of a message runs while the Partner
answers it, and each role still answers in order. The local model keeps one
lane for both. The warm-up job is skipped on the cloud, which reads every
request in full.

**Errors.**

| Answer | `ChatError` |
| --- | --- |
| no connection, the name doesn't resolve, a timeout | `Offline` |
| 401 | `BadKey` |
| 402, or a 429 with `insufficient_quota` / `enforced_spend_limit_reached` | `OutOfCredit` |
| 429 | `RateLimited`, with `retry-after` when sent |
| 5xx, 529, or an `overloaded_error` in the stream | `Unavailable` |
| a refusal | `Refused` |
| a stream that ends before its end | `Failed` |
| anything else | `Failed`, with the provider's own message |

**Keys** (`chat/cloud/keys.rs`, `ui/chat_model.rs`). One keychain entry per
provider, service `oh-my-deutsch`. They're read once at startup, off the UI
thread, since the keychain can block while it asks to be unlocked; saving and
removing are off it too. A chat started with no key fails with `NoKey`, and the
start screens show a card leading to Settings instead.

**Settings › Chat model.** A **Provider** menu: *On this computer* (the
default), *Anthropic (Claude)*, *OpenAI (ChatGPT)*. With a cloud provider:

- a warning that what the learner writes or says is sent to the provider,
  under its privacy policy (linked), that speech is turned into text on the
  computer first, and that progress and saved chats stay on it;
- **Model**, with a line on what it's good for;
- **API key**: a masked field and **Save**, which saves the key and then checks
  it with a one-word request; once saved, the key's last four characters,
  **Check** and **Remove**, and the result under the row; **Get an API key**
  links to the provider's keys page;
- **Usage**: a link to the provider's usage page.

The local model's download card shows only with *On this computer*: beside a
cloud model its **Download** button and "run on this computer" would contradict
the choice. A downloaded model stays on disk, so switching back needs no
download. The start screens of Conversation and Voice say which model chats use ("Chats use
Claude Haiku 5.5 via Anthropic. What you write is sent to Anthropic.").

**Voice** runs the same way: only the text from the speech recognizer leaves
the computer, never audio, and the Partner's reply is spoken on it as before.

**Token count.** Each request reports its tokens (`Llm::usage`, then
`ChatEvent::Usage`); the transcript adds them to the chat's row
(`conversations.input_tokens` / `output_tokens`, migration 6) and the chat's
header shows the total ("12.4k tokens", with read and written in a tooltip).
The local model reports nothing.

**Tests.** The adapters run on a fake transport with SSE fixtures written in
the providers' documented wire format (`chat/cloud/fixtures/`): text and JSON
replies, thinking blocks skipped, a fallback, refusals, an error mid-stream, a
stream cut short, and every HTTP error above. `live_anthropic` and
`live_openai` are ignored tests that run a reply, a check and its explanations
against the real API when `ANTHROPIC_API_KEY` or `OPENAI_API_KEY` is set
(`CLOUD_MODEL` picks another model).

**Not yet run against the real APIs.** The cloud path shipped without a key to
test it, so the fixtures aren't recordings and the live tests haven't run.
Testers from the community with a key are checking it. What to run and report:

- `cargo test live_anthropic -- --ignored --nocapture` with `ANTHROPIC_API_KEY`
  set, and `live_openai` with `OPENAI_API_KEY`, once per model in the Model menu
  (`CLOUD_MODEL=<id>`): the output shows the reply, the check, the
  explanations and the tokens;
- in the app: save a key, a chat in Conversation and in Voice, a wrong key, and
  being offline, each with the message it showed.

Most likely to need a fix: the model IDs, OpenAI's `reasoning_effort`, and
whether each provider accepts the Tutor's schema as sent. When a real stream
differs from a fixture, the recorded stream (with the key and IDs taken out)
replaces it.

### A turn

```
learner presses Enter
  ├─▶ Partner job: system prompt + the window up to this message
  │       tokens …        ─▶ ReplyDelta …
  │       end of turn     ─▶ ReplyDone (and the reply joins the history)
  └─▶ Tutor job: system prompt + {"kind":"check", "partner_said": <previous Partner line>, "learner_wrote": <text>}
          JSON (grammar)  ─▶ the corrected message
          diff::changes(text, corrected): nothing changed ─▶ Feedback, no issues
          else, at once on the same sequence: + {"kind":"explain", "changes": [...]}
          JSON (grammar)  ─▶ Feedback, one issue per change, tidied

view: saves the learner turn on send, the reply on ReplyDone, the issues on Feedback
```

On the local model the jobs run one after the other, Partner first, so the
reply streams before the feedback arrives; on a cloud model they run side by
side. The Tutor sees one message at a time, with the Partner's
previous line as context; it no longer remembers earlier messages, which
keeps each check short and every check's prompt the same.

**Correct first, then explain.** Small models correct a message well, but they
list their own changes badly. On the quality set (below), Gemma 3 4B's issue lists missed
about 60 % of the mistakes it had just fixed, and listed changes it hadn't made.
So a check is two requests in one engine job (`Job::follow_up`). The first asks
only for the corrected message. `chat/diff.rs` then compares it with the
learner's text, word by word:

- A word moved over a few others ("weil ich habe geschlafen") is one change,
  spanning the words it passed.
- A word added or dropped takes a neighbour, so both sides show something.
- Changes to punctuation alone are left out, and so are changes to capitals in
  speech.
- At most 8 changes.

The second request hands the model exactly those changes to explain. Its
grammar is made per check: one issue per change, in order, each starting with
the change's own words as constants, so the model can't skip one or make one
up. When the words alone show the kind (the same words reordered:
`word_order`; only capitals: `capitalisation`), the category is fixed too, and
the model only writes the explanation. The second request reads only the new
part, since the sequence still holds the first.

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
- Checks (`kind: check`): the whole message corrected, changing only what's
  wrong, and a `natural` rephrasing when that differs clearly. `partner_said`
  is context only: don't check, answer or copy it.
- Explanations (`kind: explain`): for each change given, a category (each one
  is defined in a few words), a severity (`error`, or `suggestion` for correct
  but unnatural phrasing), one English sentence naming the rule, and a lemma.
- Help requests (`kind: help`): give natural German for the English phrase, at
  the learner's level, with an optional short note in English.
- Worked examples close the prompt: a check of a message with a word-order and
  a case error, the explanation of its two changes (a test keeps them equal to
  what `diff::changes` finds), and the check of a correct message. A small
  model follows examples far better than rules.
- The check request is written by hand so `learner_wrote` comes last, right
  before the answer. With `partner_said` last, as `serde_json` sorts it, the
  model copied the partner's question as the correction more often.
- `spoken: true`: the text is transcribed speech, so ignore punctuation,
  capitalisation and obvious transcription slips.

### The Tutor's output schemas

`CHECK_SCHEMA` and `HELP_SCHEMA` are turned into grammars once with llama.cpp's
converter; the explanations' grammar is made per check from its changes
(`prompts::explain_schema`, turned into a grammar in `llama.rs`). A cloud model
gets the same schemas as its structured output, the explanations' in its
general form (see [Cloud models](#cloud-models)). So every answer parses. Every field is required,
which fixes their order: the grammar writes them as the schema lists them. The
explanations' schema is written out by hand for that reason (`serde_json` would
sort its keys).

```jsonc
// check
{
  "kind": "feedback",
  "corrected": "Ich möchte einen Kaffee, bitte.",   // the whole message, corrected
  "natural": "Einen Kaffee, bitte."                // "" when it's no different from corrected
}
// explain, for the changes [{"original":"ein","suggestion":"einen"}]
{
  "kind": "explanations",
  "issues": [{                                     // exactly one per change, in order
    "original": "ein",                             // fixed by the grammar
    "suggestion": "einen",                         // fixed by the grammar
    "category": "article" | "gender" | "plural" | "case" | "verb_form" | "auxiliary"
              | "conjugation" | "word_order" | "agreement" | "preposition" | "spelling"
              | "capitalisation" | "vocabulary" | "style",   // fixed when the words show it
    "severity": "error" | "suggestion",
    "explanation_en": "„möchten“ takes the accusative: der Kaffee → einen Kaffee.",
    "lemma": "Kaffee"                              // "" when it isn't about one word
  }]
}
// help
{ "kind": "help", "german": "Ich bin allergisch gegen Nüsse.", "note_en": "…" }
```

The verdict isn't asked for: it follows from the issues. The stored feedback
(`Feedback`, `chat_issues`) keeps its shape; `explanation_de` is empty from
now on.

**Shown as it comes.** The learner doesn't wait for the whole check. As soon as
the corrected message is in, the conversation sends a `ChatEvent::Feedback`
with `left` set to the number of changes still to explain, and the panel shows
the corrected sentence with "Explaining N more…". While the explanations are
written, every finished issue object in the answer so far is sent on the same
way (`finished_issues`). The last event, with `left` 0, is the one that's
saved.

**Tidying.** `Feedback::tidy` drops issues whose suggestion equals their
original, issues whose words aren't in the learner's text, and a `natural` that
repeats `corrected`. Empty lemmas and notes become `None`. With the changes
found by the diff, the first two no longer happen; tidy stays for feedback
saved before.

**Locating spans.** The model is unreliable with character offsets, so
`feedback.rs` finds each `original` in the learner's text itself: an exact
search starting after the previous issue's match, then a case-insensitive one.
`original` values with `…` (discontinuous, like `habe … gegangen`) underline
each part.

### Errors and retries

| Cause | Detected by | `ChatError` / `Status` |
| --- | --- | --- |
| Model not downloaded | the file is missing when a chat starts | `ModelMissing` |
| Model loading | the engine hasn't loaded yet | `Status::Loading`, then `Status::Ok` |
| Model wouldn't load | llama.cpp fails to load it or make a context (too little memory, a damaged file) | `LoadFailed(reason)`, for every turn |
| The model's thread stopped | a job dropped unanswered | `Stopped` |
| Bad Tutor output | JSON that doesn't parse into `Feedback` (cut off at the token limit), or a decode error | `Failed(reason)` |
| The Tutor copied the Partner | `corrected` is the Partner's line and more than half different from the learner's message (`Halo!` → `Hallo!` passes) | `Failed(reason)` |
| Explanations don't match the changes | a cloud model's answer has more or fewer issues than there are changes | `Failed(reason)` |
| A cloud model's problems | see [Cloud models](#cloud-models) | `NoKey`, `Offline`, `BadKey`, `RateLimited`, `OutOfCredit`, `Unavailable`, `Refused` |

Retry resends the same text to the same role. Retrying the Partner is the only
way to get a second reply to the same message, so the failed bubble is replaced
rather than duplicated.

### Latency

Measured on a CPU-only laptop (i7-1165G7, 4 cores, 15 GB, Linux), Gemma 4 E4B,
4 threads:

- A Partner reply: about 5–10 s, streamed, so the first words come sooner; the
  first reply of a chat, which reads the whole prompt, 15–20 s.
- A check of a correct message: 4–8 s.
- A check with mistakes: the corrected sentence shows after 3.5–8 s (typically
  4 s), and the explanations follow, one every 7–10 s; the whole check takes
  12–26 s, typically 15 s. Before explanations became English-only it was
  typically 19 s, and the learner saw nothing until the end.
- The Tutor's prompt takes about 50 s to read the first time. The conversation
  reads it as soon as it opens (a warm-up job), while the learner reads the
  Partner's opening, so the first real check doesn't pay for it.
- Loading the model: a few seconds once the file is in the page cache.
- The Partner goes first, so the reply isn't held up by the check.

On the same laptop's Iris Xe (Vulkan) a check is about as fast, since writing
is, but everything that reads a long prompt is much faster, and the CPU stays
free: see [GPU results](#gpu-results-2027-01-01).

On an M4 Mac (Metal, about 120 GB/s) it should be several times faster; not
measured with E4B yet. Gemma 3 4B was about twice as fast on the same laptop
(checks of 5–15 s).

## Persistence

### Resuming a chat

The model keeps no sessions, so a reopened chat sends its saved messages along:
`Transcript::restore` reads them into `ChatConfig::history`, and the Partner's
history window starts from them. The Tutor needs nothing, since every check
stands alone. The `partner_session` and `tutor_session` columns from the Claude
Code days stay in the schema, which is shared with the phone app, but nothing
writes or reads them any more.

The transcript in SQLite is the source of truth for the UI and for the model.

### Tables

Proposed for `store/`, which is owned by the coordinator:

```sql
CREATE TABLE conversations (
  id INTEGER PRIMARY KEY,
  title TEXT NOT NULL,
  mode TEXT NOT NULL,                -- free | topic | role_play | of_the_day
  topic TEXT,                        -- topic or scenario key, NULL for free chat
  level TEXT NOT NULL,               -- A1..B2
  partner_session TEXT,              -- unused since the local model (Claude Code session ids)
  tutor_session TEXT,
  spoken INTEGER NOT NULL DEFAULT 0, -- a voice chat (migration 4)
  input_tokens INTEGER NOT NULL DEFAULT 0,   -- used on cloud models (migration 6)
  output_tokens INTEGER NOT NULL DEFAULT 0,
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

- `create_conversation`, `append_turn`, `set_feedback`
  (writes the feedback JSON and the issues);
- `conversations()` for the Recent list (with turn and issue counts),
  `conversation_turns(id)`, `delete_conversation(id)`;
- `top_issue_categories(since, limit)` for the focus checkboxes;
- `set_chat_turn_text` fills in a Partner reply once it's complete (the row is
  created empty when the reply starts, so the order on disk matches the
  screen).

Help answers are stored as JSON (`german`, `note_en`; older ones also `note_de`) in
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

### Real-model results (2026-12-29)

`chat/quality_cases.json` holds 32 learner sentences, A1–B1, 9 of them correct.
`real_model_tutor_quality` checks each through `Conversation` on the real model
and prints the corrections and explanations; `real_model_partner_quality` runs
three learner turns at each level in a free chat, a topic and a role-play. Both
are `#[ignore]`d, and read `OMD_CHAT_MODEL` to try another GGUF file.

| | Gemma 3 4B (Q4_K_M) | Gemma 4 E4B (Q4_0) |
| --- | --- | --- |
| Download | 2.5 GB | 4.6 GB |
| Memory while a chat is open | 4.0–5.4 GB | 7.3 GB (4.5 GB the mapped model file, 2.9 GB allocated) |
| Correct sentences left alone | 6 of 9 | 9 of 9 |
| Mistakes explained correctly | about 45 % (after correct-then-explain; 20 % before) | about 85 % |
| Copied the Partner's line as its correction | 2–3 of 23 | none |
| A check with mistakes | 5–15 s | 15–55 s (12–26 s once English-only) |

E4B's misses: "ein buro" → "einem Büro" explained only as the dative;
"Ich gebe meine Mutter" rewritten with *schenken* instead of fixing the case;
"Fernsehen gucken" → "fernsehen schauen"; and a few extra style changes
(3 → drei, "in der Nähe von" → "in der Nähe"). The Partner stayed at the
learner's level and in role, never corrected, and ended almost every reply with
a question, with rare slips of its own ("Hast du … spazieren gegangen?"). It
copied the app's bracketed stage directions into its replies until the prompt
told it not to write brackets.

Also confirmed on the real models: the kept prompts are reused (a second check
reads only the new part), replies end on the end-of-turn token, umlauts and „“
stream intact, and a check fits in its token budget.

### GPU results (2027-01-01)

The same laptop (i7-1165G7, 4 cores, 15 GB, Linux) with its Intel Iris Xe
(Mesa's Vulkan driver), Gemma 4 E4B Q4_0, measured with `real_model_speed`
(the first Tutor check of `real_model_answers_both_roles`, read and written
separately) and `real_model_tutor_quality`. Set `OMD_CHAT_GPU=0` to run any
real-model test on the CPU. The numbers vary from run to run by up to half,
more on the GPU, which shares the processor's power budget.

| | CPU, 4 threads | Iris Xe, every layer | Iris Xe, layers on the CPU |
| --- | --- | --- | --- |
| Reading a prompt | 18–21 tokens/s | 160–260 tokens/s | 83–107 tokens/s |
| Writing | 126–148 ms a token | 110–190 ms a token, typically 130 | 145–166 ms a token |
| The first check's 974-token prompt | 46–55 s | 4–6 s | 9–12 s |
| The first Partner reply, then the first check | 16 s, then 51 s | 6–7 s, then 12–21 s | |
| CPU time for `real_model_speed` | 7.5 min in 2 min (all 4 cores) | 18 s in 47 s | |
| Memory taken from the system | 3–4 GB, and the 4.5 GB model file in the page cache | 5.6–6.6 GB (the weights are copied into the GPU's memory) | 6.3–7 GB |
| Loading | 2.5–5 s | 5–9 s | 3–6 s |

- **Every layer on the GPU**, the default: reading is 8–13× faster, writing
  about as fast, and the CPU is nearly idle, where the CPU build keeps all four
  cores busy while it writes.
- **The first token written after a long prompt** takes about 4.5 s more, once
  per load, while Vulkan prepares its pipelines for it. Writing a token at the
  start of the context instead doesn't help, so it's left to the first reply.
- **Layers on the CPU, the GPU reading prompts** (no layers offloaded, llama.cpp's
  op offload on) was slower than either: it copies the weights for every batch
  it reads, and writes on the CPU with the KV cache on the GPU.
- **Checks in a running chat** (`real_model_tutor_quality`): a correct message
  3–5 s (median 4.6 s; CPU 4–8 s); a message with mistakes 10–23 s (median
  12.7 s; CPU typically 15 s), the corrected sentence after 2.6–4 s. The
  corrections and explanations were those of the CPU runs.
- **No Vulkan:** with `VK_ICD_FILENAMES=/nonexistent` (no driver) and with the
  loader hidden (`libvulkan.so.1` unreadable, in a `bwrap` sandbox), the app
  finds no GPU and the model runs on the CPU (`looking_for_a_gpu_never_fails`).
- **The release binary** grows from 126 MB to 163 MB, 46 to 58 MB compressed,
  almost all of it the Vulkan backend's compiled shaders. It links no new
  library.

### Spike results (2026-11-30, `claude` 2.1.311)

From when the chat ran on Claude Code, kept for the record.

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
- `chat_stats()` isn't built.

## Still to do

Left over from the move to a local model (the list that was
`docs/local-model-todo.md`):

- **CI on Windows and Linux.** `llama-cpp-sys-2` needs CMake and libclang; on
  Windows, set `LIBCLANG_PATH` if bindgen can't find them. `package-windows.ps1`
  should still find no Visual C++ runtime (`LLAMA_STATIC_CRT=1`), with no LNK4098
  warning. The Linux release binary was checked by hand: 125 MB, no new shared
  library.
- **Memory.** 7.3 GB with E4B is a lot next to a browser on a 16 GB laptop. If
  it's too much: `CONTEXT_PER_ROLE` of 3,072 instead of 4,096, or a q8_0 KV
  cache. `LlamaContext::print_memory_breakdown` shows where it goes.
- **Speed on an M4 Mac** with E4B, and Voice's Enter-to-speech time against the
  3.5 s target in [voice.md](voice.md).
- **The GPU on Windows and on a graphics card.** Vulkan was measured only on
  Linux with an integrated Intel GPU. **Untested on Windows**: there's no
  Windows machine to try it on, so it waits on a tester. CI builds and tests it
  there, but nothing has run the model. To check: Settings › Chat model names
  the GPU, a chat works with "Use the GPU" on and off, and the `.exe` imports
  no `vulkan-1.dll`. The release workflow checks that last one with `dumpbin`,
  but no release has run it yet. Also not tried: a discrete card, where
  `fit_params` picks the layers.
- **Old CPUs.** llama.cpp is built with `GGML_NATIVE=OFF` and its default x86
  flags (AVX, AVX2, FMA, F16C), so a CPU without AVX2 (before 2013) would
  crash. Decide whether that's acceptable.
- **Blocked networks**: say clearly when a download is blocked (it shows a
  generic "Download failed (…)" now), and maybe accept a model file the learner
  already has.
- **Third-party notices**: the app ships none yet. llama.cpp is MIT, Gemma 4 is
  Apache 2.0 (linked from the setup card), Parakeet is CC-BY-4.0.
- **Screenshots**: `cargo screenshots` needs a 2× screen. Conversation and Voice
  now show the chat model's setup card, and Settings › Providers became
  `settings-chat-model`; delete `docs/screenshots/settings-providers-*.png` and
  add the new images.
- The `partner_session` and `tutor_session` columns are unused. They're in the
  migrations shared with the phone app, so dropping them is a new migration for
  both.
