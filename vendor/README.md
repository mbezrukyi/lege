# Vendored crates

Each folder here is a crate from crates.io with one change applied: two crates
of GPUI 0.3.0, `unicode-bidi` 0.3.18 and `fontdb` 0.23.0. The workspace takes
them through `[patch.crates-io]`.

- `gpui_platform_linux` holds `pr67766.diff`: Zed's pull request
  [67766](https://github.com/zed-industries/zed/pull/67766), which stops the
  X11 refresh loop while a window is idle.
- `gpui_renderer_wgpu` holds `pr452.diff`: GPUI's pull request
  [452](https://github.com/zed-industries/gpui/pull/452), which asks for
  Vulkan alone and falls back to Vulkan with OpenGL when no hardware Vulkan
  card fits. The diff leaves out the hunk of `RELEASE_NOTES.md`. Delete the
  folder, the diff and the line in `[patch.crates-io]` when a release of
  GPUI holds the pull request.
- `unicode-bidi` holds `pr142.diff`: the fix in pull request
  [142](https://github.com/servo/unicode-bidi/pull/142) of `unicode-bidi`.
  Without it, brackets after an isolated run can stand on the wrong side of
  the run. The diff leaves out the rest of the pull request. Delete the
  folder, the diff and the line in `[patch.crates-io]` when a release of
  `unicode-bidi` holds the pull request.
- `fontdb` holds `shared-font-files.diff`, a change of our own that is in no
  pull request. Each text system has its own `Database`, and without the change
  each one maps the same font file again. With it, all of them share one
  mapping. After every font was shown, `just measure` gives 3 to 5 MiB less
  with it, all of it pages of font files that the system can take back. The
  page tables, which `just measure` leaves out, are 0.5 MiB smaller. The diff
  also replaces a deprecated constant, since the compiler warns about the
  crates in this folder. When `cosmic-text` moves to a new version of `fontdb`,
  copy that crate over the folder and run
  `patch -p1 < ../shared-font-files.diff` inside it.

To move to a new version of `gpui`, copy the new crate from the cargo
registry over its folder and run `patch -p3 < ../<its diff>` inside it.
