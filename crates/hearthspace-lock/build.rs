// Activate the build dependency's runtime loader feature for pam-sys's bindgen.
// Remove when pam-sys enables it itself or no longer generates these bindings.
use bindgen as _;

fn main() {}
