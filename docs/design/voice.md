# Voice conversation: design

Status: agreed with the owner on 2026-12-01, built on `design/voice` on
2026-12-02. Where the build differs from this design, [As built](#as-built)
says how and why; the rest of the document is kept as the design.

The learner talks with the Partner **in German, out loud**. They hold Space and
speak, check the transcript, and send it. The Partner's reply is read aloud,
and the Tutor's corrections appear under the learner's turn. It is the
[text chat](chat.md) with a microphone and a speaker. It uses the same engine,
the same Partner and Tutor, and the same tables.

Speech-to-text (STT) and text-to-speech (TTS) run **locally**, with
open-weights models. So does the LLM since 2026-12-15: the text chat's local
chat model (Gemma 4 E4B on llama.cpp, see [chat.md](chat.md#the-chat-model)). It
was the Claude Code CLI when this design was made and measured.

## Decisions

| Topic | Decision |
| --- | --- |
| Cloud or local | **Local only** for STT and TTS. If the results disappoint, try a bigger local model before considering a cloud service. |
| Language of the code | **Rust only**, no Python sidecar. Wrapping a native CLI tool is allowed, as with `claude`. |
| Native engine | [`sherpa-onnx`](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0) through its official Rust crate `sherpa-onnx` (2.0.3, Nov 2026). One runtime for STT and TTS. |
| STT model | **NVIDIA Parakeet TDT 0.6B v3**, int8 (CC-BY-4.0, 25 European languages including German, punctuation included, about 650 MB). |
| TTS voice | **Piper `de_DE-thorsten-high`** (male, CC0, about 110 MB), run by sherpa-onnx. Other Piper voices can be downloaded from the voice picker. |
| Talking | **Push-to-talk:** hold Space. No hands-free mode, no voice activity detection. |
| Transcript | **Always reviewed** before sending: Enter sends, holding Space re-records, Esc discards, and the text can be edited. |
| Streaming | **None.** STT on the whole recording, then the Partner's whole reply, then TTS on the whole reply. Replies are short, so this is simpler and only slightly slower. |
| Navigation | A new sidebar section, **Voice** (icon `Mic`), after Conversation. |
| Starting a chat | The **same start form** as Conversation: level, Free chat / Topic / Role-play / Topic of the day, recurring-mistake focus. |
| History | The same tables as text chat, with a `spoken` flag. Voice shows **its own Recent list** of spoken chats, which resume by voice. |
| Corrections | **Shown, not spoken.** A compact card under the learner's turn, plus an end-of-chat review sheet. |
| Listening practice | **Included:** an option to hide the Partner's text until it has finished speaking. |
| Disk budget | About 0.8 GB for the default set is fine. |
| Grammar-fixing STT | Not addressed for now. The ideas are kept under [Later](#later). |

## As built

What changed while building it, and what was measured.

**Differences from the design**

- **Playback uses `cpal` directly, not `rodio`.** rodio pulls in a newer cpal,
  and two cpal versions can't link together (both declare `links = "alsa"`).
  `voice/player.rs` plays through cpal 0.15, the version GPUI Kit's microphone
  already uses, with linear resampling from the voice's 22.05 kHz. So neither
  `rodio` nor a resampling crate is needed.
- **`piper-phonemize` is an extra crate.** sherpa-onnx 2 removed its built-in
  espeak-ng, so it no longer turns text into phonemes for Piper voices. The
  `piper-phonemize` crate (from the sherpa-onnx authors) does it, and the
  phonemes are passed as `GenerationConfig::phoneme_codepoints`, one sentence
  at a time. espeak-ng keeps global state, so calls are serialised.
- **Pace is calibrated.** Piper's speed setting does less than it says: 0.8
  makes speech only about 12 % longer. `tts::Pace` maps each label to a
  measured engine value (0.7× → 0.5, 0.8× → 0.65, 0.9× → 0.8, 1.1× → 1.3).
  The header offers 0.8× to 1.1×; 0.7× is reached only through *Slower*,
  which replays one turn two steps down.
- **Two voices:** Thorsten (high, the default) and Kerstin (low). Eva K and
  Ramona are left out because their model cards don't state a licence; both
  shipped voices are CC0.
- **Setup is a card, not a sheet.** `VoiceSetup` sits on the Voice start
  screen, above the start form: one row per model with Download, progress and
  Cancel, Retry, or Remove (with a confirm dialog), and one primary *Download*
  button for what's missing. Start and Resume stay disabled until the
  recognizer and one voice are installed.
- **Corrections are a toggle panel, not an end-of-chat sheet.** *Corrections
  (N)* in the header opens a side panel listing every issue so far, with the
  English switch, as in the text chat.
- **The header has two rows:** back, title, level and *Corrections* on the
  first; the goal, Pace, the voice picker (when more than one voice is
  installed) and *Hide text* on the second. One row overflowed with two voices.
- **Keys are handled in the capture phase.** GPUI Kit buttons take focus on
  click and treat Space as a click, so `VoiceView` handles Space, Enter and
  Esc in `capture_key_down`/`capture_key_up` and stops propagation, except
  while the review field is being edited.
- **The start form wasn't extracted.** `ChatPane::new(setup, …)` serves both
  sections; given the `VoiceSetup` it's the Voice pane: it shows the setup card
  until the models are installed, lists spoken chats, and opens a `VoiceView`
  instead of a `ConversationView`. Once Voice is set up, the models are managed
  in *Settings › Voice*, which shares the same `VoiceSetup` (since 2026-12-06).
- **The chat engine and prompts are unchanged.** The optional prompt rule
  (shared change 6) wasn't needed: `tts::speakable` strips markdown and emoji
  and reads common abbreviations in full.

**Measured** (on the owner's Mac, with the real models and the real `claude` CLI;
the microphone replaced by a Kerstin recording, playback muted)

| Step | Time |
| --- | --- |
| Opening a new chat → the opening line starts playing | 2–4.5 s (mostly the Partner) |
| Releasing Space → transcript in the review field (4 s of speech) | 0.40–0.47 s |
| Enter → the Partner's reply starts playing | 0.8–1.0 s |

The live run sent *"Ich habe am Wochenende nach Berlin gefahren."*, which
Parakeet transcribed exactly. The Tutor flagged *habe → bin*, the Partner
recast it, Space during the reply interrupted it, and Esc went back to idle.

**Round trip** (`voice::tests::round_trip_through_tts_and_stt`): 20 learner
sentences, 12 with a planted mistake, spoken by Thorsten and transcribed by
Parakeet: 2.7 % word error rate. One planted mistake was "fixed": *Ich gebe
der Mann das Buch* was heard as *dem Mann*. This is the grammar-fixing risk,
seen once in 12; the mitigations stay under [Later](#later).

**Not tested yet:** a real microphone and the permission prompt, audible
playback, resuming a voice chat, and the `.app` bundle's microphone prompt. These are in the
[manual checklist](#manual-checklist-owner-real-hardware).

## How it fits together

```
 hold Space ─▶ SpeechState (GPUI Kit `speech`) ─ Microphone: cpal, 16 kHz mono ─┐
                                                                                 ▼
                                              ParakeetRecognizer (our SpeechRecognizer)
                                              buffers the audio; on release runs
                                              sherpa-onnx on a background thread
 release Space ─────────────────────────────▶ SpeechEvent::Final(transcript)
                                                                                 │
 review: edit / Enter / hold Space / Esc ◀───────────────────────────────────────┘
          │ Enter
          ▼
 chat::Conversation (spoken: true) .send(partner_said, text)
          ├─ Partner ─▶ ReplyDelta… (ignored) ─▶ ReplyDone(text)
          │                                        │
          │                                        ▼
          │                         Synthesizer: sherpa-onnx Piper → Vec<f32>
          │                                        │
          │                                        ▼
          │                         Player: rodio Sink ─▶ speakers
          └─ Tutor ───▶ Feedback ─▶ correction card under the learner's turn
```

Nothing blocks the main thread. Recognition and synthesis run on GPUI's
background executor, and results come back through `cx.spawn`. The audio
callbacks are GPUI Kit's, in `Microphone`.

### What GPUI Kit already provides

GPUI Kit 0.11 has a `speech` module behind the `gpui-kit/speech` feature
(`gpui-component/src/speech/`). We use it for everything on the input side:

- **`SpeechState`**: one recording session, with the transcript, input levels
  and `SpeechEvent`s (`Started`, `Partial`, `Final`, `Cancelled`, `Error`).
  `start()`, `stop()`, `cancel()`.
- **`Microphone`**: the default `AudioInput`. It captures with cpal, mixes down
  to mono and resamples to the recognizer's format. On macOS it checks the
  microphone permission first and fails with `SpeechError::PermissionDenied`.
- **`SpeechRecognizer` / `RecognitionSession`**: the trait our Parakeet
  recognizer implements. `push_audio` buffers, `finish` runs the model and
  reports `phrase` + `finish` through the `SpeechSink`.
- **`AudioInput`**: also implemented by a test input that plays samples from
  memory (see [Testing](#testing)).
- **`SpeechWaveform`** for the level display while recording.
  **`SpeechButton`** is a click-to-toggle mic button. We use it as the mouse
  path, next to hold-to-talk on Space.

`SpeechState::system_fallback(false)` is set, so the app never falls back to
Apple's recognizer silently. With the feature on, `cpal` and the objc2
AVFoundation bindings come in through GPUI Kit, so we don't add them
ourselves.

### Module layout

```
src/voice/              # no GPUI views, no SQL
  mod.rs                # VoiceTurn state machine (pure), re-exports
  models.rs             # model manifest, paths, download + SHA-256 check + unpack
  stt.rs                # ParakeetRecognizer: SpeechRecognizer over sherpa-onnx
  tts.rs                # Synthesizer: text → samples at a given speed; text clean-up
  player.rs             # Player: rodio output, play / stop / is_playing
src/ui/voice/
  mod.rs                # VoicePane: start screen + Recent (reusing chat's start form), setup, states
  session.rs            # VoiceView: turn list, footer (record / review / speaking), toolbar
```

Dependency direction: `ui → voice`, `ui → chat`, `ui → store`. `voice` doesn't
import `chat` or `ui`; the view wires them together, as `ConversationView`
does for text chat. `voice` uses GPUI Kit only for the `speech` traits and the
background executor.

The view reuses `src/ui/chat/feedback.rs` (underlined learner text, issue
cards, "Practise in drill") and the chat start form from `src/ui/chat/mod.rs`.
If the start form isn't reusable as it stands, extracting it is a shared change
(see [Shared changes](#shared-changes)).

### The turn state machine

`voice::VoiceTurn` is a plain enum with a `fn on(self, input) -> (Self, Vec<Effect>)`,
so it can be unit tested without GPUI or audio. The view performs the effects
(start or stop the `SpeechState`, `send`, synthesise, play, stop playback,
`interrupt`).

```
          hold Space                      release                 Final(text)
 Idle ───────────────▶ Recording ───────────────▶ Transcribing ───────────────▶ Review
  ▲                      │ Esc                                    empty text ──▶ Idle + "Didn't catch that"
  │                      ▼                                                       │ Enter
  │                    Idle                                                      ▼
  │    playback ends                ReplyDone(text)                        Waiting (Partner + Tutor)
  └──────────────── Speaking ◀─────────────────────── synthesise ◀──────────────┘
                        │ hold Space (barge-in): stop playback, → Recording
 Waiting + hold Space (barge-in): interrupt(), → Recording
 Review + hold Space: discard transcript, → Recording       Review + Esc: → Idle
```

- **Barge-in** while Waiting calls `Conversation::interrupt()`. The engine
  still sends `ReplyDone` with the partial text, which is stored and shown
  marked *Interrupted*, but not spoken. While Speaking, barge-in only stops
  playback, because the reply is already complete.
- **Space is ignored while held** (`KeyDownEvent::is_held`), so key repeat
  doesn't restart the recording. Release comes from the key-up event.
- The Tutor's `Feedback` can arrive in any state after Enter and goes on the
  learner's turn whenever it does.

## UX

### Layout

Voice has the same pane states as Conversation, plus two of its own:

1. **Start screen:** Conversation's new-chat form above **Recent**, which lists
   only spoken chats. Start is disabled until the models are installed.
2. **Setup:** a sheet listing the models to download, opened from the start
   screen when they're missing.
3. **Voice chat:** a single column of turns, a footer that changes with the
   state, and a toolbar with speed, voice and "Hide text while speaking".
4. **Microphone denied:** an inline state in the footer, with *Open System
   Settings*.
5. **Not set up:** Conversation's chat model setup card, next to the speech
   models' card, until both are downloaded.

There is no right-hand Feedback panel. In voice, the learner is looking at the
footer, not reading a panel, so corrections sit right under the turn they
belong to.

### Turns

- **Partner turns** (left): the text, *Replay* and *Slower*. While the turn
  is speaking, *Replay* becomes *Stop*.
- **Learner turns** (right): the sent transcript, with errors underlined
  exactly as in text chat.
- **Correction card** under a learner turn once the Tutor answers: one row per
  issue (`habe gefahren → bin gefahren`, the category, the explanation),
  *Practise in drill* where it applies, and the *Corrected* sentence. A perfect
  turn gets a small "✓ Perfect" line instead of a card. Explanations follow
  the chat's English switch (German by default).
- **End of chat:** *Review* in the toolbar opens a sheet with every
  correction in the chat, grouped by category.

### Footer states

| State | Footer |
| --- | --- |
| Idle | The mic button and "Hold Space to speak". |
| Recording | The waveform, a timer, "Release to finish · Esc to cancel". |
| Transcribing | A spinner, "Transcribing…" (expected well under a second). |
| Review | The transcript in an `Input`, not focused, with *Send* (Enter, primary), "Hold Space to re-record" and *Discard* (Esc). Tab or a click focuses the field to edit it. While it's focused, Enter sends and Esc leaves the field. Help text: "Fix what was misheard, not your grammar." |
| Waiting | "Thinking…" under the learner's new turn. Space barges in. |
| Speaking | "Speaking…", *Stop*, "Space to interrupt". |

### Speed, voice, replay

- **Speed:** a `Select` in the toolbar with 0.8×, 0.9×, 1.0×, 1.1× and 1.2×.
  It's passed to Piper as its speed parameter, so the pitch stays natural. It
  applies to the next reply and to replays.
- **Slower** replays the turn at 0.8× of the current speed.
- **Replay** keeps each turn's synthesised samples in memory for the open chat,
  keyed by turn and speed. A resumed chat re-synthesises on demand. Piper takes
  well under a second per reply. No audio is written to disk.
- **Voice:** a `Select` with the installed voices and *Download more…*, which
  opens the setup sheet.
- **Hide text while speaking** (a `Switch`): the Partner's text shows "▶
  Listening…" until playback ends, then appears.

### Errors

The Conversation error states apply unchanged: not signed in, usage limit,
retrying, turn failed, Tutor failed. Voice adds:

| Situation | What the learner sees |
| --- | --- |
| Models missing | Start screen: "Voice needs two downloads (760 MB)." *Set up Voice…* |
| Download failed | In the setup sheet, on that model's row: "Download failed · Retry". Partial files resume. |
| Checksum mismatch | "The download was damaged · Retry". The file is deleted. |
| Microphone denied | Footer: "Microphone access is off.", with where to turn it on. macOS: *Open System Settings* (`x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone`). Windows: *Open Settings* (`ms-settings:privacy-microphone`), naming "Let desktop apps access your microphone" too. `voice::mic` holds the texts. |
| Recording failed | Footer: "Recording failed: …". On Linux, which has no per-app microphone access, it adds a pointer to the sound settings. |
| No input device | Footer: "No microphone found." |
| Empty transcript | Footer, briefly: "Didn't catch that. Hold Space and try again." |
| No output device | The turn shows its text and "Couldn't play audio · Replay". |

### Mockups

Voice chat:

```
┌ Sidebar ─┬────────────────────────────────────────────────────────────────────────┐
│ Lessons  │ Im Café · A1 · Role-play     Speed 1.0× ▾  Thorsten ▾  ☐ Hide text  ⋯ │
│ Drills   │ Ziel: Bestell einen Kaffee und ein Stück Kuchen.     [Review] [New chat]│
│ Convers. │────────────────────────────────────────────────────────────────────────│
│▸Voice    │  ┌──────────────────────────────────────┐                              │
│          │  │ Guten Tag! Was darf ich Ihnen        │                              │
│          │  │ bringen?                             │                              │
│          │  └──────────────────────────────────────┘                              │
│          │   ▶ Replay   Slower                                                    │
│          │                          ┌──────────────────────────────────────┐      │
│          │                          │ Ich möchte ein Kaffee, bitte.        │      │
│          │                          │            ~~~                       │      │
│          │                          └──────────────────────────────────────┘      │
│          │                          ┌ ✕ 1 error ───────────────────────────┐      │
│          │                          │ ein → einen                  Kasus   │      │
│          │                          │ „möchten“ braucht den Akkusativ.     │      │
│          │                          │ Corrected: Ich möchte einen Kaffee.  │      │
│          │                          └──────────────────────────────────────┘      │
│          │  ┌──────────────────────────────────────┐                              │
│          │  │ Gern! Möchten Sie auch ein Stück     │                              │
│          │  │ Kuchen dazu?                         │                              │
│          │  └──────────────────────────────────────┘                              │
│          │   ◼ Stop   Slower                                                      │
│          │────────────────────────────────────────────────────────────────────────│
│          │              ◉ Speaking…                     Space to interrupt        │
└──────────┴────────────────────────────────────────────────────────────────────────┘
```

Footer, recording and review:

```
│ (●)  ▁▃▅▇▆▃▁▂▅▇▅▂▁   0:04            Release to finish · Esc to cancel      │

│ ┌──────────────────────────────────────────────────────┐                     │
│ │ Ja, und ein Stück Apfelkuchen, bitte.                │  [ Send ⏎ ]         │
│ └──────────────────────────────────────────────────────┘  Discard  Esc       │
│ Fix what was misheard, not your grammar.             Hold Space to re-record │
```

Listening practice, while the reply plays:

```
│  ┌──────────────────────────────────────┐                                    │
│  │ ▶ Listening…                         │                                    │
│  └──────────────────────────────────────┘                                    │
```

Setup sheet:

```
┌ Set up Voice ───────────────────────────────────────────────┐
│ Voice runs on this Mac. It needs two downloads, once.       │
│                                                             │
│ Speech recognition   Parakeet TDT v3    650 MB  ▓▓▓▓▓▓░ 72% │
│ Voice                Thorsten (male)    110 MB  Waiting     │
│                                                             │
│ Stored in ~/Library/Application Support/oh-my-deutsch/models│
│                                     [ Cancel ] [ Download ] │
└─────────────────────────────────────────────────────────────┘
```

Microphone denied (footer):

```
│ Microphone access is off. Oh My Deutsch needs it to hear you.        │
│ Turn it on in System Settings › Privacy & Security › Microphone.     │
│                                          [ Open System Settings ]    │
```

### Keyboard

| Key | Where | Action |
| --- | --- | --- |
| Space (hold) | Voice chat, input not focused | Record; release to finish. Barges in while Waiting or Speaking. Re-records in Review. |
| Esc | Recording / Review | Cancel the recording / discard the transcript. |
| Enter | Review | Send. |
| Tab | Review | Edit the transcript. |
| Enter | Start screen | Start. |

The mic button and every toolbar control are also reachable with Tab, so
nothing depends on holding a key.

## Pipeline details

### Speech-to-text (`stt.rs`)

- `ParakeetRecognizer` implements `SpeechRecognizer` with the default 16 kHz
  mono format. `start` returns a session that calls `ready` at once and
  collects samples. `finish` moves the buffer to a background task, which runs
  sherpa-onnx's offline transducer recognizer, then `phrase(text)` and
  `finish()`.
- The model is loaded once, the first time it's needed in a chat, and is kept
  while the Voice pane is alive. Loading takes about a second, so it starts
  when a chat opens, not when Space is pressed.
- Recordings shorter than 0.3 s count as an empty transcript, without running
  the model.
- `is_available` is false until the model files are installed, so
  `SpeechButton` renders disabled.

### Text-to-speech (`tts.rs`, `player.rs`)

- `Synthesizer::speak(text, speed) -> Samples` runs sherpa-onnx's offline TTS
  with the Piper VITS model and its `espeak-ng-data`, on a background task.
- **Text clean-up** before synthesis: strip markdown marks and emoji (the
  Partner is told not to use them, but this is a safety net), turn `…` into a
  pause, and expand a short list of abbreviations (`z. B.` → "zum Beispiel",
  `d. h.`, `usw.`, `ca.`, `Nr.`). This is unit tested.
- `Player` wraps one `rodio` output stream and sink: `play(samples)`,
  `stop()`, `is_playing()`. Playback end comes back to the view as an event,
  so the state goes from Speaking to Idle.

### Latency budget

| Step | Target |
| --- | --- |
| Release → audio handed to the recognizer | ≈ 0 (push-to-talk) |
| STT, 5 s utterance | ≤ 0.5 s |
| *Review* | learner's time |
| Enter → Partner's complete reply | 1.5–3 s (CLI already running; first token ≈ 1 s, then the rest of a 1–3 sentence reply) |
| TTS, whole reply | ≤ 0.4 s |
| Start of playback | ≤ 0.05 s |
| **Enter → AI starts talking** | **target ≤ 3.5 s, acceptable ≤ 5 s** |

If this feels slow in practice, the first fix is to speak the first sentence
as soon as it's complete. `ReplyDelta` already provides the text for that.

## Models and first run

### Storage and manifest

Models live in `models/<id>/` in the app's data folder, next to `progress.db`
(`~/Library/Application Support/oh-my-deutsch` on macOS,
`%APPDATA%\oh-my-deutsch` on Windows, `~/.local/share/oh-my-deutsch` on Linux). That folder isn't a cache folder, so the
system won't purge it.
`voice/models.rs` holds a manifest in code:

| Id | What | Source | Size |
| --- | --- | --- | --- |
| `parakeet-tdt-0.6b-v3-int8` | encoder, decoder, joiner, tokens | sherpa-onnx release archive | ≈ 650 MB |
| `piper-de_DE-thorsten-high` | VITS model, config, `espeak-ng-data/` | sherpa-onnx `tts-models` release archive | ≈ 110 MB |
| more `piper-de_DE-*` voices | as above | same | 60–110 MB each |

Each entry has a URL, a SHA-256, a size, and the files expected after
unpacking. The spike pins the exact URLs and hashes.

- **Download:** `ureq` streams to `<id>.partial`. A retry resumes with an HTTP
  `Range` request, and progress reaches the setup sheet over a channel. Then
  the SHA-256 is checked, and the archive is unpacked with macOS's
  `/usr/bin/tar -xjf`, so no archive crate is needed. A model counts as
  installed when its folder has every expected file. Downloads run in the
  background with a cancel flag.
- **Removing models:** a *Remove models…* item in the Voice pane's `⋯` menu
  deletes the folder, after a confirmation that shows the size.

### Microphone permission

- The `.app` needs `NSMicrophoneUsageDescription` in its Info.plist, or macOS
  refuses access without asking. Add it through cargo-bundle's
  `osx_info_plist_exts`, with this text: "Oh My Deutsch listens while you hold
  Space, to transcribe your German. Audio never leaves this Mac." As built:
  first through cargo-bundle, now in `packaging/macos/Info.plist`, which
  `scripts/package-macos` uses. Not yet checked with the real prompt.
- Under `cargo run`, macOS asks on behalf of the **terminal app**, and the
  permission belongs to that app.
- `Microphone` reports a denial as `SpeechError::PermissionDenied`, and the
  footer shows the denied state.
- On Windows, `Microphone` never reports `PermissionDenied`: a denial comes
  through cpal as an input error ending in "(os error -2147024891)",
  `E_ACCESSDENIED`. `voice::mic` recognizes it by that number, since the text
  before it is in the system's language. Not yet seen on a real machine.

## Using the chat engine

The engine in `src/chat/` is used **as built**:

- `Conversation::start(&ChatConfig { spoken: true, .. })`. In spoken mode the
  Partner prompt already asks for no markdown, emoji or lists, with short
  sentences. The Tutor prompt already treats the text as transcribed speech
  and ignores punctuation, capitalisation and transcription slips.
- `send(partner_said, transcript)` after review. The Tutor gets the same
  text.
- `ReplyDone { text }` triggers TTS. `ReplyDelta` is only shown as a
  "Thinking…" state.
- `interrupt()` for barge-in while Waiting.
- `Feedback` → correction card. `TurnFailed`, `Status` → the chat's error
  states.
- Sessions, resume and the re-seed fallback work unchanged.

One small prompt change is proposed in [Shared changes](#shared-changes).
Nothing else in the engine changes.

## Persistence

The same three tables as text chat. One new column distinguishes voice chats:

```sql
ALTER TABLE conversations ADD COLUMN spoken INTEGER NOT NULL DEFAULT 0;
```

It's added as a new entry in the store's migration list, never by editing a
shipped one.

- `create_conversation(…, spoken)` sets it.
- `conversations(spoken)` filters, so the Conversation Recent list shows only
  text chats and Voice's shows only spoken ones.
- Turns store the **sent** text (the transcript after review), so feedback,
  underlines and recurring mistakes work exactly as in text chat. Spoken
  chats count towards the recurring-mistake focus too.
- Audio isn't stored.
- Voice settings (voice id, speed, hide text) live in a `VoiceSettings`
  global, saved as JSON in the store's `settings` table (key `voice`,
  migration 5) since 2026-12-06, so they last across launches. They're set in
  a chat's header or in *Settings › Voice*; `ui::voice::update_settings`
  saves every change. Defaults: Thorsten, 1.0×, off.

## Testing

I can't speak or listen, so everything that can run without a human is
automated. The rest is a short manual checklist for the owner.

### Step 0: spike

Before any UI, a throwaway `examples/voice_spike.rs`:

1. Build with the `sherpa-onnx` crate. Note the build time, the binary size,
   and whether it needs `cmake`, which the Command Line Tools don't include.
2. Load Parakeet v3 int8. Third parties confirm it runs in sherpa-onnx, but
   sherpa-onnx's own model list only names v2. Load Thorsten high.
3. Round trip: Piper speaks 20 German sentences, and Parakeet transcribes
   them. Print each pair, the word error rate, and the timings.
4. Pin the model URLs and SHA-256 values for the manifest.

**Go:** it builds without new system tools, and the timings fit the budget.
**No-go fallback:** wrap the native CLI tools instead (sherpa-onnx's
`sherpa-onnx-offline` and `sherpa-onnx-offline-tts` binaries, or `whisper-cli`
from whisper.cpp), the same way `claude` is wrapped. `voice::stt` and
`voice::tts` keep their API, so only those two files change.

### Unit tests (always run, no models)

- `VoiceTurn`: every transition in the diagram, including Esc in Recording
  and Review, re-record, empty transcript, barge-in in Waiting (emits
  `Interrupt`) and in Speaking (emits `StopPlayback`), and Feedback arriving
  in any state.
- TTS text clean-up: markdown, emoji, abbreviations.
- Models: "installed" detection from a temp folder, SHA-256 mismatch handling,
  and resuming a partial download. The resume test uses a tiny local HTTP
  responder on `127.0.0.1` in the test, or a `Read` source behind the same
  function.

### Model tests (`#[ignore]`, need the downloaded models)

Run with `cargo test -- --ignored`. They're skipped with a message if the
models aren't installed.

- **Round trip:** the spike's 20 sentences as fixtures in
  `src/voice/fixtures.rs`. Piper → Parakeet, with the word error rate
  (case and punctuation ignored) below a threshold set from the spike's
  result. The sentences include umlauts, ß, numbers, separable verbs and the
  learner's typical vocabulary.
- **Speed:** speech at 0.8× is longer than at 1.0×, and both still transcribe
  correctly.

The owner chose not to record clips, so accented speech is tested by ear in
the app. The round trip only proves the plumbing and native-speaker accuracy.

### Pipeline test (`#[ignore]`, needs models, no hardware)

A `SamplesInput: AudioInput` feeds Piper's audio into a real `SpeechState` in a
`gpui::test`. It drives the full turn: hold → release → `Final(transcript)` →
Enter → `Conversation` against a fake chat model → `ReplyDone` → Synthesizer → a `Player` writing to an
in-memory sink instead of the speakers. It asserts the transcript, the reply, non-empty audio and the
state back at Idle. A second case barges in during playback and asserts that
playback stopped and a new recording started.

This tests the engine wiring, not the views, which fits the "no UI tests"
convention.

### Latency bench

`cargo run --release --example voice_bench` runs the round-trip sentences
through STT and TTS on the owner's Mac. It prints the median and worst time for
each stage against the [budget](#latency-budget). The app also logs stage
timings to stderr when `OMD_VOICE_TIMING=1`, including the LLM time, which the
bench can't measure without the real CLI.

### Screenshots

Voice scenes in `cargo screenshots`: start screen, setup sheet, voice chat
idle, recording (driven by `SamplesInput`, so the waveform moves), review,
speaking with listening practice on, and microphone denied (a test input that
returns `PermissionDenied`). The scenes reach these states through
`#[cfg(feature = "screenshots")]` hooks, like the other scenes, and need no
audio hardware.

### Manual checklist (owner, real hardware)

- [ ] First launch of the `.app`: the permission prompt shows the usage text.
      Under `cargo run`: the prompt names the terminal app.
- [ ] Deny, then allow in System Settings: the footer state updates on the next
      Space.
- [ ] Hold Space for 1 s and for 20 s. Key repeat doesn't restart the recording.
- [ ] Accented speech: about 10 sentences of your own. Note anything misheard
      and any mistake the transcript "fixed".
- [ ] Barge-in while Thinking and while Speaking.
- [ ] AirPods: connect and disconnect mid-chat, for both input and output.
- [ ] Speed 0.8× and 1.2× are audible, and Slower works.
- [ ] Listening practice hides the text, then reveals it.
- [ ] Download: cancel at 50 % and resume, turn Wi-Fi off mid-download, and
      remove the models.
- [ ] Enter → first audio feels within the budget.

## Shared changes

At the owner's request these were made on `design/voice`, for the coordinator
to cherry-pick, as with the chat thread. As built:

1. **`Cargo.toml`:** turn on the `speech` feature of `gpui-kit`, and add
   `sherpa-onnx`, `piper-phonemize`, `cpal`, `ureq` and `sha2` (see
   [As built](#as-built) for why `cpal` and `piper-phonemize` replace `rodio`).
   `rubato` and `objc2-av-foundation` from the first draft aren't needed,
   because GPUI Kit covers them.
2. **Bundle:** `NSMicrophoneUsageDescription` in the `.app`'s Info.plist, now
   `packaging/macos/Info.plist` (see [Microphone permission](#microphone-permission)).
3. **`app.rs` / `main.rs`:** a `Section::Voice` labelled "Voice", icon
   `IconName::Mic`, after Conversation, holding a `ChatPane` in spoken mode;
   `ui::voice::init` in `main.rs` sets the voice globals. A Go menu item on
   Cmd-4 in `menu.rs`; Progress moves to Cmd-5.
4. **Store:** the `spoken` column (as a new migration),
   `create_conversation(…, spoken)` and `conversations(spoken)`. The
   Conversation pane passes `spoken = false`.
5. **Chat UI:** `ChatPane::new(spoken, …)`, with the setup card and the
   spoken Recent list in spoken mode; `goal` and `rate_limit_text` in
   `conversation.rs` made public for `VoiceView`. The text chat's behaviour
   doesn't change.
6. **Chat prompts:** not changed; see [As built](#as-built).
7. **Docs:** the Voice section in ARCHITECTURE.md (module layout, `voice`
   module, dependencies, models folder) and the README roadmap.
8. **Screenshots:** the voice scenes in `examples/screenshots.rs`, which
   imports `src/voice/` like the other modules.

## Risks

| Risk | Mitigation |
| --- | --- |
| Parakeet v3 doesn't load in sherpa-onnx (only v2 is listed upstream) | The spike checks it first. Parakeet v2 is English-only, so the fallback is Whisper large-v3-turbo, through sherpa-onnx or `whisper-cli`. |
| The `sherpa-onnx` crate needs `cmake` or adds a lot of build time | Measured in the spike. Fallback: wrap its prebuilt CLI binaries. |
| Piper sounds synthetic | Try the other German Piper voices from the picker. A better local voice later means a new `tts.rs` backend. |
| Accented speech is misheard | Review step, re-record; the manual checklist. A bigger model (Whisper) is the next step, per the owner. |
| STT "fixes" the learner's grammar | Accepted for now; see [Later](#later). |
| The `Microphone` permission check misses a case and macOS records silence | A recording that is all silence shows "Didn't catch that"; the manual checklist covers deny → allow. |
| Hold-to-talk conflicts with focused inputs | Space only records while no text input is focused; the mic button always works. |

## Later

Not in v1. Kept so they aren't lost:

- **STT grammar-fixing mitigations.** STT models lean towards grammatical
  German, which can hide weak endings (`den/dem`, `-e/-en`, `ein/einen`).
  Options:
  - **Measure it.** Record about 20 sentences with deliberate mistakes, run
    them through Parakeet and Whisper, and count the mistakes each one fixes.
  - **Underline low-confidence words** in the review field, using the
    model's per-token scores.
  - **Say so in the Tutor prompt.** It already gets a "transcribed speech"
    rule. It could also be told that missing endings may be recognition
    artefacts.
  - **If Whisper is used:** temperature 0, no conditioning on the previous
    text, and an initial prompt written in learner style. Watch for Whisper's
    German hallucination on silence ("Untertitel im Auftrag des ZDF").
  - **Store the raw transcript** next to the sent text (a `heard` column) to
    see how often the learner edits it.
- **Speaking the first sentence early** from `ReplyDelta`, if the whole-reply
  latency feels slow.
- **Hands-free mode** with voice activity detection (Silero VAD is in
  sherpa-onnx). It needs headphones or echo cancellation, which cpal doesn't
  expose.
- **Replay my recording** in the review step, to hear your own pronunciation
  (kept in memory only).
- **Other STT/TTS models:** Whisper large-v3-turbo, a bigger model per the
  owner's plan; Moonshine's streaming German (MIT); and macOS system voices
  (local, but not open source).

## Research notes

Checked on 2026-11-29 to 2026-12-01. Figures without a source are from memory
and are verified in the spike.

**STT**

| Model | German | Size | Licence | Rust | Notes |
| --- | --- | --- | --- | --- | --- |
| **Parakeet TDT 0.6B v3** | yes, 25 EU languages | ≈ 650 MB int8 | CC-BY-4.0 | sherpa-onnx | Fast on CPU, punctuation, word timings. A transducer, less inclined than Whisper to rewrite. **Chosen.** |
| Whisper large-v3-turbo | strong | 0.55–1.6 GB | MIT | `whisper-rs` (moved to Codeberg) or sherpa-onnx | Best-known German accuracy; rewrites and hallucinates more. The upgrade path. |
| Moonshine (streaming) | yes, new | small | MIT (the legacy non-streaming non-English models are non-commercial) | C API, no Rust crate | Live partials; accuracy unknown. |
| Canary 1B v2 | yes | ≈ 1 GB+ | CC-BY-4.0 | NeMo / Python | Out (Python). |
| distil-whisper | English-focused | | MIT | | Out. |
| Vosk German | yes, weaker | 45 MB–1.9 GB | Apache-2.0 | `vosk` | Most literal output, but too inaccurate on accented speech. |

**TTS**

| Model | German | Licence | Rust | Notes |
| --- | --- | --- | --- | --- |
| **Piper (thorsten, kerstin, eva_k, ramona, …)** | yes | engine now GPL-3 (`piper1-gpl`), voices vary (thorsten CC0) | sherpa-onnx runs the voice files | Fast on CPU. espeak-ng (GPL-3) does the phonemes, which is fine for a personal app. **Chosen.** |
| macOS system voices | yes, good | proprietary | objc2 | Local, but not open source. |
| Chatterbox Multilingual | yes | MIT | Python only | Best quality of the open models, but **retired in Aug 2026**. |
| Kokoro-82M | **no German** | Apache-2.0 | ONNX | Out. |
| XTTS-v2 | yes | Coqui Public Model Licence (non-commercial), Coqui closed | Python | Out. |
| F5-TTS | community fine-tunes only | non-commercial weights | Python | Out. |
| Parler-TTS multilingual | yes | Apache-2.0 | Python | Slow. Out. |
| Sesame CSM | English only | Apache-2.0 | Python | Out. |
