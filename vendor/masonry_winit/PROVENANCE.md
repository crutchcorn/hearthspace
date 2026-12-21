# Vendored masonry_winit

Source: [Xilem/Masonry 0.5.0 at `07621435`](https://github.com/linebender/xilem/tree/07621435189ae95f8cb0513066d745ef700b1774/masonry_winit), Apache-2.0.

The upstream runtime `src/`, README and license are retained. `Cargo.toml.orig`
is the unmodified upstream manifest; `Cargo.toml` resolves package, dependency
and lint inheritance from the same release workspace. Example/benchmark targets
and their resources are omitted. Other Linebender packages use the same exact
Git revision. Rust 1.100 or newer is required by this release.

Local functional changes: Initial per-window properties (`src/window.rs` and render-root creation),
retired-window presentation, and native Wayland clipboard transport.

See the [patch ledger](../../patches/README.md) for the independent patches,
contracts, upstream basis, regressions and removal conditions. Refresh from a
compatible upstream source, resolve its workspace manifest values, and reapply
only repairs still required. Remove each patch only when unmodified upstream
passes its behavioral and real-window acceptance. Preserve the remaining repairs
and notices until their separate removal conditions are met.
