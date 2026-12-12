//! Shared byte size parser for `bytesize` and `bytesize-macros`.

#![no_std]

extern crate alloc;

use alloc::{borrow::ToOwned as _, format, string::String};
use core::{fmt, str};

/// Number of bytes in 1 kilobyte.
pub const KB: u64 = 1_000;
/// Number of bytes in 1 megabyte.
pub const MB: u64 = 1_000_000;
/// Number of bytes in 1 gigabyte.
pub const GB: u64 = 1_000_000_000;
/// Number of bytes in 1 terabyte.
pub const TB: u64 = 1_000_000_000_000;
/// Number of bytes in 1 petabyte.
pub const PB: u64 = 1_000_000_000_000_000;
/// Number of bytes in 1 exabyte.
pub const EB: u64 = 1_000_000_000_000_000_000;

/// Number of bytes in 1 kibibyte.
pub const KIB: u64 = 1_024;
/// Number of bytes in 1 mebibyte.
pub const MIB: u64 = 1_048_576;
/// Number of bytes in 1 gibibyte.
pub const GIB: u64 = 1_073_741_824;
/// Number of bytes in 1 tebibyte.
pub const TIB: u64 = 1_099_511_627_776;
/// Number of bytes in 1 pebibyte.
pub const PIB: u64 = 1_125_899_906_842_624;
/// Number of bytes in 1 exbibyte.
pub const EIB: u64 = 1_152_921_504_606_846_976;

// Only spaces and horizontal tabs can surround the value or precede the unit.
const WHITESPACE: [char; 2] = [' ', '\t'];

/// Parses a byte count with an optional SI or IEC unit.
///
/// Discards fractional bytes and saturates at [`u64::MAX`] on overflow.
///
/// ```
/// use bytesize_parser::parse_bytes;
///
/// assert_eq!(parse_bytes("1.5 GiB"), Ok(1_610_612_736));
/// assert_eq!(parse_bytes("2.01 KB"), Ok(2_010));
/// assert!(parse_bytes("12 XB").is_err());
/// ```
#[inline]
pub fn parse_bytes(value: &str) -> Result<u64, String> {
    let value = value.trim_matches(WHITESPACE);

    if let Ok(v) = value.parse::<u64>() {
        return Ok(v);
    }

    parse_decimal(value)
}

fn parse_decimal(value: &str) -> Result<u64, String> {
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

        suffix.parse::<Unit>().map_err(|UnitParseError(unit)| {
            format!("Failed to parse byte size {value:?}: unknown unit {unit:?}")
        })?
    };

    Ok(scaled_bytes(whole, fraction, unit.bytes()))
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
/// # use bytesize_parser as bytesize;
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
    /// Returns the number of bytes in one unit.
    ///
    /// ```
    /// # use bytesize_parser as bytesize;
    /// use bytesize::Unit;
    ///
    /// assert_eq!(Unit::KiloByte.bytes(), 1000);
    /// assert_eq!(Unit::KibiByte.bytes(), 1024);
    /// ```
    #[inline]
    pub const fn bytes(self) -> u64 {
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

    /// Returns the canonical symbol for this unit.
    ///
    /// ```
    /// # use bytesize_parser as bytesize;
    /// use bytesize::Unit;
    ///
    /// assert_eq!("kb".parse::<Unit>().unwrap().symbol(), "kB");
    /// assert_eq!("ki".parse::<Unit>().unwrap().symbol(), "KiB");
    /// ```
    #[inline]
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

        #[inline]
        fn add(self, other: u64) -> Self::Output {
            self.bytes() + other
        }
    }

    impl ops::Add<Unit> for u64 {
        type Output = u64;

        #[inline]
        fn add(self, other: Unit) -> Self::Output {
            self + other.bytes()
        }
    }

    impl ops::Mul<u64> for Unit {
        type Output = u64;

        #[inline]
        fn mul(self, other: u64) -> Self::Output {
            self.bytes() * other
        }
    }

    impl ops::Mul<Unit> for u64 {
        type Output = u64;

        #[inline]
        fn mul(self, other: Unit) -> Self::Output {
            self * other.bytes()
        }
    }

    impl ops::Add<f64> for Unit {
        type Output = f64;

        #[inline]
        fn add(self, other: f64) -> Self::Output {
            self.bytes() as f64 + other
        }
    }

    impl ops::Add<Unit> for f64 {
        type Output = f64;

        #[inline]
        fn add(self, other: Unit) -> Self::Output {
            other.bytes() as f64 + self
        }
    }

    impl ops::Mul<f64> for Unit {
        type Output = f64;

        #[inline]
        fn mul(self, other: f64) -> Self::Output {
            self.bytes() as f64 * other
        }
    }

    impl ops::Mul<Unit> for f64 {
        type Output = f64;

        #[inline]
        fn mul(self, other: Unit) -> Self::Output {
            other.bytes() as f64 * self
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
            unreachable!("A UTF-8 character boundary must occur within four bytes")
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
        write!(f, "Unknown byte unit {:?}", self.0)
    }
}

impl core::error::Error for UnitParseError {}

#[cfg(test)]
mod tests {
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
}
