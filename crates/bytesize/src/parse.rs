use alloc::string::String;
use core::str;

use super::ByteSize;

impl str::FromStr for ByteSize {
    type Err = String;

    #[inline]
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        bytesize_parser::parse_bytes(value).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use alloc::{format, string::ToString as _, vec::Vec};

    use bigdecimal::{BigDecimal, ToPrimitive as _};
    use quickcheck_macros::quickcheck;

    use super::*;
    use crate::Unit;

    #[test]
    fn unit_metadata() {
        fn assert_traits<T: Copy + Eq + core::hash::Hash>() {}
        assert_traits::<Unit>();

        const KIB: u64 = Unit::KibiByte.bytes();
        const SYMBOL: &str = Unit::KibiByte.symbol();
        assert_eq!((KIB, SYMBOL), (1024, "KiB"));

        for (unit, symbol, bytes) in [
            (Unit::Byte, "B", 1),
            (Unit::KiloByte, "kB", crate::KB),
            (Unit::MegaByte, "MB", crate::MB),
            (Unit::GigaByte, "GB", crate::GB),
            (Unit::TeraByte, "TB", crate::TB),
            (Unit::PetaByte, "PB", crate::PB),
            (Unit::ExaByte, "EB", crate::EB),
            (Unit::KibiByte, "KiB", crate::KIB),
            (Unit::MebiByte, "MiB", crate::MIB),
            (Unit::GibiByte, "GiB", crate::GIB),
            (Unit::TebiByte, "TiB", crate::TIB),
            (Unit::PebiByte, "PiB", crate::PIB),
            (Unit::ExbiByte, "EiB", crate::EIB),
        ] {
            assert_eq!(unit.bytes(), bytes, "{symbol}");
            assert_eq!(unit.symbol(), symbol);
            assert_eq!(symbol.parse::<Unit>().unwrap(), unit);
        }
    }

    macro_rules! assert_parse_ok {
        ($input:expr, $bytes:expr) => {
            let input = $input;
            let bytes = $bytes;

            assert_eq!(
                input.parse::<ByteSize>(),
                Ok(ByteSize(bytes)),
                "Expected {input:?} to parse as {bytes} bytes"
            );
        };
    }

    macro_rules! assert_parse_err {
        ($input:expr) => {
            let input = $input;
            assert!(
                input.parse::<ByteSize>().is_err(),
                "Expected a parse error for {input:?}"
            );
        };
        ($input:expr, $message:literal) => {
            let input = $input;
            assert_eq!(
                input.parse::<ByteSize>(),
                Err(String::from($message)),
                "Unexpected parse result for {input:?}"
            );
        };
    }

    #[test]
    fn when_ok() {
        assert_parse_ok!("0", 0);
        assert_parse_ok!("500", 500);
        assert_parse_ok!("1K", Unit::KiloByte * 1);
        assert_parse_ok!("1Ki", Unit::KibiByte * 1);
        assert_parse_ok!("1.5Ki", (1.5 * Unit::KibiByte) as u64);
        assert_parse_ok!("1KiB", 1 * Unit::KibiByte);
        assert_parse_ok!("1.5KiB", (1.5 * Unit::KibiByte) as u64);
        assert_parse_ok!("3 MB", Unit::MegaByte * 3);
        assert_parse_ok!("4 MiB", Unit::MebiByte * 4);
        assert_parse_ok!("6 GB", 6 * Unit::GigaByte);
        assert_parse_ok!("4 GiB", 4 * Unit::GibiByte);
        assert_parse_ok!("88TB", 88 * Unit::TeraByte);
        assert_parse_ok!("521TiB", 521 * Unit::TebiByte);
        assert_parse_ok!("8 PB", 8 * Unit::PetaByte);
        assert_parse_ok!("8P", 8 * Unit::PetaByte);
        assert_parse_ok!("12 PiB", 12 * Unit::PebiByte);
    }

    #[test]
    fn large_integer_byte_counts_are_exact() {
        // An `f64` cannot represent 2^53 + 1 exactly. Preserve the whole bytes
        // with or without a unit, even when the input includes a fractional byte.
        assert_parse_ok!("9007199254740993B", 9_007_199_254_740_993);
        assert_parse_ok!("9007199254740993", 9_007_199_254_740_993);
        assert_parse_ok!("9007199254740993.5B", 9_007_199_254_740_993);
        assert_parse_ok!("9007199254740993.5", 9_007_199_254_740_993);
    }

