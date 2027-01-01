use core::{fmt, write};

use crate::ByteSize;

const BITS_PER_BYTE: u64 = 8;

const POWERS_SI_U64: [u64; 7] = [
    1,
    crate::KB,
    crate::MB,
    crate::GB,
    crate::TB,
    crate::PB,
    crate::EB,
];

const POWERS_IEC_F64: [f64; 7] = [
    1.0,
    crate::KIB as f64,
    crate::MIB as f64,
    crate::GIB as f64,
    crate::TIB as f64,
    crate::PIB as f64,
    crate::EIB as f64,
];

const POWERS_SI_F64: [f64; 7] = [
    1.0,
    crate::KB as f64,
    crate::MB as f64,
    crate::GB as f64,
    crate::TB as f64,
    crate::PB as f64,
    crate::EB as f64,
];

/// Format / style to use when displaying a [`ByteSize`].
#[derive(Debug, Clone, Copy)]
pub(crate) enum Format {
    Iec,
    IecShort,
    Si,
    SiShort,
    IecBits,
    SiBits,
}

impl Format {
    fn unit(self) -> u64 {
        match self {
            Format::Iec | Format::IecShort => crate::KIB,
            Format::Si | Format::SiShort => crate::KB,
            Format::IecBits => crate::KIB,
            Format::SiBits => crate::KB,
        }
    }

    fn is_iec(self) -> bool {
        matches!(self, Format::Iec | Format::IecShort | Format::IecBits)
    }

    fn unit_divisors(self) -> &'static [f64; 7] {
        if self.is_iec() {
            &POWERS_IEC_F64
        } else {
            &POWERS_SI_F64
        }
    }

    fn unit_prefixes(self) -> &'static [u8] {
        match self {
            Format::Iec | Format::IecShort | Format::IecBits => crate::UNITS_IEC.as_bytes(),
            Format::Si | Format::SiShort | Self::SiBits => crate::UNITS_SI.as_bytes(),
        }
    }

    fn unit_separator(self) -> &'static str {
        match self {
            Format::Iec | Format::Si | Format::IecBits | Format::SiBits => " ",
            Format::IecShort | Format::SiShort => "",
        }
    }

    fn unit_suffix(self) -> &'static str {
        match self {
            Format::Iec => "iB",
            Format::Si => "B",
            Format::IecShort | Format::SiShort => "",
            Format::IecBits => "ib",
            Format::SiBits => "b",
        }
    }

    fn is_bits(self) -> bool {
        matches!(self, Format::IecBits | Format::SiBits)
    }
}

/// Formatting display wrapper for [`ByteSize`].
///
/// The default style is [`iec()`](Self::iec()). Width and alignment apply to the
/// entire value, including the unit. Precision sets the number of decimal places
/// for scaled values.
///
/// # Examples
///
/// ```
/// # use bytesize::ByteSize;
/// assert_eq!(format!("{:>10.2}", ByteSize::kb(1).display().si()), "   1.00 kB");
///
/// assert_eq!(
///     "1.0 MiB",
///     ByteSize::mib(1).display().iec().to_string(),
/// );
///
/// assert_eq!(
///     "42.0k",
///     ByteSize::kb(42).display().si_short().to_string(),
/// );
/// ```
#[derive(Debug, Clone)]
pub struct Display {
    pub(crate) byte_size: ByteSize,
    pub(crate) format: Format,
}

impl Display {
    /// Format using IEC (binary) units.
    ///
    /// E.g., `11.8 MiB`.
    #[must_use]
    #[doc(alias = "binary")]
    pub const fn iec(mut self) -> Self {
        self.format = Format::Iec;
        self
    }

    /// Format using a short style and IEC (binary) units.
    ///
    /// E.g., `11.8M`.
    ///
    /// Designed to produce output compatible with `sort -h`.
    #[must_use]
    #[doc(alias = "binary")]
    pub const fn iec_short(mut self) -> Self {
        self.format = Format::IecShort;
        self
    }

    /// Format using SI (decimal) units.
    ///
    /// E.g., `12.3 MB`.
    #[must_use]
    #[doc(alias = "decimal")]
    pub const fn si(mut self) -> Self {
        self.format = Format::Si;
        self
    }

    /// Format using a short style and SI (decimal) units.
    ///
    /// E.g., `12.3M`.
    #[must_use]
    #[doc(alias = "decimal")]
    pub const fn si_short(mut self) -> Self {
        self.format = Format::SiShort;
        self
    }

