use core::{fmt, str};

use super::ByteSize;

impl str::FromStr for ByteSize {
    type Err = ByteSizeParseError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        // Ignore spaces and horizontal tabs around the value and before the unit.
        const WHITESPACE: [char; 2] = [' ', '\t'];

        let value = value.trim_matches(WHITESPACE);

        if let Ok(v) = value.parse::<u64>() {
            return Ok(Self(v));
        }

        let number = take_while(value, |c| c.is_ascii_digit() || c == '.');
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));

        if whole.is_empty() && fraction.is_empty() {
            return Err(ByteSizeParseError(ByteSizeParseErrorKind::ExpectedNumber));
        }

        if fraction.contains('.') {
            return Err(ByteSizeParseError(
                ByteSizeParseErrorKind::MultipleDecimalPoints,
            ));
        }

        let unit = if number.len() == value.len() {
            Unit::Byte
        } else {
            let suffix = value[number.len()..].trim_start_matches(WHITESPACE);

            suffix
                .parse::<Unit>()
                .map_err(|err| ByteSizeParseError(ByteSizeParseErrorKind::UnknownUnit(err)))?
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

/// Error returned when parsing a [`ByteSize`] fails.
///
/// For an unknown unit, [`Error::source`](core::error::Error::source) returns
/// the underlying [`UnitParseError`]. Numeric errors have no source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteSizeParseError(ByteSizeParseErrorKind);

#[derive(Debug, Clone, PartialEq, Eq)]
enum ByteSizeParseErrorKind {
    ExpectedNumber,
    MultipleDecimalPoints,
    UnknownUnit(UnitParseError),
}

impl fmt::Display for ByteSizeParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Failed to parse byte size: ")?;

        match &self.0 {
            ByteSizeParseErrorKind::ExpectedNumber => f.write_str("expected a number"),
            ByteSizeParseErrorKind::MultipleDecimalPoints => f.write_str("multiple decimal points"),
            ByteSizeParseErrorKind::UnknownUnit(err) => write!(f, "unknown unit {:?}", err.unit()),
        }
    }
}

impl core::error::Error for ByteSizeParseError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match &self.0 {
            ByteSizeParseErrorKind::UnknownUnit(err) => Some(err),
            _ => None,
        }
    }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
    const fn factor(&self) -> u64 {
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

    /// Returns the number of bytes in one unit.
    ///
    /// ```
    /// use bytesize::Unit;
    ///
    /// assert_eq!(Unit::KiloByte.bytes(), 1000);
    /// assert_eq!(Unit::KibiByte.bytes(), 1024);
    /// ```
    pub const fn bytes(self) -> u64 {
        self.factor()
    }

    /// Returns the canonical symbol for this unit.
    ///
    /// ```
    /// use bytesize::Unit;
    ///
    /// assert_eq!("kb".parse::<Unit>().unwrap().symbol(), "kB");
    /// assert_eq!("ki".parse::<Unit>().unwrap().symbol(), "KiB");
    /// ```
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Byte => "B",
            Self::KiloByte => "kB",
            Self::MegaByte => "MB",
            Self::GigaByte => "GB",
            Self::TeraByte => "TB",
            Self::PetaByte => "PB",
            Self::ExaByte => "EB",
            Self::KibiByte => "KiB",
            Self::MebiByte => "MiB",
            Self::GibiByte => "GiB",
            Self::TebiByte => "TiB",
            Self::PebiByte => "PiB",
            Self::ExbiByte => "EiB",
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
            _ => Err(UnitParseError::new(unit)),
        }
    }
}

/// Error returned when parsing a [`Unit`] fails.
///
/// The error stores the first three bytes of the unit, extended to the next
/// UTF-8 character boundary if necessary. An ellipsis indicates omitted text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct UnitParseError {
    bytes: [u8; 9],
    len: u8,
}

impl UnitParseError {
    fn new(unit: &str) -> Self {
        // Up to six bytes for the prefix and three for the ellipsis.
        let mut bytes = [0; 9];
        let mut len = unit.len().min(3);

        while !unit.is_char_boundary(len) {
            len += 1;
        }

        bytes[..len].copy_from_slice(&unit.as_bytes()[..len]);

        if len < unit.len() {
            bytes[len..len + 3].copy_from_slice(b"...");
            len += 3;
        }

        Self {
            bytes,
            len: len as u8,
        }
    }

    fn unit(&self) -> &str {
        str::from_utf8(&self.bytes[..usize::from(self.len)])
            .expect("Unit prefix must contain valid UTF-8")
    }
}

impl fmt::Debug for UnitParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("UnitParseError").field(&self.unit()).finish()
    }
}

impl fmt::Display for UnitParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Unknown byte unit {:?}", self.unit())
    }
}

impl core::error::Error for UnitParseError {}

#[cfg(test)]
mod tests {
    use alloc::{
        format,
        string::{String, ToString as _},
        vec::Vec,
    };

    use bigdecimal::{BigDecimal, ToPrimitive as _};
    use quickcheck_macros::quickcheck;

    use super::*;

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
                input.parse::<ByteSize>().unwrap_err().to_string(),
                $message,
                "Unexpected parse result for {input:?}"
            );
        };
    }

    #[test]
    fn unit_error_messages_are_bounded() {
        for (input, prefix) in [
            ("", ""),
            ("ob", "ob"),
            ("foo", "foo"),
            ("foob", "foo..."),
            ("foobar", "foo..."),
            ("🦀", "🦀"),
            ("ab🦀cd", "ab🦀..."),
        ] {
            let err = input.parse::<Unit>().unwrap_err();
            assert_eq!(err.to_string(), format!("Unknown byte unit {prefix:?}"));
        }
    }

    #[test]
    fn byte_size_error_sources() {
        use core::error::Error as _;

        let number = "1.2.3 MB".parse::<ByteSize>().unwrap_err();
        assert!(number.source().is_none());

        let unit = "42 widgets".parse::<ByteSize>().unwrap_err();
        assert!(unit.source().unwrap().is::<UnitParseError>());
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
        for input in ["", "a124GB", "."] {
            assert_parse_err!(input, "Failed to parse byte size: expected a number");
        }
        assert_parse_err!(
            "1.3.4 KB",
            "Failed to parse byte size: multiple decimal points"
        );
        assert_parse_err!("12 XB", r#"Failed to parse byte size: unknown unit "XB""#);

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