    #[test]
    fn decimal_fractions_are_exact() {
        // Floating-point multiplication followed by truncation lost one byte in each case.
        assert_parse_ok!("1.001 KB", 1_001);
        assert_parse_ok!("2.01 KB", 2_010);
        assert_parse_ok!("4.02KB", 4_020);
        assert_parse_ok!("2.03 MB", 2_030_000);
        assert_parse_ok!("2.05 GB", 2_050_000_000);
        assert_parse_ok!("2.01 TB", 2_010_000_000_000);

        // The decimal point can appear at either end of the number.
        assert_parse_ok!(".5 KB", 500);
        assert_parse_ok!("1. KB", 1_000);

        // Floating-point rounding added 103 bytes to this value.
        assert_parse_ok!("1.1 EiB", 1_268_213_655_067_531_673);

        // Long fractions include values below one byte and just below 16 EiB.
        assert_parse_ok!("1.000000000000000001 EB", crate::EB + 1);
        assert_parse_ok!(".999999999999999999999999 EiB", crate::EIB - 1);
        assert_parse_ok!("0.1234567890123456789012345 KiB", 126);
        assert_parse_ok!("0.000000000000000000001 EiB", 0);
        assert_parse_ok!("15.999999999999999999 EiB", u64::MAX - 1);
    }

    #[test]
    fn saturates_on_overflow() {
        assert_parse_ok!("18446744073709551.616 KB", u64::MAX);
        assert_parse_ok!("16 EiB", u64::MAX);
        assert_parse_ok!("16.5 EiB", u64::MAX);
        assert_parse_ok!("20000000000000000000 B", u64::MAX);
        assert_parse_ok!("20000000000000000000.5 B", u64::MAX);
    }

    #[quickcheck]
    fn decimal_sizes_match_bigdecimal(whole: u32, digits: Vec<u8>, unit: u8) -> bool {
        const UNITS: [(&str, u64); 13] = [
            ("B", 1),
            ("KB", crate::KB),
            ("MB", crate::MB),
            ("GB", crate::GB),
            ("TB", crate::TB),
            ("PB", crate::PB),
            ("EB", crate::EB),
            ("KiB", crate::KIB),
            ("MiB", crate::MIB),
            ("GiB", crate::GIB),
            ("TiB", crate::TIB),
            ("PiB", crate::PIB),
            ("EiB", crate::EIB),
        ];
        let (suffix, factor) = UNITS[usize::from(unit) % UNITS.len()];

        // Generate long fractions, including leading zeros, without a fixed precision limit.
        let fraction = digits
            .into_iter()
            .map(|digit| char::from(b'0' + digit % 10))
            .collect::<String>();
        let number = format!("{whole}.{fraction}");

        // Truncate only after scaling. All inputs are nonnegative, so overflow saturates.
        let bytes = number.parse::<BigDecimal>().unwrap() * factor;
        let expected = bytes.with_scale(0).to_u64().unwrap_or(u64::MAX);

        format!("{number} {suffix}").parse::<ByteSize>() == Ok(ByteSize(expected))
    }

    #[quickcheck]
    fn decimal_sizes_match_integer_scaling(bytes: u64) -> bool {
        let decimal = format!("{}.{:018}", bytes / crate::EB, bytes % crate::EB);
        let exabytes_round_trip =
            format!("{decimal} EB").parse::<ByteSize>() == Ok(ByteSize(bytes));

        // Interpret the same decimal as exbibytes. The product fits in u128.
        let binary = u128::from(bytes) * u128::from(crate::EIB) / u128::from(crate::EB);
        let exbibytes_match_scaled_bytes = format!("{decimal} EiB").parse::<ByteSize>()
            == Ok(ByteSize(u64::try_from(binary).unwrap_or(u64::MAX)));

        exabytes_round_trip && exbibytes_match_scaled_bytes
    }