    /// Format as equivalent number of bits using IEC (binary) units.
    ///
    /// E.g., `12.3 Mib`.
    #[must_use]
    pub const fn iec_bits(mut self) -> Self {
        self.format = Format::IecBits;
        self
    }

    /// Format as equivalent number of bits using SI (decimal) units.
    ///
    /// E.g., `12.3 Mb`.
    #[must_use]
    pub const fn si_bits(mut self) -> Self {
        self.format = Format::SiBits;
        self
    }

    /// Formats small values and `precision <= 3` into `buf` without floating-point formatting.
    fn format_fast(&self, buf: &mut [u8; 20], precision: usize) -> Option<usize> {
        let bytes = self.byte_size.as_u64();
        let is_bits = self.format.is_bits();
        let unit = self.format.unit();
        let unit_separator = self.format.unit_separator();

        let threshold = if is_bits {
            unit.div_ceil(BITS_PER_BYTE)
        } else {
            unit
        };

        if bytes < threshold {
            let value = if is_bits {
                bytes * BITS_PER_BYTE
            } else {
                bytes
            };

            let mut len = write_u64_small(buf, value);
            if !unit_separator.is_empty() {
                buf[len] = b' ';
                len += 1;
            }
            buf[len] = if is_bits { b'b' } else { b'B' };
            len += 1;

            return Some(len);
        }

        if precision > 3 {
            return None;
        }

        let scale: u64 = match precision {
            0 => 1,
            1 => 10,
            2 => 100,
            _ => 1_000,
        };

        let is_iec = self.format.is_iec();
        let unit_prefixes = self.format.unit_prefixes();
        let unit_suffix = self.format.unit_suffix();

        let mut exp = ideal_unit(bytes, is_iec, is_bits);
        let quantity = if is_bits {
            u128::from(bytes) * u128::from(BITS_PER_BYTE)
        } else {
            u128::from(bytes)
        };
        let scaled_num = quantity * u128::from(scale);

        let mut rounded = if is_iec {
            round_half_to_even_pow2(scaled_num, (exp as u32) * 10)
        } else {
            round_half_to_even(scaled_num, u128::from(POWERS_SI_U64[exp]))
        };

        // Rounding to `precision` digits can carry the value up to a whole `unit` (e.g.,
        // 1,048,575 B is 1023.999 KiB, which would print as "1024.0 KiB"), so show it in the
        // next unit instead ("1.0 MiB").
        if exp < unit_prefixes.len() && rounded >= unit * scale {
            exp += 1;
            rounded = if is_iec {
                round_half_to_even_pow2(scaled_num, (exp as u32) * 10)
            } else {
                round_half_to_even(scaled_num, u128::from(POWERS_SI_U64[exp]))
            };
        }

        let int_part = rounded / scale;
        let frac_part = rounded % scale;

        let mut len = write_u64_small(buf, int_part);

        if precision > 0 {
            buf[len] = b'.';
            len += 1;
            let mut rem = frac_part;
            for pos in (len..len + precision).rev() {
                buf[pos] = b'0' + (rem % 10) as u8;
                rem /= 10;
            }
            len += precision;
        }

        if !unit_separator.is_empty() {
            buf[len] = b' ';
            len += 1;
        }

        buf[len] = unit_prefixes[exp - 1];
        len += 1;

        let suffix_bytes = unit_suffix.as_bytes();
        buf[len..len + suffix_bytes.len()].copy_from_slice(suffix_bytes);
        len += suffix_bytes.len();

        Some(len)
    }

    fn write_value_float(&self, f: &mut impl fmt::Write, precision: usize) -> fmt::Result {
        let bytes = self.byte_size.as_u64();
        let is_bits = self.format.is_bits();
        let is_iec = self.format.is_iec();
        let unit = self.format.unit();
        let unit_prefixes = self.format.unit_prefixes();
        let unit_separator = self.format.unit_separator();
        let unit_suffix = self.format.unit_suffix();
        let divisors = self.format.unit_divisors();

        let size = bytes as f64 * if is_bits { BITS_PER_BYTE as f64 } else { 1.0 };

        let mut exp = ideal_unit(bytes, is_iec, is_bits);
        let mut value = size / divisors[exp];

        if exp < unit_prefixes.len() && rounds_up_to_unit(value, unit, precision) {
            exp += 1;
            value = size / divisors[exp];
        }

        let unit_prefix = unit_prefixes[exp - 1] as char;

        write!(
            f,
            "{value:.precision$}{unit_separator}{unit_prefix}{unit_suffix}",
        )
    }
}

