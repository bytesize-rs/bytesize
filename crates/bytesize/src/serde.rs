//! Helpers for serializing [`ByteSize`] fields with Serde.
//!
//! Available with the `serde` feature.

use core::fmt;

use serde_core::{Deserialize, Deserializer, Serialize, Serializer, de};

use crate::ByteSize;

/// Serializes the exact byte count without rounding.
///
/// Human-readable formats use a string such as `"1500 B"`. Binary formats use the
/// same `u64` as the default serializer. Both work with the usual [`ByteSize`]
/// deserializer.
///
/// ```
/// use bytesize::ByteSize;
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Serialize, Deserialize)]
/// struct Config {
///     #[serde(serialize_with = "bytesize::serde::serialize_as_bytes")]
///     limit: ByteSize,
/// }
///
/// let config = Config { limit: ByteSize::b(1500) };
/// let json = serde_json::to_string(&config).unwrap();
/// assert_eq!(json, r#"{"limit":"1500 B"}"#);
/// assert_eq!(serde_json::from_str::<Config>(&json).unwrap().limit, config.limit);
/// ```
pub fn serialize_as_bytes<S: Serializer>(
    size: &ByteSize,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    if serializer.is_human_readable() {
        serializer.collect_str(&format_args!("{} B", size.as_u64()))
    } else {
        size.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ByteSize {
    fn deserialize<D>(de: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct ByteSizeVisitor;

        impl de::Visitor<'_> for ByteSizeVisitor {
            type Value = ByteSize;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a non-negative integer or a byte size string")
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                if let Ok(val) = u64::try_from(value) {
                    Ok(ByteSize(val))
                } else {
                    Err(E::invalid_value(
                        de::Unexpected::Signed(value),
                        &"a non-negative integer",
                    ))
                }
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(ByteSize(value))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if let Ok(val) = crate::parse::parse_str(value) {
                    Ok(val)
                } else {
                    Err(E::invalid_value(
                        de::Unexpected::Str(value),
                        &r#"a byte size string such as "1 MiB""#,
                    ))
                }
            }
        }

        if de.is_human_readable() {
            de.deserialize_any(ByteSizeVisitor)
        } else {
            de.deserialize_u64(ByteSizeVisitor)
        }
    }
}

impl Serialize for ByteSize {
    fn serialize<S>(&self, ser: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if ser.is_human_readable() {
            ser.collect_str(self)
        } else {
            self.0.serialize(ser)
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString as _;

    use super::*;

    use serde::{Deserialize, Serialize};

    #[derive(Serialize, Deserialize)]
    struct Exact(#[serde(serialize_with = "crate::serde::serialize_as_bytes")] ByteSize);

    #[test]
    fn exact_json_byte_counts() {
        for bytes in [0, 1025, 1500, 1_048_575, u64::MAX] {
            let size = ByteSize::b(bytes);
            let json = serde_json::to_string(&Exact(size)).unwrap();

            assert_eq!(json, alloc::format!("\"{bytes} B\""));
            assert_eq!(serde_json::from_str::<ByteSize>(&json).unwrap(), size);
        }

        let rounded = serde_json::to_string(&ByteSize::b(1500)).unwrap();
        assert_eq!(rounded, "\"1.5 KiB\"");
        assert_eq!(
            serde_json::from_str::<Exact>(&rounded).unwrap().0,
            ByteSize::b(1536)
        );
    }

    #[test]
    fn exact_binary_byte_counts() {
        let size = ByteSize::b(u64::MAX);
        let mut expected = alloc::vec::Vec::new();
        let mut actual = alloc::vec::Vec::new();

        ciborium::into_writer(&size, &mut expected).unwrap();
        ciborium::into_writer(&Exact(size), &mut actual).unwrap();

        assert_eq!(actual, expected);
        assert_eq!(
            ciborium::from_reader::<ByteSize, _>(&actual[..]).unwrap(),
            size
        );
    }

    #[test]
    fn test_serde() {
        #[derive(Serialize, Deserialize)]
        struct S {
            x: ByteSize,
        }

        let s = serde_json::from_str::<S>(r#"{ "x": "5 B" }"#).unwrap();
        assert_eq!(s.x, ByteSize(5));

        let s = serde_json::from_str::<S>(r#"{ "x": 1048576 }"#).unwrap();
        assert_eq!(s.x, "1 MiB".parse::<ByteSize>().unwrap());

        let s = toml::from_str::<S>(r#"x = "2.5 MiB""#).unwrap();
        assert_eq!(s.x, "2.5 MiB".parse::<ByteSize>().unwrap());

        // i64 MAX
        let s = toml::from_str::<S>(r#"x = "9223372036854775807""#).unwrap();
        assert_eq!(s.x, "9223372036854775807".parse::<ByteSize>().unwrap());
    }

    #[test]
    fn invalid_values_describe_expected_byte_sizes() {
        for (input, expected) in [
            ("-1", "expected a non-negative integer"),
            (r#""bad""#, r#"expected a byte size string such as "1 MiB""#),
            (
                "true",
                "expected a non-negative integer or a byte size string",
            ),
        ] {
            let error = serde_json::from_str::<ByteSize>(input).unwrap_err();

            assert!(
                error.to_string().contains(expected),
                "Unexpected error for {input}: {error}"
            );
        }
    }

    #[test]
    fn test_serde_json() {
        let json = serde_json::to_string(&ByteSize::mib(1)).unwrap();
        assert_eq!(json, "\"1.0 MiB\"");

        let deserialized = serde_json::from_str::<ByteSize>(&json).unwrap();
        assert_eq!(deserialized.0, 1048576);
    }
}
