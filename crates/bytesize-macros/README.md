# ByteSize Macros

Enable the `macros` feature on `bytesize` to parse string literals at compile time. The macro accepts the same sizes as `str::parse::<ByteSize>()` and reports invalid sizes as compile errors.

```toml
[dependencies]
bytesize = { version = "2", features = ["macros"] }
```

```rust
use bytesize::{ByteSize, bytesize};

const LIMIT: ByteSize = bytesize!("1.5 GiB");

assert_eq!(LIMIT, ByteSize::mib(1536));
```
