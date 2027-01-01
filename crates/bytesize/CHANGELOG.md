# Changelog

## Unreleased

- Add `ParseOptions` and `ShortUnits` to interpret single-letter prefixes such as `G` as SI or IEC units, or to reject them. The default remains SI.

## 2.9.0

- Add the `deser-0_10` crate feature to support (de)serializing with `deser` v0.10.
- Add `serde::serialize_as_bytes()` function to serialize exact byte counts without rounding.

## 2.8.0

- Restrict whitespace other than spaces and horizontal tabs between a number and its unit.
- Fix floating-point rounding errors when parsing fractional byte counts (e.g., `"2.01 KB"` now gives 2010 bytes instead of 2009).
- Parse bare decimal byte counts with no unit (e.g., `"500.0"`) as bytes, consistent with bare integers like `"500"`.
- Honor field width, fill, and alignment for all `ByteSize::display()` styles.
- Add `ByteSize::checked_add()` method to return `None` on overflow.
- Add `ByteSize::checked_sub()` method to return `None` if the result would be negative.
- Add `ByteSize::checked_mul()` method to return `None` on overflow.
- Add `ByteSize::checked_div()` method to return `None` on division by zero.
- Add `ByteSize::saturating_add()` method to return the maximum byte count on overflow.
- Add `ByteSize::saturating_sub()` method to return zero if the result would be negative.
- Add `ByteSize::saturating_mul()` method to return the maximum byte count on overflow.
- Add `ByteSize::from_unit_checked()` method to convert a unit count to bytes and return `None` on overflow.
- Add `ByteSize::as_unit()` method to express a byte count in the selected unit.
- Add `Unit::bytes()` method to get the number of bytes in one unit.
- Add `Unit::symbol()` method to get the canonical unit symbol.
- Implement `Copy` for `Unit`.
- Implement `Eq` for `Unit`.
- Implement `Hash` for `Unit`.
- Add `ByteSize::ZERO` for a size of zero bytes.
- Add `ByteSize::MAX` for the largest representable byte count.
- Add `ByteSize::is_zero()` to check whether a size is zero.
- Make `ByteSize::as_kb()` method `const`.
- Make `ByteSize::as_kib()` method `const`.
- Make `ByteSize::as_mb()` method `const`.
- Make `ByteSize::as_mib()` method `const`.
- Make `ByteSize::as_gb()` method `const`.
- Make `ByteSize::as_gib()` method `const`.
- Make `ByteSize::as_tb()` method `const`.
- Make `ByteSize::as_tib()` method `const`.
- Make `ByteSize::as_pb()` method `const`.
- Make `ByteSize::as_pib()` method `const`.
- Make `ByteSize::as_eb()` method `const`.
- Make `ByteSize::as_eib()` method `const`.
- Make `ByteSize::display()` method `const`.
- Make `Display::iec()` method `const`.
- Make `Display::iec_short()` method `const`.
- Make `Display::si()` method `const`.
- Make `Display::si_short()` method `const`.
- Make `Display::iec_bits()` method `const`.
- Make `Display::si_bits()` method `const`.
- Add the `schemars-1` crate feature to implement `schemars::JsonSchema` for `ByteSize`.
- Implement `core::error::Error` for `UnitParseError` even when `std` is disabled.

## 2.7.1

- Values which round up during display now show the higher unit, e.g., `1024.0 KiB` is now `1.0 MiB`.
- Ignore leading/trailing spaces/tabs during parsing.

## 2.7.0

- Remove no-alloc support because it removed `ByteSize::display()` when default features were disabled.

## 2.6.0

- Add display styles for IEC and SI bit units.

## 2.5.0

- Honor precision when a width is set with formatting args.
- Add `#[no_alloc]` support.

## 2.4.2

- Improve accuracy of parsing large non-decimal byte count strings.

## 2.4.1

- Fix rounding error near power-of-unit boundaries.

## 2.4.0

- Implement `Sum` for `ByteSize`.
- Minimum supported Rust version (MSRV) is now 1.85.

## 2.3.1

- Fix unit truncation in error strings.

## 2.3.0

- Add `Unit` enum.
- Add `UnitParseError` type.

## 2.2.0

- Add `ByteSize::as_*()` methods to return equivalent sizes in KB, GiB, etc.

## 2.1.0

- Support parsing and formatting exabytes (EB) & exbibytes (EiB).
- Migrate `serde` dependency to `serde_core`.

## 2.0.1

- Add support for precision in `Display` implementations.

## v2.0.0

- Add support for `no_std` targets.
- Use IEC (binary) format by default with `Display`.
- Use "kB" for SI unit.
- Add `Display` type for customizing printed format.
- Add `ByteSize::display()` method.
- Implement `Sub<ByteSize>` for `ByteSize`.
- Implement `Sub<impl Into<u64>>` for `ByteSize`.
- Implement `SubAssign<ByteSize>` for `ByteSize`.
- Implement `SubAssign<impl Into<u64>>` for `ByteSize`.
- Reject parsing non-unit characters after whitespace.
- Remove `ByteSize::to_string_as()` method.
- Remove top-level `to_string()` method.
- Remove top-level `B` constant.
