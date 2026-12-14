# Vendored crates

Each folder here is a crate of GPUI 0.3.0 from crates.io with one pull
request applied. The workspace takes them through `[patch.crates-io]`.

- `gpui_platform_linux` holds `pr67766.diff`: Zed's pull request
  [67766](https://github.com/zed-industries/zed/pull/67766), which stops the
  X11 refresh loop while a window is idle.
- `gpui_renderer_wgpu` holds `pr452.diff`: GPUI's pull request
  [452](https://github.com/zed-industries/gpui/pull/452), which asks for
  Vulkan alone and falls back to Vulkan with OpenGL when no hardware Vulkan
  card fits. The diff leaves out the hunk of `RELEASE_NOTES.md`. Delete the
  folder, the diff and the line in `[patch.crates-io]` when a release of
  GPUI holds the pull request.

To move to a new version of `gpui`, copy the new crate from the cargo
registry over its folder and run `patch -p3 < ../<its diff>` inside it.
