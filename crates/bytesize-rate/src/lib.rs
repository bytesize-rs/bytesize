//! Use `ByteRate` to measure throughput and estimate transfer times.
//! A rate stores a whole number of bytes per second.
//!
//! Write `B` for bytes and `b` for bits. For example, `1 Gbps` is the same as
//! `125 MB/s`. Use `MiB/s` for mebibytes per second.
//!
//! ```
//! use std::time::Duration;
//!
//! use bytesize_rate::{ByteRate, ByteSize};
//!
//! let rate = ByteRate::from_transfer(ByteSize::mb(25), Duration::from_millis(250))?;
//! assert_eq!(rate, "100 MB/s".parse()?);
//! assert_eq!(rate.duration_for(ByteSize::gb(1))?, Duration::from_secs(10));
//!
//! let link = "1 Gbps".parse::<ByteRate>()?;
//! assert_eq!(link.size_for(Duration::from_secs(2))?, ByteSize::mb(250));
//! assert_eq!(link.display().si_bits().to_string(), "1.0 Gbps");
//! # Ok::<(), bytesize_rate::ByteRateError>(())
//! ```
//!
//! Measurements round down to whole bytes per second. Transfer times round up
//! to whole nanoseconds. Parsing requires an exact whole-byte rate.
//! A zero measurement interval, a positive rate below one byte per second,
//! and overflow each return an error.
//!
//! Disable the default `std` feature to use this crate with `no_std` and `alloc`.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use core::{fmt, time::Duration};

mod display;
mod parse;

pub use bytesize::ByteSize;

pub use self::display::Display;

const NANOS_PER_SEC: u128 = 1_000_000_000;

/// A transfer rate in whole bytes per second.
///
/// Use [`ByteRate::per_second`] for a known rate or [`ByteRate::from_transfer`]
/// to measure a transfer.
///
/// # Parsing
///
/// Use `B` for bytes and `b` for bits. Both `/s` and `ps` mean per second.
/// SI and IEC prefixes follow [`bytesize::Unit`]. Decimal values are valid
/// if the result is a whole number of bytes per second.
///
/// ```
/// use bytesize::ByteSize;
/// use bytesize_rate::ByteRate;
///
/// let rate = "50 MiB/s".parse::<ByteRate>().unwrap();
/// assert_eq!(rate.bytes_per_second(), ByteSize::mib(50));
/// assert_eq!(rate, "400 Mibps".parse().unwrap());
/// assert!("1 bps".parse::<ByteRate>().is_err());
/// ```
#[derive(Debug, Copy, Clone, PartialEq, PartialOrd, Eq, Ord, Hash, Default)]
pub struct ByteRate(ByteSize);

impl ByteRate {
    /// A rate of zero bytes per second.
    pub const ZERO: Self = Self(ByteSize::b(0));

    /// The largest representable rate, [`u64::MAX`] bytes per second.
    pub const MAX: Self = Self(ByteSize::b(u64::MAX));

    /// Creates a rate from the amount of data transferred in one second.
    pub const fn per_second(size: ByteSize) -> Self {
        Self(size)
    }

    /// Returns the amount of data transferred in one second.
    pub const fn bytes_per_second(self) -> ByteSize {
        self.0
    }

    /// Returns `true` if the rate is zero.
    pub const fn is_zero(self) -> bool {
        self.0.as_u64() == 0
    }

    /// Computes the average rate and rounds down to whole bytes per second.
    ///
    /// # Errors
    ///
    /// Returns an error if `elapsed` is zero, a positive rate is less than
    /// one byte per second, or the result exceeds [`Self::MAX`].
    pub fn from_transfer(size: ByteSize, elapsed: Duration) -> Result<Self, ByteRateError> {
        let scaled = u128::from(size.as_u64()) * NANOS_PER_SEC;
        let rate = scaled
            .checked_div(elapsed.as_nanos())
            .ok_or(ByteRateError::ZeroDuration)?;

        if rate == 0 && scaled != 0 {
            return Err(ByteRateError::BelowResolution);
        }

        let bytes = u64::try_from(rate).map_err(|_| ByteRateError::Overflow)?;

        Ok(Self::per_second(ByteSize::b(bytes)))
    }

    /// Returns the time to transfer `size`, rounded up to the next nanosecond.
    ///
    /// An empty transfer always takes zero time.
    ///
    /// # Errors
    ///
    /// Returns [`ByteRateError::ZeroRate`] for a nonempty transfer at zero rate.
    pub fn duration_for(self, size: ByteSize) -> Result<Duration, ByteRateError> {
        if size.as_u64() == 0 {
            return Ok(Duration::ZERO);
        }

        if self.is_zero() {
            return Err(ByteRateError::ZeroRate);
        }

        let nanos =
            (u128::from(size.as_u64()) * NANOS_PER_SEC).div_ceil(u128::from(self.0.as_u64()));

        // At one byte per second, even u64::MAX bytes fit in Duration.
        Ok(Duration::new(
            (nanos / NANOS_PER_SEC) as u64,
            (nanos % NANOS_PER_SEC) as u32,
        ))
    }

    /// Returns the whole bytes transferred in `elapsed`.
    ///
    /// # Errors
    ///
    /// Returns [`ByteRateError::Overflow`] if the result exceeds [`u64::MAX`] bytes.
    pub fn size_for(self, elapsed: Duration) -> Result<ByteSize, ByteRateError> {
        let scaled = u128::from(self.0.as_u64())
            .checked_mul(elapsed.as_nanos())
            .ok_or(ByteRateError::Overflow)?;

        let bytes = u64::try_from(scaled / NANOS_PER_SEC).map_err(|_| ByteRateError::Overflow)?;

        Ok(ByteSize::b(bytes))
    }

    /// Returns a formatting wrapper. The default style uses IEC bytes per second.
    pub fn display(self) -> Display {
        Display::new(self.0)
    }
}

/// An error when computing or parsing a [`ByteRate`] or estimating a transfer.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ByteRateError {
    /// The measurement interval is zero.
    ZeroDuration,
    /// A nonempty transfer cannot finish at zero rate.
    ZeroRate,
    /// The measured rate is positive but less than one byte per second.
    BelowResolution,
    /// The result exceeds the range of a rate or byte count.
    Overflow,
    /// The input has no valid nonnegative decimal number.
    InvalidNumber,
    /// The input has no valid unit of bytes or bits per second.
    InvalidUnit,
    /// The input does not specify a whole number of bytes per second.
    FractionalByte,
}

impl fmt::Display for ByteRateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZeroDuration => "cannot measure a rate over zero time",
            Self::ZeroRate => "cannot transfer data at zero rate",
            Self::BelowResolution => "measured rate is below one byte per second",
            Self::Overflow => "rate or size exceeds u64::MAX",
            Self::InvalidNumber => "expected a nonnegative decimal number",
            Self::InvalidUnit => "expected a unit of bytes or bits per second",
            Self::FractionalByte => "expected a whole number of bytes per second",
        })
    }
}

impl core::error::Error for ByteRateError {}
