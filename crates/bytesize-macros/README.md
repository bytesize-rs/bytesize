# ByteSize Macros

Add `bytesize-macros` alongside `bytesize` to parse string literals at compile time. The macro uses the same parser as `str::parse::<ByteSize>()` and reports invalid sizes as compile errors.

```rust
use bytesize::ByteSize;
use bytesize_macros::bytesize;

const LIMIT: ByteSize = bytesize!("1.5 GiB");

assert_eq!(LIMIT, ByteSize::mib(1536));
```
