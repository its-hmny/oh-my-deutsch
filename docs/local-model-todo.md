# The local chat model: what's left

The `desktop/local-model` branch moves Conversation and Voice from Claude Code
to a chat model on the learner's own computer: Gemma 3 4B, run in-process by
llama.cpp (`llama-cpp-2`, statically linked). The design is in
[design/chat.md](design/chat.md#the-chat-model).

The code is written, and it builds, lints and passes its tests on macOS. Tests
of the engine and the conversation run on a fake model. What follows couldn't be
done on the build machine (2026-12-15), and should be done before merging or
releasing.

## Why it's blocked

The build machine's company web filter (Cisco Secure Access) blocks
`huggingface.co`, `cdn-lfs.huggingface.co`, `ollama.com` and
`registry.ollama.ai`: they answer with Cisco's certificate and a `403` that
redirects to `block.sse.cisco.com`. crates.io and GitHub work, so the code could
be built, but no model file could be downloaded or tried. Everything below needs
either that filter lifted for Hugging Face, or the model file fetched on another
network and copied in by hand.

## 1. Pin the model file

`models::CHAT` (`desktop/src/models.rs`) has a placeholder: the URL points at
`main`, and the checksum is empty, so an install downloads and then fails as
damaged.

- [ ] Pick the file. The default is `gemma-3-4b-it-Q4_K_M.gguf` from
      `ggml-org/gemma-3-4b-it-GGUF`; check that it exists under that name.
      Google's QAT build (Q4_0, trained for 4-bit) may be better at the same
      size, if an ungated copy exists.
- [ ] Use a URL with a fixed revision, `…/resolve/<commit>/<file>`, so the
      file can't change under the checksum.
- [ ] Fill in `sha256` and the exact `size` (bytes). The size is an estimate
      now, so the progress bar is slightly off.
- [ ] Copy it in for testing, or download it through the app:
      `models/gemma-3-4b-it-q4_k_m/model.gguf` in the app's data folder (on
      macOS `~/Library/Application Support/oh-my-deutsch/models/`).
- [ ] `cargo test --release -p oh-my-deutsch -- --ignored install_all_models`
      downloads every model and checks them.

## 2. Try it with the real model

- [ ] `cargo test --release -p oh-my-deutsch -- --ignored real_model --nocapture`
      runs one Partner turn and one Tutor check on the real model and prints
      them, with timings (`chat/llama_tests.rs`).
- [ ] Things only the real model can confirm, each now an assumption in
      `chat/llama.rs`:
  - [ ] The kept prompts are reused: `clear_kv_cache_seq` succeeds with
        `swa_full`, so a second Partner turn and a second check read only the
        new part. Compare the time of a first and a second check.
  - [ ] llama.cpp picks its built-in Gemma template from the GGUF, and folds
        the system prompt into the first user turn.
  - [ ] Replies end on Gemma's end-of-turn token, not at `REPLY_TOKENS`.
  - [ ] Umlauts and „“ stream correctly when a token splits a character.
  - [ ] Stopping a reply (Esc, or talking over it in Voice) ends it within a
        token.
  - [ ] The grammar's fast path: how often the model's own pick is refused,
        and the time per token with and without it.
  - [ ] A long check fits in `CHECK_TOKENS` (800); one cut off fails as
        "Something went wrong (…)".
- [ ] Run the app: the download card on the Conversation and Voice start
      screens, Settings › Chat model, "Loading the model…", a whole chat in
      both sections, reopening a saved chat, Retry on a failed reply and on
      failed feedback, the Gemma Terms link.

## 3. Is 4B good enough?

The question the user asked first: are the corrections good enough at 4B?

- [ ] A test set of about 30 learner sentences with known mistakes, A1–B1:
      from the app's own saved chats, or a learner corpus with corrections
      (Falko, MERLIN). Include correct sentences, which a small model tends
      to "correct" anyway.
- [ ] For each: missed errors, correct text flagged, wrong categories,
      `original` not in the text (dropped by `Feedback::tidy`), and how good
      the German and English explanations are.
