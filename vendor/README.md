# Vendored crates

`gpui-pre-linux` is the crate `gpui-pre-linux` 0.3.16 from crates.io with
`pr67766.diff` applied: Zed's pull request
[67766](https://github.com/zed-industries/zed/pull/67766), which stops the X11
refresh loop while a window is idle. The workspace takes it through
`[patch.crates-io]`.

To move to a new version of `gpui-pre`, copy the new `gpui-pre-linux` from
the cargo registry over this folder and run
`patch -p3 < ../pr67766.diff` inside it.
