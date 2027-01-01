# Development setup

The toolchain is pinned in [`mise.toml`](../mise.toml) and installed by [mise](https://mise.jdx.dev),
per project rather than system-wide: Rust (with clippy and rustfmt), Node, pnpm and `cargo release`.
Nothing needs rustup, Node or pnpm installed globally.

## First time

1. Install mise and hook it into your shell, either with `mise activate` or with its shims on
   `PATH` ([mise's guide](https://mise.jdx.dev/getting-started.html)).
2. Install the system libraries below.
3. In the repository:

   ```sh
   mise trust      # once per clone: mise.toml sets environment variables, so mise asks first
   mise install    # Rust, Node, pnpm, cargo-release, at the versions in mise.toml
   pnpm install    # the mobile app's packages
   cargo build     # the first build compiles GPUI and takes a few minutes
   ```

Then `cargo`, `pnpm` and `node` resolve to the pinned versions anywhere inside the repository,
in git worktrees of it too. To bump a version, change it in `mise.toml` and run `mise install`.

## Where things go

`mise.toml` keeps this project's downloads in one folder of their own, so they don't mix with
other projects and go away together:

| What                                  | Where                                                                                |
| ------------------------------------- | ------------------------------------------------------------------------------------ |
| Rust toolchain (rustup)               | `~/.cache/oh-my-deutsch/rustup`                                                      |
| Downloaded crates, `rustup` itself    | `~/.cache/oh-my-deutsch/cargo`                                                       |
| pnpm's package store                  | `~/.cache/oh-my-deutsch/pnpm-store`                                                  |
| Node, pnpm, cargo-release             | `~/.local/share/mise/installs/`, shared with other projects pinning the same version |
| Build output, speech library download | `target/` in the repository and in each worktree                                     |
| Packages                              | `node_modules/` and `mobile/node_modules/`, likewise                                 |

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

## Cleaning up

When you're done with the project:

```sh
rm -rf ~/.cache/oh-my-deutsch      # Rust toolchain, crates, pnpm store
rm -rf <repository>                # and any worktrees still outside it; with them target/ and node_modules/
mise prune                         # Node, pnpm and cargo-release versions no remaining project uses
rm -rf ~/.local/share/oh-my-deutsch  # the desktop app's data, if you don't want your progress any more
```

`mise prune` keeps a version that another project still pins, and it forgets this project once
its folder is gone. To remove mise itself as well: `mise implode`.
