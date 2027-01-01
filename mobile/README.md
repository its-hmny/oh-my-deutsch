# Oh My Deutsch for phones

The mobile app: Lessons, Drills, Progress and Settings, built with Expo and React Native. On
Android it runs as a **development build**, the app's own native build with Expo's dev client in it,
installed on the phone over USB. It still opens in **Expo Go** too, without what needs the app's own
native code: the keyboard opening in the answer's language.

Lessons, Drills and Progress work: every unit and lesson, the reader and the exercises; all seven drills, from their setup screen to the end-of-session summary; and the desktop's Progress overview, lessons and drill tabs, with their charts, all saved to the progress store. The rest of Settings comes next.

## On an Android phone: the development build

The build runs on this computer, with the JDK and Android SDK that mise and `mise run android-sdk`
put in `~/.cache/oh-my-deutsch` ([setup](../docs/DEVELOPMENT.md#android)). `android/` is
generated from `app.config.ts` and not committed: change native settings there (or in a config
plugin) and run `pnpm android:prebuild`.

The development build is a separate app, **Oh My Deutsch** (`hmny.dev.oh_my_deutsch`).
It has its own progress database, so what you did in Expo Go doesn't show up in it, and Expo Go
stays installed as it was.

### Once, on the phone

1. Settings › About phone: tap **Build number** seven times to turn on Developer options.
2. Settings › System › Developer options: turn on **USB debugging**.
3. Plug the phone in, unlock it, and accept **Allow USB debugging?** with **Always allow from this
   computer**. `mise x -- adb devices` should now list it as `device`, not `unauthorized`.

No udev rules or groups are needed on Arch: systemd's own rules let the logged-in user reach a
phone in debugging mode. Without a cable: Developer options › **Wireless debugging** › Pair device
with pairing code, then `mise x -- adb pair <ip>:<port>` with that code, and
`mise x -- adb connect <ip>:<port>` with the port the Wireless debugging screen shows.

### Every day

```sh
pnpm android:dev      # builds, installs and opens the dev build, and starts Metro
```

The first build downloads Gradle and about 4 GB of packages, then compiles the native modules for
the connected device's processor: 45 minutes here the first time, about 20 for the emulator's
x86_64 after the phone's ARM. Later builds recompile only what changed, and only native changes
(a new native module, `app.config.ts`) need one. For JavaScript changes, start Metro and open the
installed app on it:

```sh
pnpm start:dev        # Metro for the dev build, in one terminal
pnpm android:open     # in another: adb reverse (the phone reaches Metro over the cable), then the app
```

The first time, the dev client opens its menu over the app; close it. Saving a file fast-refreshes
the app. Shake the phone, or run
`mise x -- adb shell input keyevent 82`, for the developer menu; press `j` in Metro for the React
Native DevTools (console, sources, the React components and profiler).

The emulator works the same way: `pnpm android:emulator` starts the `oh-my-deutsch` virtual device
(it uses about 3 GB of RAM while it runs, and draws with the computer's GPU: the emulator's own
check picks slow software rendering on Intel graphics), and `pnpm android:dev` installs on it when it's the only
device, or asks which one.

### Driving it from the command line

What an agent (or a script) uses, from `mobile/`. Shims don't put the SDK on `PATH`, so outside
`pnpm` scripts adb runs as `mise x -- adb`; with `mise activate` in your shell, plain `adb` works.

| What                  | Command                                                                  |
| --------------------- | ------------------------------------------------------------------------ |
| Devices connected     | `mise x -- adb devices -l`                                               |
| Build and install     | `pnpm android:dev` (or `pnpm exec expo run:android --no-bundler`)        |
| Open the app on Metro | `pnpm android:open`                                                      |
| Restart it            | `mise x -- adb shell am force-stop hmny.dev.oh_my_deutsch`, then open it |
| Screenshot            | `mise x -- adb exec-out screencap -p > /tmp/omd.png`                     |
| Logs, this app only   | `pnpm android:logs` (`-d` to print and stop)                             |
| JavaScript logs       | the Metro terminal, or the DevTools console                              |
| Tap, type, go back    | `adb shell input tap <x> <y>`, `input text <text>`, `input keyevent 4`   |
| The screen's elements | `adb exec-out uiautomator dump /dev/tty`                                 |
| Frame times (jank)    | `adb shell dumpsys gfxinfo hmny.dev.oh_my_deutsch` (`reset` first)       |
| Memory                | `adb shell dumpsys meminfo hmny.dev.oh_my_deutsch`                       |

Profiling: the React DevTools' **Profiler** tab (from `j` in Metro) records which components
render and for how long; DevTools' **Performance** tab records a Hermes CPU profile of the
JavaScript. A development build runs unminified with dev checks on, so time numbers are slower
than a release build's; compare like with like, or build a release variant
(`pnpm exec expo run:android --variant release`) for real timings.

## The keyboard's language

Each answer field asks for the keyboard in its answer's language, as Google Translate does:

| Where                                                   | Keyboard |
| ------------------------------------------------------- | -------- |
| Lessons: every typed exercise, Lesen questions included | German   |
| Drills › Irregular verbs, Vocabulary English → German   | German   |
| Drills › Prefix verbs, Vocabulary German → English      | English  |
| Drills › Lesson review                                  | German   |

An Übersetze group takes its language from its heading ("Translate into German"), and a test
fails if a heading names neither German nor English. Articles and Cases have no typed answer.

The phone only switches to a keyboard it has: on Android, add German in Gboard › Settings ›
Languages; on iPhone, in Settings › General › Keyboard › Keyboards. The globe key still switches
by hand.

React Native's `TextInput` has no prop for this, so it's a small local Expo module,
[`modules/keyboard-language`](modules/keyboard-language), which autolinking picks up. Its
`KeyboardLanguage` view wraps a field and says its language:

- **Android:** every `EditText` inside gets the language as its IME hint locale
  (`setImeHintLocales`), and a focused field's keyboard is restarted so the change shows at once.
  Gboard follows the hint.
- **iOS:** UIKit asks a responder's `textInputMode` for the keyboard. React Native's text fields
  don't override it, so the module adds an override to their class with `class_addMethod`, which
  picks the enabled keyboard whose language matches and otherwise answers as before. Nothing is
  swizzled, and if React Native ever overrides it itself, its version wins. This half hasn't been
  built yet: the first iOS development build, on a Mac, is its first compile.
- **Expo Go, the web and Jest** don't have the module: the view is a plain `View` and the keyboard
  stays as it is.

## In Expo Go

You need Node and pnpm, installed by `mise install` at the versions in [`mise.toml`](../mise.toml)
([setup](../docs/DEVELOPMENT.md)), and the **Expo Go** app from the App Store or Google Play.
The phone and the computer must be on the same Wi‑Fi.

```sh
pnpm install          # once, from the repository root or from mobile/
cd mobile
pnpm start
```

`pnpm start` prints a QR code. On iPhone, scan it with the Camera app; on Android, scan it from
Expo Go. The app opens in Expo Go and reloads whenever you save a file. Shake the phone for the
developer menu.

If the phone can't reach the computer (a guest network, a VPN, a firewall), start it with
`pnpm start --tunnel` instead. It's slower, and the first run installs `@expo/ngrok`.

## Checks

Run these in `mobile/`. CI runs the same ones (`.github/workflows/mobile.workflow.yml`).

| Command                 | What it checks                                                  |
| ----------------------- | --------------------------------------------------------------- |
| `pnpm typecheck`        | TypeScript, strict                                              |
| `pnpm lint`             | ESLint (Expo's rules), then Prettier; `pnpm format` fixes style |
| `pnpm test`             | Jest, with `jest-expo`                                          |
| `pnpm doctor`           | `expo-doctor`: dependency versions and config                   |
| `pnpm theme:check`      | that the theme matches the desktop's                            |
| `pnpm migrations:check` | that `lib/db/migrations.generated.ts` matches `migrations/`     |

Nothing here runs a simulator. As a smoke test, bundle the app for each system:

```sh
pnpm exec expo export --platform ios
pnpm exec expo export --platform android
```

### On the web, for screenshots

The app isn't meant for the web, but it bundles for it (`react-native-web`), which is the one way
to see its screens without a phone. Export it and serve the folder with the two headers
expo-sqlite's WebAssembly needs (`Cross-Origin-Opener-Policy: same-origin`,
`Cross-Origin-Embedder-Policy: require-corp`), then open it in a browser at a phone's size:

```sh
pnpm exec expo export --platform web --output-dir /tmp/omd-web
```

Layout, colours, text and tapping through the lessons match the phone well. It isn't the phone:
there's no keyboard (so no return key or keyboard avoidance), fonts are the browser's, and dark
mode needs the `dark` class on `<html>`, since the browser's dark setting doesn't reach NativeWind.

The app doesn't use expo-sqlite's `withExclusiveTransactionAsync`, which the web build lacks:
`lib/db/open.ts` runs transactions on the one connection and queues writes, on every platform.

## Ported logic

Some of the desktop's Rust is ported to TypeScript here: answer checking
(`lib/practice/check.ts`), a lesson's run through its exercises (`lib/practice/lesson.ts`, with
`practice/lesson.rs`'s tests), a drill's session queue and its setup (`lib/practice/session.ts`
and `setup.ts`), the store with its Leitner boxes (`lib/store/`), and the numbers behind Progress
(`lib/stats/`, from `stats/`), and the content's parser (`lib/content/`, from `content/src/`).
Each keeps the desktop's names, in camelCase, and its rules. For checking, sessions, setups, the
store, the Progress reports and parsing the content, both apps run the cases in
`helpers/parity/`, so the two can't drift: change one, and the other's tests say what to follow.

## Theme

The colours come from the desktop's GPUI Kit theme, so both apps look like one family.
`pnpm theme` turns it into `global.css` (the CSS variables NativeWind and react-native-reusables
use, light and dark) and `lib/theme.generated.ts` (the same colours, for code that can't take a
class name). Don't edit those two; change the desktop theme and run `pnpm theme`.

The app follows the phone's light or dark mode.

`scripts/paths.ts` names the files outside `mobile/` the app is built from. If they move, change it
there and in the workflow's `paths`.

## Version

The whole project has one version, the one in the root `Cargo.toml`. `app.config.ts` reads it
from there each time Expo starts or builds the app, so there's nothing to keep in step: bump
`Cargo.toml` and the app follows. Settings shows it.

## Layout

- `app/`: the screens, one file per route (Expo Router). `(tabs)/` holds the four tabs.
- `components/ui/`: components from [react-native-reusables](https://reactnativereusables.com),
  shadcn/ui for React Native. Add more with `pnpm dlx @react-native-reusables/cli@latest add <name>`.
- `components/`: the app's own components; `components/lessons/` holds the lesson screens: the
  reader that renders a lesson's blocks, and the exercises; `components/drills/` the drill screens:
  the setup form, each drill's session and the summary. `components/progress/` holds the Progress
  tabs. `components/charts/` draws bars and lines with `react-native-svg`, which Expo Go ships, so
  there's no chart library: a tap on a chart names the point under it, as the desktop's tooltip
  does.
- `modules/`: the app's own native modules: `keyboard-language`, above.
- `lib/content/`: the content, read straight from the repository's `content/`, the files the
  desktop embeds: Metro imports their `.md` and `.toml` as text (`text-transformer.js`), and
  `lib/content` parses them as the desktop's `content` crate does, with its parser ported
  (`lessons.ts`, `vocabulary.ts`), the drills' TOML read with smol-toml, and lesson Markdown turned
  into the reader's blocks with micromark (`markdown.ts`). The lesson list reads only front matter;
  a lesson's body and exercises are parsed when it's opened, and the drills when one is. A lesson
  may use only the Markdown the reader draws: both apps' tests check every lesson.
- `lib/course/`: the course as the screens see it: units, lessons, their blocks and exercise items
  (`types.ts`). `content.ts` is the one file that reads the lessons into them.
- `lib/drills/`: the drills' content as the screens see it (`types.ts`, read in `content.ts`
  only), and per drill what the desktop's drill views decide: the catalog for the
  setup, an item's prompt, hint and details card, and how an answer is checked. `cases.ts` holds
  the cases drill's declension table, cue words, triggers and items.
- `lib/db/`: the SQLite database (`expo-sqlite`). Its schema is the repository's `migrations/`
  folder, which the desktop reads too, so a backup moves between the apps. `pnpm migrations` turns
  it into `migrations.generated.ts` (don't edit that); the app runs any missing steps on start.
- `lib/store/`: the progress store, a port of the desktop's `store/`: answers and Leitner boxes,
  lesson runs, drill setups, settings and the queries behind Progress. Screens get the app's one
  store with `useStore()`, and reload with `useStoreQuery()` after every write.
- `lib/practice/`: logic ported from the desktop's `practice/`: drill ids, answer checking, a
  lesson's run, a drill's session and setup, the lesson review's weighting and warm-up rule
  (`review.ts`; its items are in `lib/course/review.ts`), and the cases drill's judging, hint and
  feedback (`cases.ts`).
- `lib/stats/`: the Progress numbers, ported from the desktop's `stats/`: periods and buckets,
  streaks, first-try accuracy, time practised, the Leitner replay, and the drill and lesson
  reports. `content.ts` is the one file that reads the content for them.
- `test/`: what the tests share. `sqlite.ts` gives Jest a real SQLite database, Node's own
  (`node:sqlite`), behind the part of expo-sqlite's API the app uses, since expo-sqlite's native
  module can't run in Jest.
- `scripts/`: the theme and migrations scripts and the `Cargo.toml` version reader, TypeScript
  that Node runs as is.
