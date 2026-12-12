//! Use [`bytesize!`] to parse a byte size at compile time.
//!
//! Enable the `macros` feature on `bytesize` to import the macro from that crate.
//! You can also import it directly from `bytesize_macros` as shown below.
//!
//! ```
//! use bytesize::ByteSize;
//! use bytesize_macros::bytesize;
//!
//! const LIMIT: ByteSize = bytesize!("1.5 GiB");
//!
//! assert_eq!(LIMIT, ByteSize::mib(1536));
//! ```

use proc_macro::TokenStream;

use quote::quote;
use syn::{Error, LitStr, parse_macro_input};

/// Parses one string literal as a `bytesize::ByteSize`.
///
/// This macro accepts the same sizes as `str::parse::<ByteSize>()`. It discards
/// fractional bytes and limits the result to [`u64::MAX`].
///
/// Invalid sizes cause a compile error.
///
/// ```compile_fail
/// use bytesize_macros::bytesize;
///
/// let _ = bytesize!("12 XB");
/// ```
///
/// The argument must be a string literal, even if the value is constant.
///
/// ```compile_fail
/// use bytesize_macros::bytesize;
///
/// const SIZE: &str = "1 GiB";
/// let _ = bytesize!(SIZE);
/// ```
#[proc_macro]
pub fn bytesize(input: TokenStream) -> TokenStream {
    let literal = parse_macro_input!(input as LitStr);

    if !literal.suffix().is_empty() {
        return Error::new(literal.span(), "unexpected suffix on string literal")
            .into_compile_error()
            .into();
    }

    match bytesize_parser::parse_bytes(&literal.value()) {
        Ok(bytes) => quote!(::bytesize::ByteSize::b(#bytes)),
        Err(err) => Error::new(literal.span(), err).into_compile_error(),
    }
    .into()
}
