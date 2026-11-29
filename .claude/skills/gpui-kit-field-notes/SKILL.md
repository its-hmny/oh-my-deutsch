---
name: gpui-kit-field-notes
description: Hands-on gotchas for gpui-kit 0.11 (GPUI as gpui-pre 0.3.14) on macOS, found while building the oh-my-deutsch app. Use alongside the gpui-kit skill when adding the dependency, fixing compile errors from guessed APIs, following OS dark mode, or verifying a GPUI app without screen access (screenshots, simulated clicks).
---

# GPUI Kit field notes (gpui-kit 0.11.0, macOS)

These are practical notes that complement the official `gpui-kit` skill. That
skill's Coding Guides still apply; read them for architecture decisions. Before
relying on any signature here, check it against the source in
`~/.cargo/registry/src/*/gpui-pre-0.3.14` or `gpui-component-0.11.0`.

## Dependency

- `gpui-kit = "=0.11.0"` from crates.io is the whole dependency. It brings
  `gpui-pre =0.3.14`, so there's no git dependency on zed-industries/zed.
  Commit `Cargo.lock`.
- macOS needs only the Xcode Command Line Tools. `runtime_shaders` is enabled,
  so the offline `metal` compiler isn't required. The minimum Rust version is
  1.92.

## APIs agents tend to guess wrong

- `WindowBounds::centered(display: Option<DisplayId>, size, cx)` takes a
  display first. Pass `None` for the primary display.
- There's no `font_semibold()` / `font_medium()`. Use
  `.font_weight(FontWeight::SEMIBOLD)`.
- `gpui_kit::open_window` wraps your view in `Root` itself. Return the plain
  view; don't build another `Root`.
- Sidebar navigation:
  `Sidebar::new(id).header(SidebarHeader::new().child(..)).child(SidebarMenu::new().children(items))`,
  where each item is `SidebarMenuItem::new(label).icon(IconName::..).active(bool).on_click(cx.listener(..))`.
- Only about 120 icons are in `component::IconName` (see
  `gpui-kit-assets-0.11.0/default-icons.txt`). For example, there's no `Book`;
  `BookOpen` does exist.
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

## Verifying a window without screen access

`screencapture` and System Events clicks fail unless the terminal has Screen
Recording and Accessibility permission. Verify inside the process instead:

- `Window::render_to_image()` returns an `image::RgbaImage` at 2× scale. It
  needs `gpui-kit` with `features = ["test-support"]`, so put it in a throwaway
  harness crate outside the repo. Use `#[path = ".../src/app.rs"] mod app;` to
  reuse the app's real modules.
- If the window isn't on a visible display, it doesn't repaint after state
  changes, so captures repeat the old frame. Call `window.draw(cx).clear(cx)`
  right before `render_to_image()`.
- To simulate a click, use `window.dispatch_event(PlatformInput::MouseMove|MouseDown|MouseUp(..), cx)`
  with `MouseButton::Left`, `click_count: 1`, `..Default::default()`. Positions
  are in logical pixels, which is half the image's pixel coordinates.
  Send the `MouseMove` first, call `window.draw(cx).clear(cx)`, and wait a
  moment before `MouseDown`/`MouseUp`. Otherwise buttons may miss the click,
  because they haven't registered the hover yet.
- To press keys, use `window.dispatch_keystroke(Keystroke::parse("cmd-e")?, cx)`.
  To type text into an `Input`, send one keystroke per character with
  `key_char = Some(ch.to_string())` set.
- To scroll, use `PlatformInput::Scroll(ScrollEvent { position, delta: ScrollDelta::Pixels(point(px(0.), px(-600.))), .. })`.
- In oh-my-deutsch, a harness that includes the app's modules with `#[path]`
  also needs a `content/` symlink next to its `Cargo.toml`, because
  `include_dir!` resolves paths from `$CARGO_MANIFEST_DIR`.
- Drive the sequence from `cx.spawn(async move |cx| ...)`, waiting with
  `cx.background_executor().timer(..)` between steps.
- To check the window exists without screen permission, call
  `CGWindowListCopyWindowInfo` from a tiny Swift script and filter on
  `kCGWindowOwnerName`.
