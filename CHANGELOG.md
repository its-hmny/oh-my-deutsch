# Changelog

All notable changes to Oh My Deutsch. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the
policy in [docs/RELEASING.md](docs/RELEASING.md).

Add a line under Unreleased with each change worth telling: Added, Changed,
Fixed or Removed. `cargo release` turns the section into the release's own.

## [Unreleased]

## [0.7.1] - 2027-01-02

### Fixed

- The Mac package builds again. 0.7.0 was never published because its .dmg
  couldn't be built, so 0.7.1 is the first release with 0.7.0's changes.

## [0.7.0] - 2027-01-02

### Added

- Conversation and Voice can run on a cloud model instead of the one on your
  computer: Claude (Anthropic) or ChatGPT (OpenAI), chosen in Settings › Chat
  model, with an API key from your own account, kept in the system keychain.
  Claude Haiku 5.5 and GPT-6 Luna are the defaults; the bigger models are in
  the Model menu. What you write or say is then sent to that provider, and the
  app says so wherever it's chosen. The reply and the check run at the same
  time, each chat shows the tokens it used, and being offline, a wrong key, a
  rate limit or an empty account each get their own message. The model on your
  computer stays the default.
  This version updates the progress database to count those tokens, so going
  back to an earlier version afterwards isn't supported.
- In the phone app's development build, the keyboard opens in the answer's
  language: German for lesson answers, irregular verbs and English → German
  vocabulary, English for prefix verbs and German → English vocabulary. The
  language's keyboard has to be enabled on the phone (in Gboard's languages on
  Android).

### Removed

- The phone app's umlaut keys under answer fields: the German keyboard, which
  now opens by itself, has the umlauts and ß.

### Changed

- On Windows and Linux the chat model runs on the GPU through Vulkan, as it
  does with Metal on a Mac: a chat's first reply and first check come several
  times sooner, and the processor stays free while the model writes. Without a
  working Vulkan driver it runs on the processor as before. Settings › Chat
  model shows where it runs, and "Use the GPU" turns it off.
- On Windows and Linux, pressing Alt or F10 on its own opens the menu bar
  from the keyboard: arrows move through the menus, Enter picks, Escape goes
  back to where you were. Alt Gr, for typing special characters, doesn't.
- In that menu bar, items that do nothing where you are, such as Undo or Paste
  with no text field in use, are greyed out, as they are on a Mac.
- A dropdown, such as the chat model's provider, opens with the option already
  chosen highlighted.
- The phone app opens a lesson up to four times faster: it draws the first
  screen of the lesson straight away and the rest right after, a few blocks and
  table rows at a time, and the lesson list counts each lesson's exercises
  without parsing them.

## [0.6.0] - 2027-01-01

### Added

- A **Lesson review (Wiederholung)** drill: short sessions of single exercise
  items from the lessons you've done, mixed across lessons and exercise types,
  with spaced repetition like the other drills. Set it up by level, unit and
  exercise type. Items you haven't reviewed yet lean towards lessons done long
  ago and the exercise types you score lowest on. It has its own Progress tab,
  with accuracy by exercise type and by unit, and the menu shortcut ⇧⌘6.
- After three or more days without practice, opening a lesson you haven't done
  offers a 5-minute review of earlier lessons first. Skip it, or take it and
  carry on to the lesson.
- The phone app has the lesson review too, with its warm-up before a new lesson
  and its Progress tab.
- A **Cases (Kasus)** drill: 220 sentences with a gap and a cue word (der, ein,
  kein), answered on a grid of cases × genders. A wrong answer is explained, and
  the right word in the wrong cell is called out as a slip. The details walk
  from the trigger to the case, the gender and the form, and a two-way
  preposition's sentence is shown next to its pair. Set it up by case, trigger
  and cue word. Its Progress tab shows weak spots by case and gender, case
  mix-ups, accuracy by trigger and the share of slips. Menu shortcut ⇧⌘7.
- The phone app has the cases drill too, with one tap on the grid to answer, and
  its Progress tab.

### Changed

- Conversation and Voice run on a chat model on your own computer, Gemma 4 E4B
  through a built-in llama.cpp, instead of Claude Code: a one-time download of
  about 4.6 GB, no account, and nothing you write leaves the computer.
  Settings › Providers is now Settings › Chat model.
- Feedback shows as it comes: the corrected sentence first, then each
  explanation as soon as it's written.
- Explanations and category labels are in English only.

### Removed

- The Claude Code provider and its settings (location, model, effort).
- The "English" switch in the Feedback and Corrections panels.

### Fixed

- A lesson's reading text no longer breaks lines mid-sentence where the source
  wrapped it; dialogues still show one turn per line.
- Setting up Voice failed with "damaged" for everyone: the speech recognizer's
  download was replaced upstream, and the app now expects the new one.
- A model download that stalls or drops partway now picks up where it left off
  by itself, instead of failing or hanging.

## [0.5.0] - 2026-12-22

### Added

