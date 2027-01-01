use alloc::{borrow::ToOwned as _, format, string::String};
use core::{fmt, str};

use super::ByteSize;

/// How [`ParseOptions::short_units`] interprets a prefix such as `G` on its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShortUnits {
    /// Use powers of 1000, as in [`Display::si_short`](crate::Display::si_short).
    #[default]
    Si,

    /// Use powers of 1024, as in [`Display::iec_short`](crate::Display::iec_short).
    Iec,

    /// Reject ambiguous prefixes. For example, use `GB` or `GiB` instead of `G`.
    Reject,
}

/// Options for parsing a [`ByteSize`] or a [`Unit`].
///
/// The defaults match [`str::parse`]. Configure the parser once and reuse it.
///
/// ```
/// use bytesize::{ByteSize, ParseOptions, ShortUnits, Unit};
///
/// let mut options = ParseOptions::default();
/// options.short_units(ShortUnits::Iec);
///
/// assert_eq!(options.parse("1G"), Ok(ByteSize::gib(1)));
/// assert_eq!(options.parse("1GB"), Ok(ByteSize::gb(1)));
/// assert_eq!(options.parse_unit("G").unwrap(), Unit::GibiByte);
/// ```
#[derive(Clone, Debug, Default)]
pub struct ParseOptions {
    short_units: ShortUnits,
}

impl ParseOptions {
    /// Set how to interpret `K`, `M`, `G`, `T`, `P`, and `E`, in either case.
    ///
    /// The default is [`ShortUnits::Si`]. This setting has no effect on explicit
    /// units such as `B`, `GB`, `Gi`, or `GiB`. A number without a unit counts bytes.
    ///
    /// ```
    /// use bytesize::{ByteSize, ParseOptions, ShortUnits};
    ///
    /// let mut options = ParseOptions::default();
    /// options.short_units(ShortUnits::Reject);
    ///
    /// assert!(options.parse("1G").is_err());
    /// assert_eq!(options.parse("1GiB"), Ok(ByteSize::gib(1)));
    /// ```
    pub fn short_units(&mut self, units: ShortUnits) -> &mut Self {
        self.short_units = units;
        self
    }

    /// Parse a size with these options.
    ///
    /// Spaces and horizontal tabs are allowed around the size and before the unit.
    /// Fractional bytes are discarded after scaling. Values above [`ByteSize::MAX`]
    /// saturate at that limit.
    ///
    /// ```
    /// use bytesize::{ByteSize, ParseOptions, ShortUnits};
    ///
    /// let size = ParseOptions::default()
    ///     .short_units(ShortUnits::Iec)
    ///     .parse("1.5K")?;
    ///
    /// assert_eq!(size, ByteSize::b(1536));
    /// # Ok::<(), String>(())
    /// ```
    pub fn parse(&self, value: &str) -> Result<ByteSize, String> {
        // Ignore spaces and horizontal tabs around the value and before the unit.
        const WHITESPACE: [char; 2] = [' ', '\t'];

        let value = value.trim_matches(WHITESPACE);

        if let Ok(v) = value.parse::<u64>() {
            return Ok(ByteSize(v));
        }

        let number = take_while(value, |c| c.is_ascii_digit() || c == '.');
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));

        if whole.is_empty() && fraction.is_empty() {
            return Err(format!(
                "Failed to parse byte size {value:?}: expected a number"
            ));
        }

        if fraction.contains('.') {
            return Err(format!(
                "Failed to parse byte size {value:?}: multiple decimal points"
            ));
        }

        let unit = if number.len() == value.len() {
            Unit::Byte
        } else {
            let suffix = value[number.len()..].trim_start_matches(WHITESPACE);

            self.resolve_unit(suffix).map_err(|kind| {
                let unit = to_string_truncate(suffix);

                match kind {
                    UnitErrorKind::Unknown => {
                        format!("Failed to parse byte size {value:?}: unknown unit {unit:?}")
                    }
                    UnitErrorKind::Ambiguous => {
                        format!("Failed to parse byte size {value:?}: ambiguous unit {unit:?}")
                    }
                }
            })?
        };

        Ok(ByteSize(scaled_bytes(whole, fraction, unit.factor())))
    }

    /// Parse a unit symbol with these options. Unit symbols are ASCII case-insensitive.
    /// Surrounding whitespace is invalid.
    #[inline]
    pub fn parse_unit(&self, unit: &str) -> Result<Unit, UnitParseError> {
        self.resolve_unit(unit).map_err(|kind| UnitParseError {
            unit: to_string_truncate(unit),
            kind,
        })
    }

    #[inline]
    fn resolve_unit(&self, unit: &str) -> Result<Unit, UnitErrorKind> {
        let (prefix, units) = match unit.as_bytes() {
            [b'B' | b'b'] => return Ok(Unit::Byte),
            [prefix] => (prefix, self.short_units),
            [prefix, b'B' | b'b'] => (prefix, ShortUnits::Si),
            [prefix, b'i' | b'I'] | [prefix, b'i' | b'I', b'B' | b'b'] => (prefix, ShortUnits::Iec),
            _ => return Err(UnitErrorKind::Unknown),
        };

        let (si, iec) = match prefix.to_ascii_uppercase() {
            b'K' => (Unit::KiloByte, Unit::KibiByte),
            b'M' => (Unit::MegaByte, Unit::MebiByte),
            b'G' => (Unit::GigaByte, Unit::GibiByte),
            b'T' => (Unit::TeraByte, Unit::TebiByte),
            b'P' => (Unit::PetaByte, Unit::PebiByte),
            b'E' => (Unit::ExaByte, Unit::ExbiByte),
            _ => return Err(UnitErrorKind::Unknown),
        };

        match units {
            ShortUnits::Si => Ok(si),
            ShortUnits::Iec => Ok(iec),
            ShortUnits::Reject => Err(UnitErrorKind::Ambiguous),
        }
    }
}

