use core::str::FromStr;

use bytesize::{ByteSize, Unit};

use super::{ByteRate, ByteRateError};

impl FromStr for ByteRate {
    type Err = ByteRateError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        const WHITESPACE: [char; 2] = [' ', '\t'];

        let input = input.trim_matches(WHITESPACE);
        let end = input
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(input.len());
        let (number, suffix) = input.split_at(end);
        let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));

        if (whole.is_empty() && fraction.is_empty()) || fraction.contains('.') {
            return Err(ByteRateError::InvalidNumber);
        }

        let unit = suffix.trim_start_matches(WHITESPACE);
        let unit = unit
            .strip_suffix("/s")
            .or_else(|| unit.strip_suffix("ps"))
            .ok_or(ByteRateError::InvalidUnit)?;

        // Unit ignores case, so distinguish bits from bytes before parsing it.
        let divisor = match unit.as_bytes().last() {
            Some(b'B') => 1,
            Some(b'b') => 8,
            _ => return Err(ByteRateError::InvalidUnit),
        };
        let unit = unit
            .parse::<Unit>()
            .map_err(|_| ByteRateError::InvalidUnit)?;

        // bytesize 2.7.1 supports multiplication but does not have Unit::bytes yet.
        let factor = u128::from(1_u64 * unit);

        let whole = if whole.is_empty() {
            0
        } else {
            whole.parse::<u128>().map_err(|_| ByteRateError::Overflow)?
        };

        // Multiply the decimal fraction from right to left. A nonzero digit
        // after the decimal point means the scaled count is not an integer.
        let mut carry = 0;
        for digit in fraction.bytes().rev() {
            let product = u128::from(digit - b'0') * factor + carry;

            if product % 10 != 0 {
                return Err(ByteRateError::FractionalByte);
            }

            carry = product / 10;
        }

        let count = whole
            .checked_mul(factor)
            .and_then(|count| count.checked_add(carry))
            .ok_or(ByteRateError::Overflow)?;

        if count % divisor != 0 {
            return Err(ByteRateError::FractionalByte);
        }

        let bytes = u64::try_from(count / divisor).map_err(|_| ByteRateError::Overflow)?;

        Ok(Self::per_second(ByteSize::b(bytes)))
    }
}
