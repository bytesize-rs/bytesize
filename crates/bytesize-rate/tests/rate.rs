//! Check calculations, parsing, and formatting through the public API.

use std::time::Duration;

use bytesize::ByteSize;
use bytesize_rate::{ByteRate, ByteRateError};

#[test]
fn measure_and_estimate_transfers() {
    let rate = ByteRate::from_transfer(ByteSize::mb(25), Duration::from_millis(250)).unwrap();

    assert_eq!(rate.bytes_per_second(), ByteSize::mb(100));
    assert_eq!(
        rate.duration_for(ByteSize::mb(150)),
        Ok(Duration::from_millis(1500))
    );
    assert_eq!(
        rate.size_for(Duration::from_millis(1500)),
        Ok(ByteSize::mb(150))
    );
}

#[test]
fn rounding_preserves_transfer_boundaries() {
    let rate = ByteRate::from_transfer(ByteSize::b(7), Duration::from_secs(2)).unwrap();

    assert_eq!(rate, ByteRate::per_second(ByteSize::b(3)));
    assert_eq!(
        rate.duration_for(ByteSize::b(1)),
        Ok(Duration::from_nanos(333_333_334))
    );
    assert_eq!(
        rate.size_for(Duration::from_nanos(333_333_333)),
        Ok(ByteSize::b(0))
    );
    assert_eq!(
        rate.size_for(Duration::from_nanos(333_333_334)),
        Ok(ByteSize::b(1))
    );
    assert_eq!(
        ByteRate::MAX.duration_for(ByteSize::b(1)),
        Ok(Duration::from_nanos(1))
    );
}

#[test]
fn zero_and_small_rates() {
    let second = Duration::from_secs(1);

    assert_eq!(
        ByteRate::from_transfer(ByteSize::ZERO, second),
        Ok(ByteRate::ZERO)
    );
    assert_eq!(
        ByteRate::from_transfer(ByteSize::ZERO, Duration::ZERO),
        Err(ByteRateError::ZeroDuration)
    );
    assert_eq!(
        ByteRate::from_transfer(ByteSize::b(1), Duration::from_secs(2)),
        Err(ByteRateError::BelowResolution)
    );

    assert_eq!(
        ByteRate::ZERO.duration_for(ByteSize::ZERO),
        Ok(Duration::ZERO)
    );
    assert_eq!(
        ByteRate::ZERO.duration_for(ByteSize::b(1)),
        Err(ByteRateError::ZeroRate)
    );
    assert_eq!(ByteRate::ZERO.size_for(Duration::MAX), Ok(ByteSize::ZERO));
    assert_eq!(ByteRate::MAX.size_for(Duration::ZERO), Ok(ByteSize::ZERO));
}

#[test]
fn large_values_do_not_wrap() {
    let second = Duration::from_secs(1);
    let rate = ByteRate::per_second(ByteSize::b(1));

    assert_eq!(
        rate.duration_for(ByteSize::MAX),
        Ok(Duration::from_secs(u64::MAX))
    );
    assert_eq!(
        ByteRate::from_transfer(ByteSize::MAX, second),
        Ok(ByteRate::MAX)
    );
    assert_eq!(
        ByteRate::from_transfer(ByteSize::MAX, Duration::from_nanos(1)),
        Err(ByteRateError::Overflow)
    );

    assert_eq!(ByteRate::MAX.size_for(second), Ok(ByteSize::MAX));
    assert_eq!(
        ByteRate::MAX.size_for(second + Duration::from_nanos(1)),
        Err(ByteRateError::Overflow)
    );
    assert_eq!(
        ByteRate::MAX.size_for(Duration::MAX),
        Err(ByteRateError::Overflow)
    );
}

#[test]
fn parse_rates() {
    for (input, size) in [
        ("100 MB/s", ByteSize::mb(100)),
        ("50 MiB/s", ByteSize::mib(50)),
        ("1 Gbps", ByteSize::mb(125)),
        ("1 GBps", ByteSize::gb(1)),
        ("1 Gb/s", ByteSize::mb(125)),
        ("\t1.5Mibps ", ByteSize::kib(192)),
        ("2.01\tkB/s", ByteSize::b(2010)),
        (".5 KiB/s", ByteSize::b(512)),
        ("8 bps", ByteSize::b(1)),
        ("0 B/s", ByteSize::ZERO),
        ("18446744073709551615 B/s", ByteSize::MAX),
        ("147573952589676412920 bps", ByteSize::MAX),
        ("18.446744073709551615 EB/s", ByteSize::MAX),
    ] {
        assert_eq!(input.parse(), Ok(ByteRate::per_second(size)), "{input}");
    }
}

#[test]
fn reject_invalid_rates() {
    for input in [
        "",
        "1",
        "1/s",
        "1 MB",
        "1 M/s",
        "1 MB/min",
        "1 MB/s/s",
        "1 MB ps",
        "1\nMB/s",
        "-2 MB/s",
        ". B/s",
        "1.2.3 MB/s",
        "NaN B/s",
        "1 🦀/s",
    ] {
        assert!(input.parse::<ByteRate>().is_err(), "{input}");
    }

    for input in ["1 bps", "9 bps", "0.1 B/s"] {
        assert_eq!(
            input.parse::<ByteRate>(),
            Err(ByteRateError::FractionalByte),
            "{input}"
        );
    }

    for input in [
        "18446744073709551616 B/s",
        "147573952589676412928 bps",
        "18.446744073709551616 EB/s",
        "340282366920938463463374607431768211455 GiB/s",
        "9999999999999999999999999999999999999999 B/s",
    ] {
        assert_eq!(
            input.parse::<ByteRate>(),
            Err(ByteRateError::Overflow),
            "{input}"
        );
    }
}

#[test]
fn format_rates() {
    let rate = ByteRate::per_second(ByteSize::mib(50));

    assert_eq!(rate.to_string(), "50.0 MiB/s");
    assert_eq!(rate.display().iec().to_string(), "50.0 MiB/s");
    assert_eq!(rate.display().si().to_string(), "52.4 MB/s");
    assert_eq!(rate.display().iec_bits().to_string(), "400.0 Mibps");
    assert_eq!(rate.display().si_bits().to_string(), "419.4 Mbps");
    assert_eq!(format!("{rate:*>13.2}"), "**50.00 MiB/s");
    assert_eq!(
        format!("{:<12.2}", rate.display().si_bits()),
        "419.43 Mbps "
    );
    assert_eq!(ByteRate::ZERO.to_string(), "0 B/s");
    assert_eq!(ByteRate::MAX.display().si_bits().to_string(), "147.6 Ebps");

    let gigabit = "1 Gbps".parse::<ByteRate>().unwrap();
    assert_eq!(gigabit.display().si_bits().to_string(), "1.0 Gbps");
}
