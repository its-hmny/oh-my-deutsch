---
name: gpui-kit-field-notes
description: Hands-on gotchas for gpui-kit 1.2 (official GPUI 0.3.0), found while building the oh-my-deutsch app on macOS and Linux. Use alongside the gpui-kit skill when adding or upgrading the dependency, fixing compile errors from guessed APIs, following OS dark mode, dialogs and the Alt menu bar, or verifying the running app (headless Wayland, screenshots, simulated clicks and keys).
---

# GPUI Kit field notes (gpui-kit 1.2.0, GPUI 0.3.0)

These are practical notes that complement the official `gpui-kit` skill. That
skill's Coding Guides still apply; read them for architecture decisions. Before
relying on any signature here, check it against the source in
`~/.cache/oh-my-deutsch/cargo/registry/src/*/gpui-0.3.0`, `gpui-component-1.2.0`
or `gpui-kit-1.2.0`.

The `gpui-kit` and `gpui-kit-design-guides` skills next to this one are
unedited copies of `skills/` in longbridge/gpui-kit at the tag of the version we
pin (now v1.2.0); only their LICENSE files are ours. On an upgrade, replace them
with the new tag's copies and update these notes.

## Dependency

- `gpui-kit = "=1.2.0"` from crates.io is the whole dependency. It brings the
  official `gpui =0.3.0` and its `gpui_platform*` crates, re-exported as
  `use gpui_kit::*;`, so there's no git dependency on zed-industries/zed and no
  separate `gpui` dependency. (`gpui-pre-macros` 0.3.16 is still in the tree, for
  the Kit's own macros; `gpui-pre` itself is gone.) Commit `Cargo.lock`.
- The minimum Rust version is 1.100: `gpui-macros` and `gpui-pre-macros` use
  `str::trim_prefix`. No crate declares it, so an older toolchain fails with
  E0658 rather than a clear message.
- From 1.0 the Kit's own API follows semver; GPUI's re-exported API can still
  change, but only in a 1.x minor release, listed in its notes.
- macOS needs only the Xcode Command Line Tools (`runtime_shaders`, no offline
  `metal` compiler). Linux draws with Vulkan.

## APIs agents tend to guess wrong

- `gpui_kit::open_window(options, cx, build)` is asynchronous: it returns
  `Task<Result<(AnyWindowHandle, Entity<V>)>>`, and the builder must be
  `'static` (no borrowed locals). `.await` it in `cx.spawn(..)`, or
  `.detach_and_log_err(cx)`; dropping the task cancels the window. Anything that
  needs the window handle, such as menu actions bound to it, goes after the
  `.await`. `TestAppContext::add_window` is still synchronous.
- In GPUI 0.3.0 `AsyncApp::update(|cx| ..)` returns the closure's value, not a
  `Result`; `AnyWindowHandle::update(cx, ..)` still returns a `Result`.
- `gpui_kit::open_window` wraps your view in `Root` itself. Return the plain
  view; don't build another `Root`.
- `window.open_dialog(..)` and `open_alert_dialog(..)` return a `DialogId`. A
  closure that must return `()` needs a `;` after them.
- `WindowBounds::centered(display: Option<DisplayId>, size, cx)` takes a
  display first. Pass `None` for the primary display.
- There's no `font_semibold()` / `font_medium()`. Use
  `.font_weight(FontWeight::SEMIBOLD)`.
- Sidebar navigation:
  `Sidebar::new(id).header(SidebarHeader::new().child(..)).child(SidebarMenu::new().children(items))`,
  where each item is `SidebarMenuItem::new(label).icon(IconName::..).active(bool).on_click(cx.listener(..))`.
- Only about 110 icons are in `component::IconName` (see
  `gpui-kit-assets-1.2.0/default-icons.txt`). For example, there's no `Book`;
  `BookOpen` does exist. `IconName` is `#[non_exhaustive]`, so a `match` on it
  needs a `_` arm.
- `#[derive(IntoElement)]` + `impl RenderOnce` is a good fit for stateless
  panes. Pass `cx: &App` into helpers that read `cx.theme()`.

## Dark mode / OS appearance

`gpui_kit::init` always starts in Light mode. To follow the OS, do this in the
root view's constructor (`new(window: &mut Window, cx: &mut Context<Self>)`):

```rust
Theme::sync_system_appearance(Some(window), cx);
let sub = cx.observe_window_appearance(window, |_, window, cx| {
    Theme::sync_system_appearance(Some(window), cx);
    window.refresh();
});
// keep `sub: Subscription` in a field, or it is dropped and stops firing
```

`Theme` comes from `gpui_kit::component::Theme`.

## Dialogs, menus and keys (behavior since 1.2)

- A confirm `AlertDialog` whose OK button is `Primary` focuses OK, so Enter
  confirms. Give every destructive confirm `.ok_variant(ButtonVariant::Danger)`:
  Cancel keeps the focus and Enter cancels.
- On Windows and Linux a lone Alt tap or F10 gives the `AppMenuBar` the
  keyboard, unless a key binding uses that key. That takes the focus out of a
  text field: the next letter goes to the menu bar, and Escape hands the focus
  back. AltGr doesn't trigger it: GPUI reads Alt from xkb's Mod1, and AltGr is
  Level3 (Mod5) in the usual layouts, so typing umlauts with it is safe.
- `AppMenuBar` items whose action nothing handles are disabled while something
  has the focus (Edit › Undo with no text field focused, for instance).
- `window.prompt(..)` has no native dialog on Linux (Wayland or X11). GPUI
  draws its fallback: unstyled, with no keyboard handling, and clicks go through
  its backdrop to the view below. Use `open_alert_dialog` for anything the user
  should answer there.

## Layout and scrolling

- A `flex_1()` child grows to fit its content unless you also give it
  `min_h_0()` (in a column) or `min_w_0()` (in a row). Without that, an inner
  `overflow_y_scroll()` never scrolls, and wide tables push the pane past the
  window edge. Add `overflow_hidden()` too if scrolled content should be
  clipped at the container's edge.
- Scroll containers need an id: `.id("…").overflow_y_scroll()`.
- `overflow_y_scrollbar()` keys its scroll position on the call site, so
  every view drawn by the same helper shares one position. Give each one its
  own `.id(..)`.

## Verifying the running app on Linux (Wayland)

`Window::render_to_image()` isn't implemented on Linux in GPUI 0.3.0 (it bails
with "not implemented for this platform"), so neither `helpers/screenshots` nor
the driver's `screenshot` command works there. Run the app in a headless sway
instead and take pictures with `grim`; nothing shows on the real desktop.