impl str::FromStr for ByteSize {
    type Err = String;

    #[inline]
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        ParseOptions::default().parse(value)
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

    #[inline]
    fn from_str(unit: &str) -> Result<Self, Self::Err> {
        ParseOptions::default().parse_unit(unit)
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
            unreachable!("A UTF-8 character boundary must occur within four bytes")
        }
    } else {
        unit.to_owned()
    }
}

/// Error returned when parsing a [`Unit`] fails.
#[derive(Debug)]
pub struct UnitParseError {
    unit: String,
    kind: UnitErrorKind,
}

#[derive(Debug)]
enum UnitErrorKind {
    Unknown,
    Ambiguous,
}

impl fmt::Display for UnitParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let reason = match self.kind {
            UnitErrorKind::Unknown => "Unknown",
            UnitErrorKind::Ambiguous => "Ambiguous",
        };

        write!(f, "{reason} byte unit {:?}", self.unit)
    }
}

impl core::error::Error for UnitParseError {}

#[cfg(test)]
mod tests {
    use alloc::{string::ToString as _, vec::Vec};

    use bigdecimal::{BigDecimal, ToPrimitive as _};
    use quickcheck_macros::quickcheck;

    use super::*;

    #[test]
    fn short_unit_policies() {
        let mut options = ParseOptions::default();

        for (prefix, si, iec) in [
            ("K", Unit::KiloByte, Unit::KibiByte),
            ("M", Unit::MegaByte, Unit::MebiByte),
            ("G", Unit::GigaByte, Unit::GibiByte),
            ("T", Unit::TeraByte, Unit::TebiByte),
            ("P", Unit::PetaByte, Unit::PebiByte),
            ("E", Unit::ExaByte, Unit::ExbiByte),
        ] {
            for short in [prefix, &prefix.to_ascii_lowercase()] {
                let size = format!("1{short}");

                assert_eq!(short.parse::<Unit>().unwrap(), si);
                assert_eq!(size.parse::<ByteSize>(), Ok(ByteSize(si.bytes())));

                for (policy, expected) in [(ShortUnits::Iec, iec), (ShortUnits::Si, si)] {
                    options.short_units(policy);
                    assert_eq!(options.parse_unit(short).unwrap(), expected);
                    assert_eq!(options.parse(&size), Ok(ByteSize(expected.bytes())));
                }

                options.short_units(ShortUnits::Reject);
                assert!(options.parse_unit(short).is_err());
                assert!(options.parse(&size).is_err());
            }
        }
    }

    #[test]
    fn only_ambiguous_units_depend_on_short_units() {
        let mut options = ParseOptions::default();

        for policy in [ShortUnits::Si, ShortUnits::Iec, ShortUnits::Reject] {
            options.short_units(policy);

            for (input, expected) in [
                ("1", ByteSize::b(1)),
                ("1B", ByteSize::b(1)),
                ("1b", ByteSize::b(1)),
                ("1Gb", ByteSize::gb(1)),
                ("1Gi", ByteSize::gib(1)),
                ("1gIB", ByteSize::gib(1)),
            ] {
                assert_eq!(
                    options.parse(input),
                    Ok(expected),
                    "{input} with {policy:?}"
                );
            }

            for unit in ["X", "GG", "µ", " G "] {
                assert_eq!(
                    options.parse_unit(unit).unwrap_err().to_string(),
                    format!("Unknown byte unit {unit:?}")
                );
            }
        }

        options.short_units(ShortUnits::Iec);
        assert_eq!(options.parse(" 1.5\tK "), Ok(ByteSize::b(1536)));
        assert_eq!(options.parse("16E"), Ok(ByteSize::MAX));

        options.short_units(ShortUnits::Reject);
        assert_eq!(
            options.parse_unit("G").unwrap_err().to_string(),
            r#"Ambiguous byte unit "G""#
        );
        assert_eq!(
            options.parse("1G").unwrap_err(),
            r#"Failed to parse byte size "1G": ambiguous unit "G""#
        );
    }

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
