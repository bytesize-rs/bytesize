## ByteSize

<!-- oxfmt-ignore-start -->

[![crates.io](https://img.shields.io/crates/v/bytesize?label=latest)](https://crates.io/crates/bytesize)
[![Documentation](https://docs.rs/bytesize/badge.svg?version=2.9.0)](https://docs.rs/bytesize/2.9.0)
![Version](https://img.shields.io/badge/rustc-1.85+-ab6000.svg)
![Apache 2.0 licensed](https://img.shields.io/crates/l/bytesize.svg)
<br />
[![Dependency Status](https://deps.rs/crate/bytesize/2.9.0/status.svg)](https://deps.rs/crate/bytesize/2.9.0)
[![Download](https://img.shields.io/crates/d/bytesize.svg)](https://crates.io/crates/bytesize)

<!-- oxfmt-ignore-end -->

<!-- cargo-rdme start -->

`ByteSize` is a semantic wrapper for byte count representations.

Features:

- Pre-defined constants for various size units (e.g., B, KB, KiB, MB, MiB, ... EB, EiB).
- `ByteSize` type which presents size units convertible to different size units.
- Arithmetic operations for `ByteSize`.
- `FromStr` impl for `ByteSize`, allowing for parsing string size representations like "1.5KiB" and "521TiB".
- Enable `deser-0_10` (Rust 1.88 or later) to read byte counts or size strings with `deser` and write display strings. Use `bytesize::deser::ExactBytes` for exact byte counts.
- Serde support for binary and human-readable deserializers like JSON.
- Enable `schemars-1` to derive `schemars::JsonSchema` on types with `ByteSize` fields. The input schema accepts byte counts and strings. The output schema describes Serde's strings.

### Examples

Construction using SI or IEC helpers.

```rust
use bytesize::ByteSize;

assert!(ByteSize::kib(4) > ByteSize::kb(4));
```

Display as human-readable string.

```rust
use bytesize::ByteSize;

assert_eq!("518.0 GiB", ByteSize::gib(518).display().iec().to_string());
assert_eq!("556.2 GB", ByteSize::gib(518).display().si().to_string());
assert_eq!("518.0G", ByteSize::gib(518).display().iec_short().to_string());
assert_eq!("4.0 Kib", ByteSize::b(512).display().iec_bits().to_string());
assert_eq!("4.1 kb", ByteSize::b(512).display().si_bits().to_string());
```

By default, `1G` means one gigabyte. Use `ParseOptions` to read short units as binary units or to reject ambiguous input.

```rust
use bytesize::{ByteSize, ParseOptions, ShortUnits};

assert_eq!("1G".parse::<ByteSize>(), Ok(ByteSize::gb(1)));

let mut options = ParseOptions::default();
options.short_units(ShortUnits::Iec);

assert_eq!(options.parse("1G"), Ok(ByteSize::gib(1)));
assert_eq!(options.parse("1GB"), Ok(ByteSize::gb(1)));
```

Arithmetic operations are supported.

```rust
use bytesize::ByteSize;

let plus = ByteSize::mb(1) + ByteSize::kb(100);
println!("{plus}");

let minus = ByteSize::tb(1) - ByteSize::gb(4);
assert_eq!(ByteSize::gb(996), minus);
```

<!-- cargo-rdme end -->
