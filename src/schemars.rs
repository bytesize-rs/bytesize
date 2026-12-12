use alloc::borrow::Cow;

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};

use crate::ByteSize;

impl JsonSchema for ByteSize {
    fn schema_name() -> Cow<'static, str> {
        "ByteSize".into()
    }

    fn schema_id() -> Cow<'static, str> {
        "bytesize::ByteSize".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        if generator.contract().is_serialize() {
            return json_schema!({
                "type": "string",
                "examples": ["512 B", "1.5 MiB"]
            });
        }

        json_schema!({
            "description": "A byte count or a size with an optional SI or IEC unit.",
            "anyOf": [
                { "type": "integer", "minimum": 0, "maximum": u64::MAX },
                { "type": "string" }
            ],
            "examples": [512, "2 GB", "1.5 MiB"]
        })
    }
}

#[cfg(test)]
mod tests {
    use schemars::{generate::SchemaSettings, schema_for};

    use crate::ByteSize;

    #[test]
    fn input_accepts_sizes_and_byte_counts() {
        let schema = schema_for!(ByteSize);
        let variants = schema.as_value()["anyOf"].as_array().unwrap();

        assert!(variants.iter().any(|schema| schema["type"] == "string"));

        let bytes = variants
            .iter()
            .find(|schema| schema["type"] == "integer")
            .unwrap();
        assert_eq!(bytes["minimum"], 0);
        assert_eq!(bytes["maximum"], u64::MAX);
    }

    #[test]
    fn output_is_a_string() {
        let schema = SchemaSettings::default()
            .for_serialize()
            .into_generator()
            .into_root_schema_for::<ByteSize>();

        assert_eq!(schema.as_value()["type"], "string");
    }
}
