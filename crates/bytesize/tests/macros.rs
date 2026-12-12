//! Use the macro through the main crate without a direct macro dependency.

#![cfg(feature = "macros")]

use bytesize::{ByteSize, bytesize};

#[test]
fn byte_size_literal_in_a_constant() {
    const LIMIT: ByteSize = bytesize!("1.5 GiB");

    assert_eq!(LIMIT, ByteSize::mib(1536));
}
