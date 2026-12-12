//! Serialization helpers for [`ByteSize`] fields with the `deser-0_10` feature.
//!
//! Deser 0.10 does not distinguish between human-readable and binary formats. By default,
//! [`ByteSize`] uses its display string in all formats. This can round the byte count. For example,
//! 1500 bytes becomes `"1.5 KiB"`, which parses as 1536 bytes.

use alloc::borrow::Cow;

use deser::{
    Atom, Deserialize, Error, ErrorKind, Serialize, State, adapters::DisplayFromStr, de::Slot,
    ser::Emit,
};

use crate::ByteSize;

impl Serialize for ByteSize {
    fn serialize<'a>(value: &'a Self, state: &mut State) -> Result<Emit<'a>, Error> {
        DisplayFromStr::serialize(value, state)
    }
}

impl<'de> Deserialize<'de> for ByteSize {
    fn deserialize_atom(
        slot: &mut Slot<Self>,
        atom: Atom<'_>,
        state: &mut State,
    ) -> Result<(), Error> {
        if let Some(text) = atom.as_str() {
            let size = text
                .parse()
                .map_err(|err| Error::new(ErrorKind::InvalidValue, err))?;

            slot.set(size);
        } else {
            let mut bytes = None;
            u64::deserialize_atom(Slot::wrap(&mut bytes), atom, state)?;
            **slot = bytes.map(Self);
        }

        Ok(())
    }

    fn expecting() -> Cow<'static, str> {
        "a non-negative integer or a byte size string".into()
    }
}

/// Serializes the exact byte count as a string such as `"1500 B"`.
///
/// Apply `#[deser(serialize_as = ExactBytes)]` to a [`ByteSize`] field to preserve its value when
/// you serialize and deserialize it.
///
/// # Example
///
/// Enable `deser-0_10` on `bytesize` and `derive` on `deser` 0.10. This example also uses
/// `deser-json` 0.10.
///
/// ```ignore
/// use bytesize::{ByteSize, deser::ExactBytes};
/// use deser::{Deserialize, Serialize};
///
/// #[derive(Serialize, Deserialize)]
/// struct Config {
///     #[deser(serialize_as = ExactBytes)]
///     limit: ByteSize,
/// }
///
/// fn main() {
///     let limit = ByteSize::b(1500);
///
///     // The default display string rounds the byte count.
///     let rounded = deser_json::to_string(&limit).unwrap();
///     assert_eq!(rounded, r#""1.5 KiB""#);
///     let parsed = deser_json::from_str::<ByteSize>(&rounded).unwrap();
///     assert_eq!(parsed, ByteSize::b(1536));
///
///     // ExactBytes preserves the original count with the usual deserializer.
///     let json = deser_json::to_string(&Config { limit }).unwrap();
///     assert_eq!(json, r#"{"limit":"1500 B"}"#);
///
///     let config = deser_json::from_str::<Config>(&json).unwrap();
///     assert_eq!(config.limit, limit);
/// }
/// ```
pub struct ExactBytes;

impl Serialize<ByteSize> for ExactBytes {
    fn serialize<'a>(value: &'a ByteSize, _state: &mut State) -> Result<Emit<'a>, Error> {
        Ok(alloc::format!("{} B", value.as_u64()).into())
    }
}

#[cfg(test)]
mod tests {
    use deser::{
        Error, Event,
        de::DeserializeDriver,
        ser::{SerializeDriver, SerializeRef},
    };

    use super::ExactBytes;
    use crate::ByteSize;

    fn deserialize<'a>(input: impl Into<Event<'a>>) -> Result<ByteSize, Error> {
        let mut size = None;
        DeserializeDriver::new(&mut size).emit(input)?;
        Ok(size.unwrap())
    }

    #[test]
    fn serializes_as_display_string() {
        let size = ByteSize::b(1500);
        let mut driver = SerializeDriver::new(&size);
        let (event, _, _) = driver.next().unwrap().unwrap();

        assert_eq!(event, Event::from("1.5 KiB"));
        assert_eq!(deserialize(event).unwrap(), ByteSize::b(1536));
    }

    #[test]
    fn round_trip_exact_byte_counts() {
        for bytes in [0, 1025, 1500, 1_048_575, u64::MAX] {
            let size = ByteSize::b(bytes);
            let value = SerializeRef::serialize_as::<ExactBytes, _>(&size);
            let mut driver = SerializeDriver::from_ref(value);
            let (event, _, _) = driver.next().unwrap().unwrap();

            assert_eq!(event, Event::from(alloc::format!("{bytes} B")));
            assert_eq!(deserialize(event).unwrap(), size);
        }
    }

    #[test]
    fn accepts_integer_counts_and_size_strings() {
        assert_eq!(deserialize(42_i64).unwrap(), ByteSize::b(42));
        assert_eq!(deserialize(42_u128).unwrap(), ByteSize::b(42));
        assert_eq!(deserialize("1.5 MiB").unwrap(), ByteSize::kib(1536));
        assert_eq!(deserialize("2.01 KB").unwrap(), ByteSize::b(2010));
    }

    #[test]
    fn rejects_invalid_sizes() {
        assert!(deserialize(-1_i64).is_err());
        assert!(deserialize(u128::from(u64::MAX) + 1).is_err());
        assert!(deserialize("12 unknown").is_err());
        assert!(deserialize(1.5).is_err());
    }
}