    #[test]
    fn bare_decimal_without_unit_is_bytes() {
        // A bare decimal defaults to bytes.
        assert_parse_ok!("500.0", 500);
        assert_parse_ok!("500", 500);
        assert_parse_ok!("500.0 B", 500);
        assert_parse_ok!("1.5", 1);
        assert_parse_ok!("1.5 B", 1);
        assert_parse_ok!("0.0", 0);
        assert_parse_ok!("500.", 500);

        // A bare integer that overflows `u64` saturates, matching the existing
        // behaviour of the same value with an explicit "B" suffix.
        assert_parse_ok!("99999999999999999999", u64::MAX);
        assert_parse_ok!("99999999999999999999B", u64::MAX);
    }

    #[test]
    fn surrounding_spaces_and_tabs_are_ignored() {
        // Sizes are commonly copied out of a config file or a terminal with a stray
        // space or tab on either side of the value.
        assert_parse_ok!(" 12 MB", 12 * Unit::MegaByte);
        assert_parse_ok!("12 MB ", 12 * Unit::MegaByte);
        assert_parse_ok!("\t12 MB\t", 12 * Unit::MegaByte);
        assert_parse_ok!("\t 1.5 KiB  \t", (1.5 * Unit::KibiByte) as u64);
        assert_parse_ok!("  521TiB  ", 521 * Unit::TebiByte);
        assert_parse_ok!(" 500 ", 500);
        assert_parse_ok!(" 500.0\t", 500);

        // Only spaces and tabs: a newline or any other Unicode whitespace is an
        // error, as is whitespace that separates digits or an empty value.
        assert_parse_err!("12 MB\n");
        assert_parse_err!("\n12 MB");
        assert_parse_err!("12 MB\r\n");
        assert_parse_err!("12 MB\u{a0}");
        assert_parse_err!("500\n");
        assert_parse_err!("500.0\u{a0}");
        assert_parse_err!(" 1 000 B ");
        assert_parse_err!("   ");
    }

    #[test]
    fn only_spaces_and_horizontal_tabs_can_separate_number_and_unit() {
        assert_parse_ok!("12KB", 12_000);
        assert_parse_ok!("12 KB", 12_000);
        assert_parse_ok!("12\tKB", 12_000);
        assert_parse_ok!("12 \t KB", 12_000);

        assert_parse_err!("12\nKB");
        assert_parse_err!("12\rKB");
        assert_parse_err!("12\u{b}KB");
        assert_parse_err!("12\u{c}KB");
        assert_parse_err!("12\u{a0}KB");
    }

    #[test]
    fn unit_parse_error_implements_core_error() {
        let err = "xyz".parse::<Unit>().unwrap_err();
        let err: &dyn core::error::Error = &err;

        assert!(err.to_string().contains("xyz"));
        assert!(err.source().is_none());
    }

    #[test]
    fn when_err() {
        assert_parse_err!("", r#"Failed to parse byte size "": expected a number"#);
        assert_parse_err!(
            "a124GB",
            r#"Failed to parse byte size "a124GB": expected a number"#
        );
        assert_parse_err!(".", r#"Failed to parse byte size ".": expected a number"#);
        assert_parse_err!(
            "1.3.4 KB",
            r#"Failed to parse byte size "1.3.4 KB": multiple decimal points"#
        );
        assert_parse_err!(
            "12 XB",
            r#"Failed to parse byte size "12 XB": unknown unit "XB""#
        );

        assert_parse_err!("1.3 42.0 B");
        assert_parse_err!("1.3 ... B");
        // The original implementation did not account for the possibility that users may
        // use whitespace to visually separate digits, thus treat it as an error
        assert_parse_err!("1 000 B");
    }

    #[test]
    fn unknown_unit_escapes_control_characters() {
        let error = "B\n".parse::<Unit>().unwrap_err();

        assert_eq!(error.to_string(), r#"Unknown byte unit "B\n""#);
    }

    #[test]
    fn to_and_from_str() {
        let gigabytes = "128GB".parse::<ByteSize>().unwrap();
        assert_parse_ok!(gigabytes.0.to_string(), 128 * Unit::GigaByte);

        let gibibytes = "128.000 GiB".parse::<ByteSize>().unwrap();
        assert_parse_ok!(gibibytes.to_string(), 128 * Unit::GibiByte);
    }
}
