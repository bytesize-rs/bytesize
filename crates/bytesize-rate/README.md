## ByteRate

<!-- cargo-rdme start -->

Use `ByteRate` to measure throughput and estimate transfer times. A rate stores a whole number of bytes per second.

Write `B` for bytes and `b` for bits. For example, `1 Gbps` is the same as `125 MB/s`. Use `MiB/s` for mebibytes per second.

```rust
use std::time::Duration;

use bytesize_rate::{ByteRate, ByteSize};

let rate = ByteRate::from_transfer(ByteSize::mb(25), Duration::from_millis(250))?;
assert_eq!(rate, "100 MB/s".parse()?);
assert_eq!(rate.duration_for(ByteSize::gb(1))?, Duration::from_secs(10));

let link = "1 Gbps".parse::<ByteRate>()?;
assert_eq!(link.size_for(Duration::from_secs(2))?, ByteSize::mb(250));
assert_eq!(link.display().si_bits().to_string(), "1.0 Gbps");
```

Measurements round down to whole bytes per second. Transfer times round up to whole nanoseconds. Parsing requires an exact whole-byte rate. A zero measurement interval, a positive rate below one byte per second, and overflow each return an error.

Disable the default `std` feature to use this crate with `no_std` and `alloc`.

<!-- cargo-rdme end -->
