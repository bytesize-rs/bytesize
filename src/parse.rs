use alloc::{borrow::ToOwned as _, format, string::String};
use core::{fmt, str};

use super::ByteSize;

impl str::FromStr for ByteSize {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        // Ignore spaces and horizontal tabs around the value and before the unit.
        const WHITESPACE: [char; 2] = [' ', '\t'];

        let value = value.trim_matches(WHITESPACE);

        if let Ok(v) = value.parse::<u64>() {
            return Ok(Self(v));
        }

        let number = take_while(value, |c| c.is_ascii_digit() || c == '.');
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));

        if (whole.is_empty() && fraction.is_empty()) || fraction.contains('.') {
            // Preserve the errors from the original float parser.
            let reason = if number.is_empty() {
                "cannot parse float from empty string"
            } else {
                "invalid float literal"
            };

            return Err(format!(
                "couldn't parse {value:?} into a ByteSize, {reason}"
            ));
        }

        let unit = if number.len() == value.len() {
            Unit::Byte
        } else {
            let suffix = value[number.len()..].trim_start_matches(WHITESPACE);

            suffix.parse::<Unit>().map_err(|error| {
                format!("couldn't parse {suffix:?} into a known SI unit, {error}")
            })?
        };

        Ok(Self(scaled_bytes(whole, fraction, unit.factor())))
    }
}

/// Multiplies the decimal `whole.fraction` by `factor` using exact integer arithmetic.
///
/// Truncates fractional bytes and saturates at `u64::MAX` on overflow.
///
/// An `f64` cannot represent every integer above `2^53` or most decimal fractions exactly.
/// Floating-point rounding can make the byte count too low or too high. For example,
/// the old parser returned one byte too few for `2.01 KB` and 103 bytes too many for `1.1 EiB`.
///
/// `whole` and `fraction` must contain only ASCII digits. Either part can be empty.
/// `factor` must be in `1..=u64::MAX / 10` so the fractional calculation fits in a `u64`.
fn scaled_bytes(whole: &str, fraction: &str, factor: u64) -> u64 {
    let whole = if whole.is_empty() {
        0
    } else {
        whole.parse::<u64>().unwrap_or(u64::MAX)
    };

    // Multiply from right to left. Only the carry reaches the whole bytes.
    // Each step is exact because for integer n, floor((n + x) / 10)
    // equals floor((n + floor(x)) / 10). The carry stays below factor,
    // so each step fits in u64 even for EiB (2^60).
    let mut carry = 0;
    for digit in fraction.bytes().rev() {
        carry = (u64::from(digit - b'0') * factor + carry) / 10;
    }

    whole.saturating_mul(factor).saturating_add(carry)
}

fn take_while<P>(s: &str, mut predicate: P) -> &str
where
    P: FnMut(char) -> bool,
{
    let offset = s
        .chars()
        .take_while(|ch| predicate(*ch))
        .map(|ch| ch.len_utf8())
        .sum();
    &s[..offset]
}

/// Scale unit.
///
/// ```
/// use bytesize::Unit;
///
/// assert_eq!(
///     "GiB".parse::<Unit>().unwrap(),
///     Unit::GibiByte,
/// );
///
/// "gibibyte".parse::<Unit>().unwrap_err();
/// ```
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq)]
pub enum Unit {
    /// Single byte.
    Byte,

    // power of tens
    /// Kilobyte (10^3 bytes).
    KiloByte,

    /// Megabyte (10^6 bytes)
    MegaByte,

    /// Gigabyte (10^9 bytes)
    GigaByte,

    /// Terabyte (10^12 bytes)
    TeraByte,

    /// Petabyte (10^15 bytes)
    PetaByte,

    /// Exabyte (10^18 bytes)
    ExaByte,

    // power of twos
    /// Kibibyte (2^10 bytes)
    KibiByte,

    /// Mebibyte (2^20 bytes)
    MebiByte,

    /// Gibibyte (2^30 bytes)
    GibiByte,

    /// Tebibyte (2^40 bytes)
    TebiByte,

    /// Pebibyte (2^50 bytes)
    PebiByte,

    /// Exbibyte (2^60 bytes)
    ExbiByte,
}

impl Unit {
    fn factor(&self) -> u64 {
        match self {
            Self::Byte => 1,
            // decimal units
            Self::KiloByte => crate::KB,
            Self::MegaByte => crate::MB,
            Self::GigaByte => crate::GB,
            Self::TeraByte => crate::TB,
            Self::PetaByte => crate::PB,
            Self::ExaByte => crate::EB,
            // binary units
            Self::KibiByte => crate::KIB,
            Self::MebiByte => crate::MIB,
            Self::GibiByte => crate::GIB,
            Self::TebiByte => crate::TIB,
            Self::PebiByte => crate::PIB,
            Self::ExbiByte => crate::EIB,
        }
    }
}

