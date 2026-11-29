# Vendored drm-ffi 0.9.1

This is the published [drm-ffi 0.9.1 crate](https://crates.io/crates/drm-ffi/0.9.1),
from [its crates.io archive](https://static.crates.io/crates/drm-ffi/drm-ffi-0.9.1.crate).
The archive SHA-256 is
`51a91c9b32ac4e8105dec255e849e0d66e27d7c34d184364fb93e469db08f690`,
matching Hearthspace's original lockfile. The published VCS metadata identifies
revision [`08dee22f0dcfa4a73a18ca3a954d4f7c2c749c03`](https://github.com/Smithay/drm-rs/tree/08dee22f0dcfa4a73a18ca3a954d4f7c2c749c03).
All published files, including the MIT license and standalone lockfile, are
preserved. Cargo excludes this package from workspace membership and applies it
through the root crates.io patch. The workspace lockfile controls runtime builds;
the published standalone lockfile controls the isolated dependency tests.

The runtime repair backports upstream commit
[`85aa46537ea66694e8a23caae25f578fb085701d`](https://github.com/Smithay/drm-rs/commit/85aa46537ea66694e8a23caae25f578fb085701d),
merged for [PR 250](https://github.com/Smithay/drm-rs/pull/250). An empty modes
vector must still provide a nonzero mode capacity and scratch pointer when
`force_probe=false`. Otherwise the second ioctl silently forces a hardware probe.
The latest published drm-ffi release remained 0.9.1 when checked on 2026-11-28.

The only additional source change delegates the existing connector query to a
private callback-taking function. Production passes the same ioctl; tests replace
only that external kernel boundary. Six regressions cover empty cached queries,
queries without a modes buffer, populated modes, hotplug during the size/data
sequence, explicit probes, and ioctl failures. The public API is unchanged.
The complete delta, including those tests, is recorded in
[the maintained patch](../../patches/drm-ffi-cached-connector-probe.patch).

Run `cargo test --locked --manifest-path vendor/drm-ffi/Cargo.toml --lib` from the
repository root. The two empty-connector regressions fail with the upstream
backport removed while retaining the test seam. Native acceptance must also
measure startup and preview/Keep/rollback with multiple connected displays;
unit tests establish query correctness, not hardware mode compatibility.

Refresh from a compatible published crate containing the upstream fix, verify its
archive checksum, and preserve its notices. Remove the Cargo override, vendor
package, and patch only after the ioctl regressions and native mode-switch checks
pass against the replacement. See the [patch ledger](../../patches/README.md#drm-empty-connector-cached-queries).
