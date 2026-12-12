use alloc::borrow::Cow;

use deser::{de::Slot, ser::Emit, Atom, Deserialize, Error, ErrorKind, Serialize, State};

use crate::ByteSize;

impl Serialize for ByteSize {
    fn serialize<'a>(value: &'a Self, state: &mut State) -> Result<Emit<'a>, Error> {
        u64::serialize(&value.0, state)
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

#[cfg(test)]
mod tests {
    use deser::{de::DeserializeDriver, ser::SerializeDriver, Atom, Error, Event};

    use crate::ByteSize;

    fn deserialize<'a>(input: impl Into<Event<'a>>) -> Result<ByteSize, Error> {
        let mut size = None;
        DeserializeDriver::new(&mut size).emit(input)?;
        Ok(size.unwrap())
    }

    #[test]
    fn round_trip_exact_byte_counts() {
        for bytes in [0, 1025, u64::MAX] {
            let size = ByteSize::b(bytes);
            let mut driver = SerializeDriver::new(&size);
            let (event, _, _) = driver.next().unwrap().unwrap();

            assert!(matches!(event, Event::Atom(Atom::U64(n)) if n == bytes));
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
