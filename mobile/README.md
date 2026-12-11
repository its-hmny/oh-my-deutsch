# Oh My Deutsch for phones

The mobile app: Lessons, Drills, Progress and Settings, built with Expo and React Native. It runs in
**Expo Go**, so it uses no native code of its own and needs no development build.

For now its screens are empty. The content is already bundled (`lib/content.ts`, from `content/bundle/`), and the progress store and answer checking are ported; the lesson and drill screens come next.

## Open it on your phone

You need Node 22.18 or later, pnpm 10, and the **Expo Go** app from the App Store or Google Play.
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

## Ported logic

Some of the desktop's Rust is ported to TypeScript here: answer checking
(`lib/practice/check.ts`), and the store with its Leitner boxes (`lib/store/`). Each keeps the
desktop's names, in camelCase, and its rules. Both apps run the cases in `helpers/parity/`, so
the two can't drift: change one, and the other's tests say what to follow.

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
- `components/`: the app's own components.
- `lib/content.ts`: the lessons, drills and chat entries, from `content/bundle/` (imported as
  `@content/…`), which `helpers/content-export` generates from `content/`.
- `lib/db/`: the SQLite database (`expo-sqlite`). Its schema is the repository's `migrations/`
  folder, which the desktop reads too, so a backup moves between the apps. `pnpm migrations` turns
  it into `migrations.generated.ts` (don't edit that); the app runs any missing steps on start.
- `lib/store/`: the progress store, a port of the desktop's `store/`: answers and Leitner boxes,
  lesson runs, drill setups, settings and the queries behind Progress. Screens get the app's one
  store with `useStore()`, and reload with `useStoreQuery()` after every write.
- `lib/practice/`: logic ported from the desktop's `practice/`: drill ids and answer checking.
- `test/`: what the tests share. `sqlite.ts` gives Jest a real SQLite database, Node's own
  (`node:sqlite`), behind the part of expo-sqlite's API the app uses, since expo-sqlite's native
  module can't run in Jest.
- `scripts/`: the theme and migrations scripts and the `Cargo.toml` version reader, TypeScript
  that Node runs as is.