- Start sway headless, at the scale you want to look at. The Wayland socket path
  must stay under ~108 bytes, so leave `XDG_RUNTIME_DIR` alone (sway picks a free
  `wayland-N`) and keep `SWAYSOCK` short:

  ```sh
  printf 'output HEADLESS-1 resolution 2400x1600 scale 2\ndefault_border none\n' > sway.conf
  WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
    WAYLAND_DISPLAY= SWAYSOCK=/run/user/$UID/omd-sway.sock sway -c sway.conf &
  ```

- Run the app with `WAYLAND_DISPLAY=wayland-N` (the new socket in
  `/run/user/$UID`) and `XDG_DATA_HOME` pointed at a temporary folder, so it
  never touches the real progress database or the downloaded models.
- `grim -o HEADLESS-1 shot.png` takes the picture, at the output's scale.
- Drive it with GPUI Kit's driver: the app has a `driver` feature.
  `GPUI_KIT_DRIVER=stdin cargo run --features driver`, then one command per line
  on stdin, each answered with a JSON line: `click label:Progress`,
  `find role:button` (what selectors can reach), `key ctrl-2`, `type Hallo`,
  `quit`. It works in debug builds only.
- Real keyboard events, for what the driver can't show (a lone Alt, AltGr, the
  desktop's keymap): `wtype` against the headless socket. Each `wtype` run
  creates a new virtual keyboard that the app must bind first, so start with
  `-s 1200` (a pause in ms), and send a whole sequence in one run: a new
  keyboard between steps can drop the menu bar's keyboard focus. The headless
  seat has no pointer; use the driver for clicks.
- Back-up and restore open portal file dialogs, which appear on the real
  desktop even from a headless sway. Leave them out of unattended runs.

## Verifying a window on macOS

`screencapture` and System Events clicks fail unless the terminal has Screen
Recording and Accessibility permission. Verify inside the process instead:

- `Window::render_to_image()` returns an `image::RgbaImage` at the display's
  scale. It needs `gpui-kit` with `features = ["test-support"]`; in this repo,
  `helpers/screenshots` does it for every main screen.
- If the window isn't on a visible display, it doesn't repaint after state
  changes, so captures repeat the old frame. Call `window.draw(cx).clear(cx)`
  right before `render_to_image()`.
- To simulate a click, use `window.dispatch_event(PlatformInput::MouseMove|MouseDown|MouseUp(..), cx)`
  with `MouseButton::Left`, `click_count: 1`, `..Default::default()`. Positions
  are in logical pixels, which is half the image's pixel coordinates at 2×.
  Send the `MouseMove` first, call `window.draw(cx).clear(cx)`, and wait a
  moment before `MouseDown`/`MouseUp`. Otherwise buttons may miss the click,
  because they haven't registered the hover yet. (The driver above does this
  for you, by label.)
- To press keys, use `window.dispatch_keystroke(Keystroke::parse("cmd-e")?, cx)`.
  To type text into an `Input`, send one keystroke per character with
  `key_char = Some(ch.to_string())` set.
- To scroll, use `PlatformInput::Scroll(ScrollEvent { position, delta: ScrollDelta::Pixels(point(px(0.), px(-600.))), .. })`.
- Drive the sequence from `cx.spawn(async move |cx| ...)`, waiting with
  `cx.background_executor().timer(..)` between steps.
