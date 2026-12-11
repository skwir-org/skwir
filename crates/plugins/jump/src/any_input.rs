//! What the plugin reads of other programs (zoxide's list) given what no
//! file should hold: never a panic. The recently used files are the
//! platform's (`skwir_platform::recent`).

use proptest::prelude::*;
use skwir_core::testing::{bytes, mutated};

proptest! {
    #[test]
    fn zoxide_s_list(input in prop_oneof![
        mutated(&b"  12.5 /home/a/projects/skwir\n   3.0 /home/a/My Files/caf\xc3\xa9\n"[..]),
        bytes(512),
    ]) {
        let _ = crate::zoxide::parse(&input);
    }
}
