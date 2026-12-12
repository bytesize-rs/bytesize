//! Test byte size literals from a caller's crate.

use bytesize::ByteSize;
use bytesize_macros::bytesize;

#[test]
fn constant_byte_size() {
    const LIMIT: ByteSize = bytesize!("1.5 GiB");

    assert_eq!(LIMIT, ByteSize::mib(1536));
}

#[test]
fn matches_runtime_parser() {
    for (literal, size) in [
        ("500", bytesize!("500")),
        ("2.01 KB", bytesize!("2.01 KB")),
        ("\t.5\tki ", bytesize!("\t.5\tki ")),
        ("1.1 EiB", bytesize!(r#"1.1 EiB"#)),
        ("1.9 B", bytesize!("1.9 B")),
        ("16 EiB", bytesize!("16 EiB")),
    ] {
        assert_eq!(size, literal.parse::<ByteSize>().unwrap(), "{literal}");
    }
}