mod impl_ops {
    use super::Unit;
    use core::ops;

    impl ops::Add<u64> for Unit {
        type Output = u64;

        fn add(self, other: u64) -> Self::Output {
            self.factor() + other
        }
    }

    impl ops::Add<Unit> for u64 {
        type Output = u64;

        fn add(self, other: Unit) -> Self::Output {
            self + other.factor()
        }
    }

    impl ops::Mul<u64> for Unit {
        type Output = u64;

        fn mul(self, other: u64) -> Self::Output {
            self.factor() * other
        }
    }

    impl ops::Mul<Unit> for u64 {
        type Output = u64;

        fn mul(self, other: Unit) -> Self::Output {
            self * other.factor()
        }
    }

    impl ops::Add<f64> for Unit {
        type Output = f64;

        fn add(self, other: f64) -> Self::Output {
            self.factor() as f64 + other
        }
    }

    impl ops::Add<Unit> for f64 {
        type Output = f64;

        fn add(self, other: Unit) -> Self::Output {
            other.factor() as f64 + self
        }
    }

    impl ops::Mul<f64> for Unit {
        type Output = f64;

        fn mul(self, other: f64) -> Self::Output {
            self.factor() as f64 * other
        }
    }

    impl ops::Mul<Unit> for f64 {
        type Output = f64;

        fn mul(self, other: Unit) -> Self::Output {
            other.factor() as f64 * self
        }
    }
}

impl str::FromStr for Unit {
    type Err = UnitParseError;

    fn from_str(unit: &str) -> Result<Self, Self::Err> {
        match () {
            _ if unit.eq_ignore_ascii_case("b") => Ok(Self::Byte),
            _ if unit.eq_ignore_ascii_case("k") | unit.eq_ignore_ascii_case("kb") => {
                Ok(Self::KiloByte)
            }
            _ if unit.eq_ignore_ascii_case("m") | unit.eq_ignore_ascii_case("mb") => {
                Ok(Self::MegaByte)
            }
            _ if unit.eq_ignore_ascii_case("g") | unit.eq_ignore_ascii_case("gb") => {
                Ok(Self::GigaByte)
            }
            _ if unit.eq_ignore_ascii_case("t") | unit.eq_ignore_ascii_case("tb") => {
                Ok(Self::TeraByte)
            }
            _ if unit.eq_ignore_ascii_case("p") | unit.eq_ignore_ascii_case("pb") => {
                Ok(Self::PetaByte)
            }
            _ if unit.eq_ignore_ascii_case("e") | unit.eq_ignore_ascii_case("eb") => {
                Ok(Self::ExaByte)
            }
            _ if unit.eq_ignore_ascii_case("ki") | unit.eq_ignore_ascii_case("kib") => {
                Ok(Self::KibiByte)
            }
            _ if unit.eq_ignore_ascii_case("mi") | unit.eq_ignore_ascii_case("mib") => {
                Ok(Self::MebiByte)
            }
            _ if unit.eq_ignore_ascii_case("gi") | unit.eq_ignore_ascii_case("gib") => {
                Ok(Self::GibiByte)
            }
            _ if unit.eq_ignore_ascii_case("ti") | unit.eq_ignore_ascii_case("tib") => {
                Ok(Self::TebiByte)
            }
            _ if unit.eq_ignore_ascii_case("pi") | unit.eq_ignore_ascii_case("pib") => {
                Ok(Self::PebiByte)
            }
            _ if unit.eq_ignore_ascii_case("ei") | unit.eq_ignore_ascii_case("eib") => {
                Ok(Self::ExbiByte)
            }
            _ => Err(UnitParseError(to_string_truncate(unit))),
        }
    }
}

/// Safely truncates
fn to_string_truncate(unit: &str) -> String {
    const MAX_UNIT_LEN: usize = 3;

    if unit.len() > MAX_UNIT_LEN {
        // TODO(MSRV 1.91): use ceil_char_boundary

        if unit.is_char_boundary(3) {
            format!("{}...", &unit[..3])
        } else if unit.is_char_boundary(4) {
            format!("{}...", &unit[..4])
        } else if unit.is_char_boundary(5) {
            format!("{}...", &unit[..5])
        } else if unit.is_char_boundary(6) {
            format!("{}...", &unit[..6])
        } else {
            unreachable!("char boundary will be within 4 bytes")
        }
    } else {
        unit.to_owned()
    }
}

