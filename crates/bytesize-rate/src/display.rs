use alloc::format;
use core::fmt;

use bytesize::ByteSize;

use super::ByteRate;

impl fmt::Display for ByteRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.display(), f)
    }
}

/// Formats a [`ByteRate`] as bytes or bits per second.
///
/// Precision sets the decimal places for scaled values. Width and alignment
/// apply to the entire rate. Rounding can change the value when parsed again.
///
/// ```
/// use bytesize_rate::ByteRate;
///
/// let rate = "100 MB/s".parse::<ByteRate>().unwrap();
/// assert_eq!(rate.display().si().to_string(), "100.0 MB/s");
/// assert_eq!(format!("{:.2}", rate.display().iec()), "95.37 MiB/s");
/// assert_eq!(rate.display().si_bits().to_string(), "800.0 Mbps");
/// ```
#[derive(Debug, Clone)]
pub struct Display {
    value: bytesize::Display,
    suffix: &'static str,
}

impl Display {
    pub(crate) fn new(size: ByteSize) -> Self {
        Self {
            value: size.display(),
            suffix: "/s",
        }
    }

    /// Formats the rate in SI bytes per second, such as `100.0 MB/s`.
    #[must_use]
    pub fn si(self) -> Self {
        Self {
            value: self.value.si(),
            suffix: "/s",
        }
    }

    /// Formats the rate in IEC bytes per second, such as `50.0 MiB/s`.
    #[must_use]
    pub fn iec(self) -> Self {
        Self {
            value: self.value.iec(),
            suffix: "/s",
        }
    }

    /// Formats the rate in SI bits per second, such as `1.0 Gbps`.
    #[must_use]
    pub fn si_bits(self) -> Self {
        Self {
            value: self.value.si_bits(),
            suffix: "ps",
        }
    }

    /// Formats the rate in IEC bits per second, such as `400.0 Mibps`.
    #[must_use]
    pub fn iec_bits(self) -> Self {
        Self {
            value: self.value.iec_bits(),
            suffix: "ps",
        }
    }
}

impl fmt::Display for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Some(width) = f.width() else {
            fmt::Display::fmt(&self.value, f)?;
            return f.write_str(self.suffix);
        };

        // Formatter::pad would truncate the unit when precision is set.
        let precision = f.precision().unwrap_or(1);
        let rate = format!("{:.precision$}{}", self.value, self.suffix);
        let padding = width.saturating_sub(rate.len());
        let left = match f.align() {
            Some(fmt::Alignment::Right) => padding,
            Some(fmt::Alignment::Center) => padding / 2,
            _ => 0,
        };

        let mut buf = [0; 4];
        let fill = f.fill().encode_utf8(&mut buf);

        for _ in 0..left {
            f.write_str(fill)?;
        }

        f.write_str(&rate)?;

        for _ in left..padding {
            f.write_str(fill)?;
        }

        Ok(())
    }
}
