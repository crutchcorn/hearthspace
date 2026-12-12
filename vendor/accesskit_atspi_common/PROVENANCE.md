# Vendored AccessKit AT-SPI core

Source: published `accesskit_atspi_common` **0.21.2**, from
[revision `6d0a5fef`](https://github.com/AccessKit/accesskit/tree/6d0a5fef47a2b4a4395b8689eb6db9d35874f7f8/adapters/atspi-common).

The published runtime source, manifests, VCS metadata, README and changelog are
retained with Apache-2.0/MIT notices. Registry bookkeeping and the package lockfile
are omitted; the workspace lockfile owns resolution.

Adapter ordering is now fixed upstream; `src/context.rs` has no local changes.
The old adapter-order patch is retired, and its regression remains.

Remaining local changes are clipping-dependent interface registration in
`src/adapter.rs` and `src/adapter/filter_updates.rs`, followed by context-menu
action enumeration/dispatch in `src/node.rs` and inherited child-action refresh
in the adapter/helper. They use the current consumer's `NodeRef` and `FullNodeId`
and retain upstream cache events and multi-tree handling. Neither adds public API.

See the [patch ledger](../../patches/README.md) for each contract, upstream basis,
regression and removal condition. Refresh from the chosen published package;
apply clipping before context-menu changes and preserve notices. Run adapter-order,
clipping and action regressions plus real private AT-SPI bus acceptance before
removing any remaining override. A source inspection alone is not passing runtime
validation.
