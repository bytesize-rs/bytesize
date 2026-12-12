# Changelog

## Unreleased

## 2.8.0

- Make `ByteSize` unit accessors, `ByteSize::display()`, and all `Display` style selectors `const`.
- Add the `schemars-1` feature to implement `schemars::JsonSchema` for `ByteSize`.
- Add `Unit::bytes()` and `Unit::symbol()`. Implement `Copy`, `Eq`, and `Hash` for `Unit`. If a closure now borrows a `Unit` and fails to compile, use `move` to capture it by value.
- Add `ByteSize::from_unit_checked()` to convert a unit count to bytes and return `None` on overflow.
- Add `ByteSize::as_unit()` to express a byte count in the selected unit.
- Allow only spaces and horizontal tabs as whitespace between a number and its unit.
- Add `ByteSize::ZERO`, `ByteSize::MAX`, and `ByteSize::is_zero()`.
- Add checked and saturating arithmetic methods to `ByteSize`.
- Parse bare decimal byte counts with no unit (e.g., `"500.0"`) as bytes, consistent with bare integers like `"500"`.
- Implement `core::error::Error` for `UnitParseError` even when `std` is disabled.
- Fix floating-point rounding errors when parsing fractional byte counts (e.g., `"2.01 KB"` now gives 2010 bytes instead of 2009).
- Honor field width, fill, and alignment for all `ByteSize::display()` styles.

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