impl fmt::Display for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let precision = f.precision().unwrap_or(1);

        let mut fast_buf = [0u8; 20];
        if let Some(len) = self.format_fast(&mut fast_buf, precision) {
            let text = core::str::from_utf8(&fast_buf[..len]).unwrap();
            return match f.width() {
                None => f.write_str(text),
                Some(width) => write_padded(f, text, width),
            };
        }

        let Some(width) = f.width() else {
            return self.write_value_float(f, precision);
        };

        let mut stack_buf = StackBuf::new();
        if self.write_value_float(&mut stack_buf, precision).is_ok() {
            return write_padded(f, stack_buf.as_str(), width);
        }

        // Measure the rounded value and unit for very large precision (> ~50 digits).
        // Formatter::pad would also use precision to truncate the text, which can cut off the unit.
        let mut counter = ByteCounter::default();
        self.write_value_float(&mut counter, precision)?;

        write_with_padding(f, width.saturating_sub(counter.count), |f| {
            self.write_value_float(f, precision)
        })
    }
}

#[inline]
fn write_padded(f: &mut fmt::Formatter<'_>, content: &str, width: usize) -> fmt::Result {
    // `Display` output is always ASCII, so byte length equals character count.
    let padding = width.saturating_sub(content.len());
    if padding == 0 {
        return f.write_str(content);
    }

    write_with_padding(f, padding, |f| f.write_str(content))
}

fn write_with_padding(
    f: &mut fmt::Formatter<'_>,
    padding: usize,
    write_content: impl FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result,
) -> fmt::Result {
    let (left, right) = match f.align() {
        Some(fmt::Alignment::Right) => (padding, 0),
        Some(fmt::Alignment::Center) => (padding / 2, padding - padding / 2),
        Some(fmt::Alignment::Left) | None => (0, padding),
    };

    let mut buf = [0u8; 4];
    let fill = f.fill().encode_utf8(&mut buf);

    for _ in 0..left {
        f.write_str(fill)?;
    }

    write_content(f)?;

    for _ in 0..right {
        f.write_str(fill)?;
    }

    Ok(())
}

struct StackBuf {
    buf: [u8; 64],
    len: usize,
}

impl StackBuf {
    #[inline]
    fn new() -> Self {
        Self {
            buf: [0; 64],
            len: 0,
        }
    }

    #[inline]
    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap()
    }
}

impl fmt::Write for StackBuf {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let new_len = self.len.checked_add(bytes.len()).ok_or(fmt::Error)?;
        if new_len > self.buf.len() {
            return Err(fmt::Error);
        }
        self.buf[self.len..new_len].copy_from_slice(bytes);
        self.len = new_len;
        Ok(())
    }
}

#[derive(Default)]
struct ByteCounter {
    count: usize,
}

impl fmt::Write for ByteCounter {
    fn write_str(&mut self, value: &str) -> fmt::Result {
        // `Display` output is always ASCII.
        self.count += value.len();
        Ok(())
    }
}

/// Returns the unit exponent in `1..=6` for `bytes >= threshold`.
#[inline]
fn ideal_unit(bytes: u64, is_iec: bool, is_bits: bool) -> usize {
    if is_iec {
        let log2 = bytes.ilog2() + if is_bits { 3 } else { 0 };
        (log2 / 10) as usize
    } else if is_bits {
        // 1000^k / 8 is exact for all k >= 1.
        const SI_BITS_THRESHOLDS: [u64; 5] = [
            crate::MB / BITS_PER_BYTE,
            crate::GB / BITS_PER_BYTE,
            crate::TB / BITS_PER_BYTE,
            crate::PB / BITS_PER_BYTE,
            crate::EB / BITS_PER_BYTE,
        ];
        1 + SI_BITS_THRESHOLDS.partition_point(|&t| bytes >= t)
    } else {
        (bytes.ilog10() / 3) as usize
    }
}

#[inline]
fn round_half_to_even_pow2(num: u128, shift: u32) -> u64 {
    let quot = num >> shift;
    let rem = num & ((1u128 << shift) - 1);
    let half = 1u128 << (shift - 1);
    if rem > half || (rem == half && (quot & 1) == 1) {
        (quot + 1) as u64
    } else {
        quot as u64
    }
}

#[inline]
fn round_half_to_even(num: u128, den: u128) -> u64 {
    let quot = num / den;
    let rem = num % den;
    let twice_rem = rem * 2;
    if twice_rem > den || (twice_rem == den && (quot & 1) == 1) {
        (quot + 1) as u64
    } else {
        quot as u64
    }
}