- [ ] Partner replies at A1, A2 and B1, in a free chat, a topic and a
      role-play: level, staying in role, never correcting, ending with a
      question.
- [ ] If 4B isn't good enough, try in this order:
  - [ ] Gemma 3 12B (about 8 GB, needs 16 GB of RAM): a new `Model` entry
        and maybe a choice in Settings › Chat model, suggested by the
        machine's RAM.
  - [ ] Gemma 4 E4B. The llama.cpp in `llama-cpp-sys-2` 0.1.161 knows the
        `gemma4` architecture (E2B, E4B, 26B-A4B, 31B). Check its licence and
        German first. Its chat template may not be one of llama.cpp's
        built-ins, which `apply_chat_template` relies on.
  - [ ] Prompt changes before a bigger model: more worked examples, or
        dropping `explanation_en` and translating on demand, which also
        halves the check's length.

## 4. Speed and memory

All estimates so far, from memory bandwidth (design/chat.md#latency).

- [ ] Time per token and the first load on this M4 (Metal), and on a
      CPU-only Windows or Linux laptop.
- [ ] Memory while a chat is open: weights (about 2.5 GB) plus the context.
      Two roles × 4,096 tokens with `swa_full` is an estimated 1.1 GB of
      cache at f16; `LlamaContext::print_memory_breakdown` shows the real
      numbers. If it's too much, lower `CONTEXT_PER_ROLE` (3,072 looks
      enough: about 2,500 tokens for the Partner's window, prompt and reply)
      or quantize the cache to q8_0.
- [ ] Voice: Enter → the Partner starts talking, against the 3.5 s target in
      design/voice.md. The Tutor's check now runs after the reply on the same
      model, so it arrives later than it did with Claude.

## 5. Build and release on every system

Only the macOS build was tried.

- [ ] CI (`ci.workflow.yml`) on Windows and Linux: `llama-cpp-sys-2` needs
      CMake and libclang (for bindgen). The GitHub runners should have both;
      on Windows, set `LIBCLANG_PATH` if bindgen can't find it.
- [ ] Windows: `package-windows.ps1` checks that the `.exe` needs no Visual C++
      runtime. `LLAMA_STATIC_CRT=1` in `.cargo/config.toml` should keep llama.cpp
      on the static runtime too; confirm with that check, and that there's no
      LNK4098 warning.
- [ ] Linux: the `.deb`'s dependencies (`dpkg-shlibdeps`) gain `libstdc++6`,
      which every system has. OpenMP is off, so there's no `libgomp`.
- [ ] Old CPUs: llama.cpp is built with `GGML_NATIVE=OFF` and its default
      x86 flags (AVX, AVX2, FMA, F16C), so a CPU without AVX2 (before 2013)
      would crash. Decide whether that's acceptable.
- [ ] How much the release build and the installers grew, and how much
      longer CI takes (llama.cpp compiles from scratch on every release build).
      On macOS so far: the release binary is 82.8 MB, it links no new shared
      library (`otool -L` lists only system ones, with Metal built in), and a
      clean release build of llama-cpp-2 took about 2.5 min on the M4. Not yet
      compared with `main`.
- [ ] `cargo screenshots` on a Retina screen: Conversation and Voice now show
      the chat model's setup card, and Settings › Providers became
      `settings-chat-model`. Delete `docs/screenshots/settings-providers-*.png`
      and add the new images.

## 6. Later

- [ ] The GPU on Windows and Linux: llama.cpp's Vulkan backend (the
      `vulkan` feature). It needs the Vulkan SDK on CI and the Vulkan loader on
      the user's machine, so the app must still start, on the CPU, without it.
- [ ] Networks like the build machine's: say clearly when a download is
      blocked (it shows a generic "Download failed (…)" now), and maybe
      accept a model file the learner already has.
- [ ] Third-party notices: the app ships none yet. llama.cpp is MIT, the Gemma
      weights come under the Gemma Terms of Use (linked from the setup card),
      Parakeet is CC-BY-4.0.
- [ ] The `partner_session` and `tutor_session` columns are unused. They're in
      the migrations shared with the phone app, so dropping them is a new
      migration for both.
