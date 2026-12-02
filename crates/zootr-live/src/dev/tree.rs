//! A report as a JSON tree, built from the value itself: keys in sorted
//! order, and an `f32` as its own shortest digits (`3.1`, not
//! `3.0999999046325684`), as the tree of its printed text would read.

use serde::Serialize;
use serde::ser::{
    Error as _, SerializeMap, SerializeSeq, SerializeStruct, SerializeStructVariant,
    SerializeTuple, SerializeTupleStruct, SerializeTupleVariant, Serializer,
};
use serde_json::value::Serializer as Plain;
use serde_json::{Error, Map, Number, Value};

/// `report` as a tree.
pub fn tree<T: Serialize>(report: &T) -> Result<Value, Error> {
    report.serialize(Tree)
}

struct Tree;

/// A sequence, or a tuple: the items so far, and the variant it is the
/// content of.
struct Items(Vec<Value>, Option<&'static str>);

/// A map, or a struct: the entries so far, the key waiting for its value,
/// and the variant it is the content of.
struct Entries(Map<String, Value>, Option<String>, Option<&'static str>);

/// `content`, under `variant` when it is a variant's.
fn named(variant: Option<&'static str>, content: Value) -> Value {
    match variant {
        Some(name) => Value::Object(Map::from_iter([(name.to_owned(), content)])),
        None => content,
    }
}

macro_rules! plain {
    ($($method:ident($type:ty)),+ $(,)?) => {
        $(fn $method(self, v: $type) -> Result<Value, Error> {
            Plain.$method(v)
        })+
    };
}

impl Serializer for Tree {
    type Ok = Value;
    type Error = Error;
    type SerializeSeq = Items;
    type SerializeTuple = Items;
    type SerializeTupleStruct = Items;
    type SerializeTupleVariant = Items;
    type SerializeMap = Entries;
    type SerializeStruct = Entries;
    type SerializeStructVariant = Entries;

    plain!(
        serialize_bool(bool),
        serialize_i8(i8),
        serialize_i16(i16),
        serialize_i32(i32),
        serialize_i64(i64),
        serialize_i128(i128),
        serialize_u8(u8),
        serialize_u16(u16),
        serialize_u32(u32),
        serialize_u64(u64),
        serialize_u128(u128),
        serialize_f64(f64),
        serialize_char(char),
        serialize_str(&str),
        serialize_bytes(&[u8]),
    );

    fn serialize_f32(self, v: f32) -> Result<Value, Error> {
        let digits: f64 = v.to_string().parse().map_err(Error::custom)?;
        Ok(Number::from_f64(digits).map_or(Value::Null, Value::Number))
    }

    fn serialize_none(self) -> Result<Value, Error> {
        Plain.serialize_none()
    }

    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> Result<Value, Error> {
        v.serialize(self)
    }

    fn serialize_unit(self) -> Result<Value, Error> {
        Plain.serialize_unit()
    }

    fn serialize_unit_struct(self, name: &'static str) -> Result<Value, Error> {
        Plain.serialize_unit_struct(name)
    }

    fn serialize_unit_variant(
        self,
        name: &'static str,
        index: u32,
        variant: &'static str,
    ) -> Result<Value, Error> {
        Plain.serialize_unit_variant(name, index, variant)
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        v: &T,
    ) -> Result<Value, Error> {
        v.serialize(self)
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        v: &T,
    ) -> Result<Value, Error> {
        Ok(named(Some(variant), v.serialize(self)?))
    }

    fn serialize_seq(self, _: Option<usize>) -> Result<Items, Error> {
        Ok(Items(Vec::new(), None))
    }

    fn serialize_tuple(self, _: usize) -> Result<Items, Error> {
        self.serialize_seq(None)
    }

    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Items, Error> {
        self.serialize_seq(None)
    }

    fn serialize_tuple_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Items, Error> {
        Ok(Items(Vec::new(), Some(variant)))
    }

    fn serialize_map(self, _: Option<usize>) -> Result<Entries, Error> {
        Ok(Entries(Map::new(), None, None))
    }

    fn serialize_struct(self, _: &'static str, _: usize) -> Result<Entries, Error> {
        self.serialize_map(None)
    }

    fn serialize_struct_variant(
        self,
        _: &'static str,
        _: u32,
        variant: &'static str,
        _: usize,
    ) -> Result<Entries, Error> {
        Ok(Entries(Map::new(), None, Some(variant)))
    }
}

impl SerializeSeq for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), Error> {
        self.0.push(v.serialize(Tree)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        Ok(named(self.1, Value::Array(self.0)))
    }
}

impl SerializeTuple for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_element<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, v)
    }

    fn end(self) -> Result<Value, Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeTupleStruct for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, v)
    }

    fn end(self) -> Result<Value, Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeTupleVariant for Items {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), Error> {
        SerializeSeq::serialize_element(self, v)
    }

    fn end(self) -> Result<Value, Error> {
        SerializeSeq::end(self)
    }
}

impl SerializeMap for Entries {
    type Ok = Value;
    type Error = Error;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<(), Error> {
        self.1 = Some(match key.serialize(Plain)? {
            Value::String(text) => text,
            other => other.to_string(),
        });
        Ok(())
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<(), Error> {
        let key = self
            .1
            .take()
            .ok_or_else(|| Error::custom("a value with no key"))?;
        self.0.insert(key, v.serialize(Tree)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        Ok(named(self.2, Value::Object(self.0)))
    }
}

impl SerializeStruct for Entries {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        v: &T,
    ) -> Result<(), Error> {
        self.0.insert(key.to_owned(), v.serialize(Tree)?);
        Ok(())
    }

    fn end(self) -> Result<Value, Error> {
        SerializeMap::end(self)
    }
}

impl SerializeStructVariant for Entries {
    type Ok = Value;
    type Error = Error;

    fn serialize_field<T: ?Sized + Serialize>(
        &mut self,
        key: &'static str,
        v: &T,
    ) -> Result<(), Error> {
        SerializeStruct::serialize_field(self, key, v)
    }

    fn end(self) -> Result<Value, Error> {
        SerializeMap::end(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct Inner {
        zed: f32,
        none: Option<u8>,
    }

    #[derive(Serialize)]
    enum Kind {
        Unit,
        Newtype(f32),
        Pair(f32, u8),
        Fields { b: f32, a: bool },
    }

    #[derive(Serialize)]
    struct Report {
        secs: f32,
        wide: f64,
        #[serde(flatten)]
        inner: Inner,
        at: [f32; 3],
        kinds: Vec<Kind>,
        by: std::collections::BTreeMap<u8, Inner>,
    }

    #[test]
    fn a_tree_is_what_parsing_the_printed_text_gives() {
        let report = Report {
            secs: 3.1,
            wide: 0.1,
            inner: Inner {
                zed: 0.2,
                none: None,
            },
            at: [1.0, -2.5, 1e20],
            kinds: vec![
                Kind::Unit,
                Kind::Newtype(4.7),
                Kind::Pair(0.3, 2),
                Kind::Fields { b: 9.9, a: true },
            ],
            by: [(
                2,
                Inner {
                    zed: 1.1,
                    none: Some(1),
                },
            )]
            .into(),
        };
        let printed = serde_json::to_string(&report).unwrap();
        let parsed: Value = serde_json::from_str(&printed).unwrap();
        assert_eq!(tree(&report).unwrap().to_string(), parsed.to_string());
        assert!(
            printed.starts_with(r#"{"secs":3.1,"wide":0.1,"zed":0.2"#),
            "{printed}"
        );
        assert!(parsed.to_string().starts_with(r#"{"at":["#));
    }
}