/// Writes a small integer (`0..=1023`) as ASCII decimal into `buf` and returns bytes written.
#[inline]
fn write_u64_small(buf: &mut [u8], mut n: u64) -> usize {
    if n < 10 {
        buf[0] = b'0' + n as u8;
        return 1;
    }
    if n < 100 {
        buf[0] = b'0' + (n / 10) as u8;
        buf[1] = b'0' + (n % 10) as u8;
        return 2;
    }
    if n < 1000 {
        buf[0] = b'0' + (n / 100) as u8;
        let rem = n % 100;
        buf[1] = b'0' + (rem / 10) as u8;
        buf[2] = b'0' + (rem % 10) as u8;
        return 3;
    }

    let mut tmp = [0u8; 20];
    let mut i = 20;
    while n > 0 {
        i -= 1;
        tmp[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    let len = 20 - i;
    buf[..len].copy_from_slice(&tmp[i..]);
    len
}

/// Returns true if `value` (which is below `unit`) is shown as `unit` or more when rounded to
/// `precision` decimal places.
#[inline]
fn rounds_up_to_unit(value: f64, unit: u64, precision: usize) -> bool {
    let unit = unit as f64;
    if value < unit - 0.5 {
        return false;
    }

    let mut half_last_digit = 0.5;

    for _ in 0..precision {
        half_last_digit /= 10.0;

        // Stop when more decimal places cannot change the threshold.
        if unit - half_last_digit == unit {
            break;
        }
    }

    value >= unit - half_last_digit
}

#[cfg(test)]
mod tests {
    use alloc::{format, string::ToString as _};
    use core::fmt::Write as _;

    use quickcheck_macros::quickcheck;

    use super::*;

    #[test]
    fn const_display_styles() {
        const SIZE: ByteSize = ByteSize::b(1536);
        const STYLES: [Display; 6] = [
            SIZE.display().iec(),
            SIZE.display().iec_short(),
            SIZE.display().si(),
            SIZE.display().si_short(),
            SIZE.display().iec_bits(),
            SIZE.display().si_bits(),
        ];

        assert_eq!(
            STYLES.map(|style| style.to_string()),
            ["1.5 KiB", "1.5K", "1.5 kB", "1.5k", "12.0 Kib", "12.3 kb"]
        );
    }

    fn ideal_unit_reference(size: f64, unit: u64) -> usize {
        assert!(
            size >= unit as f64,
            "Expected a size of at least {unit}, got {size}"
        );

        let mut ideal_prefix = 0;
        let mut ideal_size = size;

        loop {
            ideal_prefix += 1;
            ideal_size /= unit as f64;

            if ideal_size < unit as f64 {
                break;
            }
        }

        ideal_prefix
    }
    #[quickcheck]
    fn ideal_unit_selection_iec(bytes: ByteSize) -> bool {
        if bytes.0 < 1025 {
            return true;
        }

        let size = bytes.0 as f64;

        ideal_unit(bytes.0, true, false) == ideal_unit_reference(size, crate::KIB)
    }

    #[quickcheck]
    fn ideal_unit_selection_si(bytes: ByteSize) -> bool {
        if bytes.0 < 1025 {
            return true;
        }

        let size = bytes.0 as f64;

        ideal_unit(bytes.0, false, false) == ideal_unit_reference(size, crate::KB)
    }

    #[quickcheck]
    fn ideal_unit_selection_iec_bits(bytes: ByteSize) -> bool {
        if bytes.0 < 128 {
            return true;
        }

        let size = bytes.0 as f64 * BITS_PER_BYTE as f64;

        ideal_unit(bytes.0, true, true) == ideal_unit_reference(size, crate::KIB)
    }

    #[quickcheck]
    fn ideal_unit_selection_si_bits(bytes: ByteSize) -> bool {
        if bytes.0 < 125 {
            return true;
        }

        let size = bytes.0 as f64 * BITS_PER_BYTE as f64;

        ideal_unit(bytes.0, false, true) == ideal_unit_reference(size, crate::KB)
    }

    #[test]
    fn ideal_unit_matches_reference_near_pebi_boundary() {
        for bytes in [
            1_125_899_906_842_621u64, // 1024^5 - 3
            1_125_899_906_842_622,    // 1024^5 - 2
            1_125_899_906_842_623,    // 1024^5 - 1
            1_125_899_906_842_624,    // 1024^5 exactly
        ] {
            let size = bytes as f64;
            assert_eq!(
                ideal_unit(bytes, true, false),
                ideal_unit_reference(size, crate::KIB),
                "IEC unit selection differs for {bytes} bytes",
            );
        }

        for bytes in [
            999_999_999_999_996u64, // 1000^5 - 4
            999_999_999_999_997,    // 1000^5 - 3
            999_999_999_999_998,    // 1000^5 - 2
            999_999_999_999_999,    // 1000^5 - 1
            1_000_000_000_000_000,  // 1000^5 exactly
        ] {
            let size = bytes as f64;
            assert_eq!(
                ideal_unit(bytes, false, false),
                ideal_unit_reference(size, crate::KB),
                "SI unit selection differs for {bytes} bytes",
            );
        }
    }

    #[test]
    fn display_matches_just_below_pebi_boundary() {
        assert_eq!(
            "1.0 PiB",
            Display {
                byte_size: ByteSize(1_125_899_906_842_623),
                format: Format::Iec,
            }
            .to_string()
        );
        assert_eq!(
            "1.0 PiB",
            Display {
                byte_size: ByteSize(1_125_899_906_842_624),
                format: Format::Iec,
            }
            .to_string()
        );
    }

    #[track_caller]
    fn assert_to_string(expected: &str, byte_size: ByteSize, format: Format) {
        assert_eq!(expected, Display { byte_size, format }.to_string());
    }

    #[test]
    fn to_string_iec() {
        let display = Display {
            byte_size: ByteSize::gib(1),
            format: Format::Iec,
        };
        assert_eq!("1.0 GiB", display.to_string());

        let display = Display {
            byte_size: ByteSize::gb(1),
            format: Format::Iec,
        };
        assert_eq!("953.7 MiB", display.to_string());
    }

    #[test]
    fn to_string_si() {
        let display = Display {
            byte_size: ByteSize::gib(1),
            format: Format::Si,
        };
        assert_eq!("1.1 GB", display.to_string());

        let display = Display {
            byte_size: ByteSize::gb(1),
            format: Format::Si,
        };
        assert_eq!("1.0 GB", display.to_string());
    }

    #[test]
    fn to_string_short() {
        let display = Display {
            byte_size: ByteSize::gib(1),
            format: Format::IecShort,
        };
        assert_eq!("1.0G", display.to_string());

        let display = Display {
            byte_size: ByteSize::gb(1),
            format: Format::IecShort,
        };
        assert_eq!("953.7M", display.to_string());
    }

    #[test]
    fn test_to_string_as() {
        assert_to_string("215 B", ByteSize::b(215), Format::Iec);
        assert_to_string("215 B", ByteSize::b(215), Format::Si);

        assert_to_string("1.0 KiB", ByteSize::kib(1), Format::Iec);
        assert_to_string("1.0 kB", ByteSize::kib(1), Format::Si);

        assert_to_string("293.9 KiB", ByteSize::kb(301), Format::Iec);
        assert_to_string("301.0 kB", ByteSize::kb(301), Format::Si);

        assert_to_string("1.0 MiB", ByteSize::mib(1), Format::Iec);
        assert_to_string("1.0 MB", ByteSize::mib(1), Format::Si);

        assert_to_string("1.9 GiB", ByteSize::mib(1907), Format::Iec);
        assert_to_string("2.0 GB", ByteSize::mib(1908), Format::Si);

        assert_to_string("399.6 MiB", ByteSize::mb(419), Format::Iec);
        assert_to_string("419.0 MB", ByteSize::mb(419), Format::Si);

        assert_to_string("482.4 GiB", ByteSize::gb(518), Format::Iec);
        assert_to_string("518.0 GB", ByteSize::gb(518), Format::Si);

        assert_to_string("741.2 TiB", ByteSize::tb(815), Format::Iec);
        assert_to_string("815.0 TB", ByteSize::tb(815), Format::Si);

        assert_to_string("540.9 PiB", ByteSize::pb(609), Format::Iec);
        assert_to_string("609.0 PB", ByteSize::pb(609), Format::Si);
    }

    #[test]
    fn to_string_bits() {
        assert_to_string("1016 b", ByteSize(127), Format::IecBits);
        assert_to_string("1.0 Kib", ByteSize(128), Format::IecBits);
        assert_to_string("992 b", ByteSize(124), Format::SiBits);
        assert_to_string("1.0 kb", ByteSize(125), Format::SiBits);

        assert_to_string("7.8 Kib", ByteSize::kb(1), Format::IecBits);
        assert_to_string("8.0 kb", ByteSize::kb(1), Format::SiBits);
        assert_to_string("128.0 Eib", ByteSize(u64::MAX), Format::IecBits);
        assert_to_string("147.6 Eb", ByteSize(u64::MAX), Format::SiBits);
    }

    #[test]
    fn display_bits_public_api() {
        assert_eq!("1.0 Kib", ByteSize(128).display().iec_bits().to_string());
        assert_eq!("1.0 kb", ByteSize(125).display().si_bits().to_string());
    }

    #[test]
    fn display_wrapper_alignment() {
        let size = ByteSize::b(1536);
        let display = size.display();

        assert_eq!(format!("|{:>12.2}|", display.iec()), "|    1.50 KiB|");
        assert_eq!(format!("{:12.2}", size.display()), format!("{size:12.2}"));
        assert_eq!(format!("{:·^10}", size.display().si()), "··1.5 kB··");
        assert_eq!(format!("{:-<7}", size.display().iec_short()), "1.5K---");
        assert_eq!(format!("{:>7}", size.display().si_short()), "   1.5k");
        assert_eq!(format!("{:>10.0}", size.display().iec_bits()), "    12 Kib");
        assert_eq!(format!("{:>10.0}", size.display().si_bits()), "     12 kb");
        assert_eq!(format!("{:3.2}", size.display()), "1.50 KiB");
        assert_eq!(format!("{:🦀^6}", ByteSize::b(5).display()), "🦀5 B🦀🦀");
        assert_eq!(
            format!("{:>10}", ByteSize::b(1_048_575).display()),
            "   1.0 MiB"
        );
    }

    #[test]
    fn display_propagates_write_errors() {
        struct FailingWriter;

        impl fmt::Write for FailingWriter {
            fn write_str(&mut self, _: &str) -> fmt::Result {
                Err(fmt::Error)
            }
        }

        let mut writer = FailingWriter;

        assert!(write!(writer, "{:>10}", ByteSize::b(1).display()).is_err());

        assert_eq!(
            Err(fmt::Error),
            write!(
                writer,
                "{}",
                Display {
                    byte_size: ByteSize(127),
                    format: Format::IecBits,
                },
            ),
        );
        assert_eq!(
            Err(fmt::Error),
            write!(
                writer,
                "{}",
                Display {
                    byte_size: ByteSize(1),
                    format: Format::Iec,
                },
            ),
        );
    }

    #[test]
    fn rounding_carries_into_next_unit() {
        assert_to_string("1023.9 KiB", ByteSize(1_048_524), Format::Iec);
        assert_to_string("1.0 MiB", ByteSize(1_048_525), Format::Iec);
        assert_to_string("1.0 MiB", ByteSize(1_048_575), Format::Iec);
        assert_to_string("1.0 GiB", ByteSize::gib(1) - ByteSize(1), Format::Iec);
        assert_to_string("1.0M", ByteSize(1_048_575), Format::IecShort);

        assert_to_string("999.9 kB", ByteSize(999_949), Format::Si);
        assert_to_string("1.0 MB", ByteSize(999_950), Format::Si);
        assert_to_string("1.0 GB", ByteSize::gb(1) - ByteSize(1), Format::Si);
        assert_to_string("1.0M", ByteSize(999_999), Format::SiShort);

        assert_to_string("1.0 Mib", ByteSize(131_071), Format::IecBits);
        assert_to_string("1.0 Mb", ByteSize(124_999), Format::SiBits);
    }

    #[test]
    fn rounding_carry_honors_precision() {
        let size = ByteSize(1_048_575); // 1023.999 KiB
        assert_eq!("1 MiB", format!("{size:.0}"));
        assert_eq!("1.00 MiB", format!("{size:.2}"));
        assert_eq!("1023.999 KiB", format!("{size:.3}"));

        // 1023.5 KiB rounds to 1024 at zero decimal places
        assert_eq!("1 MiB", format!("{:.0}", ByteSize(1_048_064)));
        assert_eq!("1023 KiB", format!("{:.0}", ByteSize(1_048_063)));
    }

    #[test]
    fn precision() {
        let size = ByteSize::mib(1908);
        assert_eq!("1.9 GiB".to_string(), format!("{size}"));
        assert_eq!("2 GiB".to_string(), format!("{size:.0}"));
        assert_eq!("1.86328 GiB".to_string(), format!("{size:.5}"));
    }
}