/// Error returned when parsing a [`Unit`] fails.
#[derive(Debug)]
pub struct UnitParseError(String);

impl fmt::Display for UnitParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Failed to parse unit \"{}\"", self.0)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for UnitParseError {}

#[cfg(test)]
mod tests {
    use alloc::{string::ToString as _, vec::Vec};

    use bigdecimal::{BigDecimal, ToPrimitive as _};
    use quickcheck_macros::quickcheck;

    use super::*;

    #[test]
    fn truncating_error_strings() {
        assert_eq!("", to_string_truncate(""));
        assert_eq!("b", to_string_truncate("b"));
        assert_eq!("ob", to_string_truncate("ob"));
        assert_eq!("foo", to_string_truncate("foo"));

        assert_eq!("foo...", to_string_truncate("foob"));
        assert_eq!("foo...", to_string_truncate("foobar"));
    }

    #[test]
    fn when_ok() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        assert_eq!("0".parse::<ByteSize>().unwrap().0, 0);
        assert_eq!(parse("0"), 0);
        assert_eq!(parse("500"), 500);
        assert_eq!(parse("1K"), Unit::KiloByte * 1);
        assert_eq!(parse("1Ki"), Unit::KibiByte * 1);
        assert_eq!(parse("1.5Ki"), (1.5 * Unit::KibiByte) as u64);
        assert_eq!(parse("1KiB"), 1 * Unit::KibiByte);
        assert_eq!(parse("1.5KiB"), (1.5 * Unit::KibiByte) as u64);
        assert_eq!(parse("3 MB"), Unit::MegaByte * 3);
        assert_eq!(parse("4 MiB"), Unit::MebiByte * 4);
        assert_eq!(parse("6 GB"), 6 * Unit::GigaByte);
        assert_eq!(parse("4 GiB"), 4 * Unit::GibiByte);
        assert_eq!(parse("88TB"), 88 * Unit::TeraByte);
        assert_eq!(parse("521TiB"), 521 * Unit::TebiByte);
        assert_eq!(parse("8 PB"), 8 * Unit::PetaByte);
        assert_eq!(parse("8P"), 8 * Unit::PetaByte);
        assert_eq!(parse("12 PiB"), 12 * Unit::PebiByte);
    }

    #[test]
    fn large_integer_byte_counts_are_exact() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        // An `f64` cannot represent 2^53 + 1 exactly. Preserve the whole bytes
        // with or without a unit, even when the input includes a fractional byte.
        assert_eq!(parse("9007199254740993B"), 9_007_199_254_740_993);
        assert_eq!(parse("9007199254740993"), parse("9007199254740993B"));
        assert_eq!(parse("9007199254740993.5B"), 9_007_199_254_740_993);
        assert_eq!(parse("9007199254740993.5"), parse("9007199254740993.5B"));
    }

    #[test]
    fn decimal_fractions_are_exact() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        // Floating-point multiplication followed by truncation lost one byte in each case.
        assert_eq!(parse("1.001 KB"), 1_001);
        assert_eq!(parse("2.01 KB"), 2_010);
        assert_eq!(parse("4.02KB"), 4_020);
        assert_eq!(parse("2.03 MB"), 2_030_000);
        assert_eq!(parse("2.05 GB"), 2_050_000_000);
        assert_eq!(parse("2.01 TB"), 2_010_000_000_000);

        // The decimal point can appear at either end of the number.
        assert_eq!(parse(".5 KB"), 500);
        assert_eq!(parse("1. KB"), 1_000);

        // Floating-point rounding added 103 bytes to this value.
        assert_eq!(parse("1.1 EiB"), 1_268_213_655_067_531_673);

        // Long fractions include values below one byte and just below 16 EiB.
        assert_eq!(parse("1.000000000000000001 EB"), crate::EB + 1);
        assert_eq!(parse(".999999999999999999999999 EiB"), crate::EIB - 1);
        assert_eq!(parse("0.1234567890123456789012345 KiB"), 126);
        assert_eq!(parse("0.000000000000000000001 EiB"), 0);
        assert_eq!(parse("15.999999999999999999 EiB"), u64::MAX - 1);
    }

    #[test]
    fn saturates_on_overflow() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        assert_eq!(parse("18446744073709551.616 KB"), u64::MAX);
        assert_eq!(parse("16 EiB"), u64::MAX);
        assert_eq!(parse("16.5 EiB"), u64::MAX);
        assert_eq!(parse("20000000000000000000 B"), u64::MAX);
        assert_eq!(parse("20000000000000000000.5 B"), u64::MAX);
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
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        // A bare decimal with no unit should parse as bytes, consistent with how a
        // bare integer like "500" and an explicit "500.0 B" are parsed. Previously
        // these failed with a confusing "couldn't parse \"\" into a known SI unit".
        assert_eq!(parse("500.0"), 500);
        assert_eq!(parse("500.0"), parse("500"));
        assert_eq!(parse("500.0"), parse("500.0 B"));
        assert_eq!(parse("1.5"), 1); // truncates like "1.5 B"
        assert_eq!(parse("1.5"), parse("1.5 B"));
        assert_eq!(parse("0.0"), 0);
        assert_eq!(parse("500."), 500);

        // A bare integer that overflows `u64` saturates, matching the existing
        // behaviour of the same value with an explicit "B" suffix.
        assert_eq!(parse("99999999999999999999"), u64::MAX);
        assert_eq!(
            parse("99999999999999999999"),
            parse("99999999999999999999B")
        );
    }

    #[test]
    fn surrounding_spaces_and_tabs_are_ignored() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        // Sizes are commonly copied out of a config file or a terminal with a stray
        // space or tab on either side of the value.
        assert_eq!(parse(" 12 MB"), 12 * Unit::MegaByte);
        assert_eq!(parse("12 MB "), 12 * Unit::MegaByte);
        assert_eq!(parse("\t12 MB\t"), 12 * Unit::MegaByte);
        assert_eq!(parse("\t 1.5 KiB  \t"), (1.5 * Unit::KibiByte) as u64);
        assert_eq!(parse("  521TiB  "), 521 * Unit::TebiByte);
        assert_eq!(parse(" 500 "), 500);
        assert_eq!(parse(" 500.0\t"), 500);

        // Only spaces and tabs: a newline or any other Unicode whitespace is an
        // error, as is whitespace that separates digits or an empty value.
        assert!("12 MB\n".parse::<ByteSize>().is_err());
        assert!("\n12 MB".parse::<ByteSize>().is_err());
        assert!("12 MB\r\n".parse::<ByteSize>().is_err());
        assert!("12 MB\u{a0}".parse::<ByteSize>().is_err());
        assert!("500\n".parse::<ByteSize>().is_err());
        assert!("500.0\u{a0}".parse::<ByteSize>().is_err());
        assert!(" 1 000 B ".parse::<ByteSize>().is_err());
        assert!("   ".parse::<ByteSize>().is_err());
    }

    #[test]
    fn only_spaces_and_horizontal_tabs_can_separate_number_and_unit() {
        macro_rules! assert_parse_ok {
            ($input:literal, $bytes:literal) => {
                let input = $input;
                assert_eq!(
                    input.parse::<ByteSize>(),
                    Ok(ByteSize($bytes)),
                    "{input:?} should parse as {} bytes",
                    $bytes
                );
            };
        }

        macro_rules! assert_parse_err {
            ($input:literal) => {
                let input = $input;
                assert!(
                    input.parse::<ByteSize>().is_err(),
                    "parsing {input:?} should fail"
                );
            };
        }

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
    fn when_err() {
        // shortcut for writing test cases
        fn parse(s: &str) -> Result<ByteSize, String> {
            s.parse::<ByteSize>()
        }

        assert_eq!(
            parse("").unwrap_err(),
            r#"couldn't parse "" into a ByteSize, cannot parse float from empty string"#
        );
        assert_eq!(
            parse("a124GB").unwrap_err(),
            r#"couldn't parse "a124GB" into a ByteSize, cannot parse float from empty string"#
        );
        assert_eq!(
            parse(".").unwrap_err(),
            r#"couldn't parse "." into a ByteSize, invalid float literal"#
        );
        assert_eq!(
            parse("1.3.4 KB").unwrap_err(),
            r#"couldn't parse "1.3.4 KB" into a ByteSize, invalid float literal"#
        );

        assert!(parse("1.3 42.0 B").is_err());
        assert!(parse("1.3 ... B").is_err());
        // The original implementation did not account for the possibility that users may
        // use whitespace to visually separate digits, thus treat it as an error
        assert!(parse("1 000 B").is_err());
    }

    #[test]
    fn to_and_from_str() {
        // shortcut for writing test cases
        fn parse(s: &str) -> u64 {
            s.parse::<ByteSize>().unwrap().0
        }

        assert_eq!(parse(&parse("128GB").to_string()), 128 * Unit::GigaByte);
        assert_eq!(
            parse(&ByteSize(parse("128.000 GiB")).to_string()),
            128 * Unit::GibiByte,
        );
    }
}