- A phone app for iOS and Android, with Lessons, Drills and Progress. It has no
  download yet: it runs from source in Expo Go, as its
  [README](https://github.com/its-hmny/oh-my-deutsch/blob/main/mobile/README.md)
  describes. The downloads below are the desktop app's.
- The phone app's Lessons tab: every unit and lesson, the reader, and the
  exercises, scored and saved as on the desktop, with umlaut keys and the return
  key moving to the next answer.
- The phone app's Drills tab: all five drills with their setup screen, due
  counts, feedback, "I was right" and the session summary, as on the desktop.
- The phone app's Progress tab: the overview, lessons and each drill over 7,
  30 or 90 days or all time, with the desktop's figures, charts and tables.
- The phone app opens on a splash screen with its icon, which stays until your
  progress is loaded instead of showing an empty screen.

### Changed

- In a wide window, lessons, Settings and the Conversation and Voice start pages
  sit in the middle of the window instead of against its left edge. A lesson's
  back button and its action bar line up with the text.
- On Linux with GNOME, the window has GNOME's own title bar, with its close,
  minimise and maximise buttons, and the menus sit below it. The app opens
  through XWayland for this, because GNOME gives Wayland apps no title bar.
- In the phone app, a lesson's tables fit the screen instead of scrolling
  sideways: a table that doesn't fit is set in smaller type, and one that still
  doesn't is drawn as cards, a row each, with every column labelled.

### Fixed

- A typed answer with a typographic apostrophe (’), as phones type it, counts
  the same as one with '.

## [0.4.0] - 2026-12-09

### Added

- Downloads for every release: a disk image for Macs with Apple Silicon, an
  installer and a portable zip for Windows, and a `.deb` and a tarball for Linux,
  with their checksums. [docs/INSTALL.md](docs/INSTALL.md) says how to install
  them and open them the first time.
- On Windows the app has its icon in the taskbar, Alt+Tab and Explorer, and
  needs no Visual C++ Redistributable.
- Settings → Providers: whether Claude Code works (with Check again), where it is
  (or choose it by hand), and the model and effort chats use.
- On Windows and Linux the window has a menu bar in its title bar, with the same
  commands and shortcuts as on macOS: File (Back Up, Restore, Settings, Exit),
  Edit, Go and Help (About). The window draws its own title bar and buttons,
  which GNOME under Wayland doesn't provide.

### Changed

- Voice unpacks its downloaded models itself instead of calling the system `tar`,
  so setup works on Windows and on Linux without the `bzip2` tool.
- When Claude Code is missing or not signed in, Conversation and Voice say how
  to fix it, with Check again and a way to Settings → Providers.

### Removed

- The old `Syllabus/` notes: `content/lessons/CURRICULUM.md` maps every topic.

### Fixed

- Conversation and Voice find Claude Code on Windows (`claude.exe` from the native
  installer).
- On Windows, no console windows open next to the app or for Claude Code, and the
  taskbar groups the app's windows under its own name. On Linux, the window
  carries the app's id, so the taskbar groups it too.
- Voice: when the microphone is off or fails, the message fits the system. On
  Windows it says where to turn microphone access on and opens that settings
  page; on Linux it points to the sound settings.
- Settings and Voice show the full path to the app's folders on Windows, where
  `~` means nothing. Settings › Data no longer suggests iCloud Drive for backups.
- The light theme uses the same orange buttons and chart colours as the dark one.

## [0.3.0] - 2026-12-07

### Added

- Drills: every noun, irregular verb and prefix verb the lessons teach is now
  drilled: 681 more nouns, 25 more irregular verbs and 81 more prefix verbs.
  Drill levels now follow the lesson that first teaches each word.
- Chat: ten more role-play scenarios, among them Im Bürgeramt, Eine Reklamation,
  Einen Einbruch melden and Telefonat mit der Ausländerbehörde.
- Lessons: the C1 units, 14 Sprache & Stil and 15 Argumentieren & Wissen
  (114 lessons). Drills, Progress, Conversation and Voice offer a C1 level,
  with the C1 words in the drills and six C1 chat topics and four scenarios.
- Lessons: A1 and A2 now teach common verbs they already used, such as
  beginnen, treffen, mitbringen and anbieten.

## [0.2.0] - 2026-12-07

### Added

- Lessons: the B2 units, 12 Arbeitswelt & Wissenschaft and 13 Politik & Kultur,
  completing the curriculum (102 lessons with 08-10), with B2 chat topics and scenarios.
- Backups: back up and restore your progress from the File menu or Settings → Data.
  Restoring keeps a copy of the current data first.
- Settings (⌘,): Data and Voice pages. Voice preferences now survive a restart.
- Lessons: 08-10 Das Datum, on calendar dates; A1 now teaches Schule, Geld and
  Ende, and 08-04 deshalb and trotzdem.
- Drills: 39 more nouns in the article drill.

### Changed

- Shortcuts use Ctrl instead of ⌘ on Windows and Linux.
- Lessons: the Merke boxes are now Tipp boxes, the one kind of note.

### Fixed

- Lessons: a whole-course review fixed wrong statements and answer keys, added
  about 60 missing answer alternatives, and made every lesson agree on plurals
  (Käse, Kunst, Geld, Kaffee, Tee, Technik). The 02-08 opposites now drill as
  separate words.
- Vocabulary drills: every English prompt asks for one German word, and a word
  has the same meanings in every lesson. Words that lessons used before
  teaching them now have a Wortschatz row or a gloss.
- Vocabulary drills: words from grammar lessons now show up under a topic filter;
  every lesson sets a topic.
- Chat: topics and scenarios link lessons at or below their own level.
- Tests: content checks for plurals, prompts, meanings, lesson layout,
  cross-references and chat links, plus a report of untaught words.

## [0.1.0] - 2026-12-06

### Added

- Lessons: units A1 to B1 of the curriculum, each lesson ending with exercises.
- Drills: articles, prefix verbs, irregular verbs and vocabulary in both
  directions, each with a setup screen.
- Conversation: a German chat with Claude, with every message checked.
- Voice: the same chat out loud, with speech recognition and playback.
- Progress: practice stats from the local database.
- About Oh My Deutsch in the app menu, showing the version.
