# Development setup

The toolchain is pinned in [`mise.toml`](../mise.toml) and installed by [mise](https://mise.jdx.dev),
per project rather than system-wide: Rust (with clippy and rustfmt), Node, pnpm, `cargo release`
and the JDK for the Android build. Nothing needs rustup, Node, pnpm, Java or the Android SDK
installed globally.

## First time

1. Install mise and hook it into your shell, either with `mise activate` or with its shims on
   `PATH` ([mise's guide](https://mise.jdx.dev/getting-started.html)).
2. Install the system libraries below.
3. In the repository:

   ```sh
   mise trust      # once per clone: mise.toml sets environment variables, so mise asks first
   mise install    # Rust, Node, pnpm, cargo-release, the JDK, at the versions in mise.toml
   pnpm install    # the mobile app's packages
   cargo build     # the first build compiles GPUI and takes a few minutes
   ```

Then `cargo`, `pnpm` and `node` resolve to the pinned versions anywhere inside the repository,
in git worktrees of it too. To bump a version, change it in `mise.toml` and run `mise install`.

## Android

Only for the mobile app's development build on an Android phone ([mobile/README.md](../mobile/README.md#on-an-android-phone-the-development-build)).
Expo Go and the checks don't need it.

```sh
mise install                            # the JDK (Temurin 17), if you skipped it
mise run android-sdk                    # the Android SDK, the emulator and one virtual device, about 6 GB
mise run android-sdk -- --no-emulator   # or the SDK without the emulator, about 2.5 GB
```

`mobile/scripts/android-sdk.sh` pins what it installs: Google's command-line tools (`sdkmanager`,
checked against Google's checksum), `platform-tools` (adb), the Android 37 platform, build-tools
37.0.0 and 36.0.0, NDK 27.1 and CMake 3.22.1 (the native modules compile C++), and for the emulator the
`emulator` package, the Android 16 Google APIs x86_64 system image and an `oh-my-deutsch` virtual
device (3 GB of RAM). Running it again installs only what's missing; it never installs other system
images. The first `pnpm android:dev` then downloads Gradle and the build's Maven packages, another
2–4 GB (about 4 GB here), and takes a while: 45 minutes over a slow connection.

With mise's shims on `PATH`, the SDK's tools (`adb`, `emulator`, `sdkmanager`) are on `PATH` only
inside mise and pnpm commands: run them as `mise x -- adb …`, or use `mise activate` in your shell.

## Where things go

`mise.toml` keeps this project's downloads in one folder of their own, so they don't mix with
other projects and go away together:

| What                                          | Where                                                                                |
| --------------------------------------------- | ------------------------------------------------------------------------------------ |
| Rust toolchain (rustup)                       | `~/.cache/oh-my-deutsch/rustup`                                                      |
| Downloaded crates, `rustup` itself            | `~/.cache/oh-my-deutsch/cargo`                                                       |
| pnpm's package store                          | `~/.cache/oh-my-deutsch/pnpm-store`                                                  |
| Android SDK, emulator                         | `~/.cache/oh-my-deutsch/android-sdk`                                                 |
| Android tools' settings, virtual devices      | `~/.cache/oh-my-deutsch/android-user`                                                |
| Gradle and the Android build's Maven packages | `~/.cache/oh-my-deutsch/gradle`                                                      |
| Node, pnpm, cargo-release, the JDK            | `~/.local/share/mise/installs/`, shared with other projects pinning the same version |
| The generated Android project                 | `mobile/android/` in the repository and in each worktree, not committed              |
| Build output, speech library download         | `target/` in the repository and in each worktree                                     |
| Packages                                      | `node_modules/` and `mobile/node_modules/`, likewise                                 |

`~/.cache` is `$XDG_CACHE_HOME` when that's set. Outside the toolchain, using the apps also writes:

- **The desktop app's data:** `~/.local/share/oh-my-deutsch` on Linux, with the progress database,
  Voice's models (several hundred MB once downloaded), past chats and backups. Backups you make go
  to the folder you choose, by default `~/Documents`.
- **Expo:** `~/.expo` once you sign in or use a tunnel, and Metro's cache in the system temp
  folder.

## System libraries

These come from the operating system, not from mise, Cargo or pnpm.

**Arch:**

```sh
sudo pacman -S --needed base-devel pkgconf cmake clang vulkan-headers spirv-headers shaderc \
  alsa-lib libxkbcommon libxkbcommon-x11 libxcb wayland vulkan-icd-loader fontconfig
```

plus the Vulkan driver for your GPU: `vulkan-intel`, `vulkan-radeon` or `nvidia-utils`.

**Debian or Ubuntu:** the list in the [README](../README.md#prerequisites), the same one CI installs.

What each is for:

| Library                                 | Needed for                                                    |
| --------------------------------------- | ------------------------------------------------------------- |
| C and C++ compiler (`base-devel`)       | SQLite's bundled C code, and linking the speech library (C++) |
| `pkgconf`                               | finding ALSA at build time                                    |
| `cmake`                                 | building llama.cpp, which runs the chat model, into the app   |
| `clang` (for libclang)                  | generating llama.cpp's Rust bindings at build time (bindgen)  |
| `vulkan-headers`, `spirv-headers`       | building llama.cpp's Vulkan backend (the chat model's GPU)    |
| `shaderc` (`glslc`)                     | compiling that backend's shaders at build time                |
| `alsa-lib`                              | audio playback and the microphone (Voice)                     |
| `libxkbcommon`, `libxkbcommon-x11`      | the keyboard                                                  |
| `libxcb`, `wayland`                     | the window, on X11 or Wayland                                 |
| `vulkan-icd-loader` and a Vulkan driver | drawing (GPUI renders with Vulkan)                            |
| `fontconfig`                            | finding fonts                                                 |

On a Linux desktop most of these are installed already, because the desktop itself uses them.
**Don't remove them when you're done with the project**: other programs depend on them. The
exceptions are the build tools `cmake`, `clang`, `vulkan-headers`, `spirv-headers` and `shaderc`:
if you installed them for this project alone, `sudo pacman -Rs cmake clang vulkan-headers
spirv-headers shaderc` removes them again.

**Android:** nothing to install. recent systemd (262 here) tags phones in USB debugging mode
for the logged-in user (`/usr/lib/udev/rules.d/70-uaccess.rules`), so neither the `android-udev`
package nor the `adbusers` group is needed, and the emulator uses KVM, which `/dev/kvm` opens to
every user on Arch. If `adb devices` shows a phone as `no permissions` on an older system, install
`android-udev` (`sudo pacman -S android-udev`) and replug it; remove it again with
`sudo pacman -Rns android-udev` when you're done.

## Cleaning up

When you're done with the project:

```sh
mise x -- adb kill-server          # stop adb, and close the emulator if it's running
rm -rf ~/.cache/oh-my-deutsch      # Rust toolchain, crates, pnpm store, Android SDK, emulator, Gradle
rm -rf <repository>                # and any worktrees still outside it; with them target/, node_modules/, mobile/android/
mise prune                         # Node, pnpm, cargo-release and JDK versions no remaining project uses
rm -rf ~/.local/share/oh-my-deutsch  # the desktop app's data, if you don't want your progress any more
```

Two Android leftovers sit outside the cache, because the tools read no variable for them: adb's
key in `~/.android` (the one your phone trusts), and an empty `~/.cache/JNA` (a Java library's temp
folder). Remove them too, with `rm -rf ~/.android ~/.cache/JNA`, if no other project of yours uses
adb or Java.

On the phone, uninstall **Oh My Deutsch** (its progress goes with it), and turn off USB debugging
in Developer options, which also forgets this computer's key.

`mise prune` keeps a version that another project still pins, and it forgets this project once
its folder is gone. To remove mise itself as well: `mise implode`.
