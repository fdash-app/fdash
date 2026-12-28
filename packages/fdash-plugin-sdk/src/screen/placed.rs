//! Reads JSON as serde_json does and says which place it is in, for the states that look for their beginning there.
use serde::de::value::StringDeserializer;
use serde::de::{
    DeserializeSeed, Deserializer, Error as _, IntoDeserializer, MapAccess, SeqAccess, Visitor,
};
use serde::forward_to_deserialize_any;
use serde_json::{Error, Value};

use super::kept_json::read_at;

/// A value with the marks of the beginning that stand in its place. A state inside an enum finds none.
pub(crate) struct Placed<'m> {
    value: Value,
    marks: Option<&'m Value>,
}

impl<'m> Placed<'m> {
    pub fn new(value: Value, marks: Option<&'m Value>) -> Self {
        Self { value, marks }
    }
}

impl<'de> Deserializer<'de> for Placed<'_> {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.value {
            Value::Object(all) => {
                let mut fields = Fields {
                    rest: all.into_iter(),
                    marks: self.marks,
                    next: None,
                };
                visitor.visit_map(&mut fields)
            }
            Value::Array(all) => {
                let mut items = Items {
                    rest: all.into_iter(),
                    marks: self.marks,
                    at: 0,
                };
                let read = visitor.visit_seq(&mut items)?;
                match items.rest.len() {
                    0 => Ok(read),
                    _ => Err(Error::custom("too many items")),
                }
            }
            other => other.deserialize_any(visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        match self.value {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        self.value.deserialize_enum(name, variants, visitor)
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple tuple_struct map
        struct identifier ignored_any
    }
}

struct Fields<'m> {
    rest: serde_json::map::IntoIter,
    marks: Option<&'m Value>,
    /// The value whose name was read, with its marks.
    next: Option<Placed<'m>>,
}

impl<'de> MapAccess<'de> for Fields<'_> {
    type Error = Error;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Error> {
        let Some((name, value)) = self.rest.next() else {
            return Ok(None);
        };
        let marks = self.marks.and_then(|marks| marks.get(&name));
        self.next = Some(Placed { value, marks });
        seed.deserialize(Name(name)).map(Some)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, Error> {
        let Some(next) = self.next.take() else {
            return Err(Error::custom("a value without a name"));
        };
        read_at(next.marks, || seed.deserialize(next))
    }
}

struct Items<'m> {
    rest: std::vec::IntoIter<Value>,
    marks: Option<&'m Value>,
    at: usize,
}

impl<'de> SeqAccess<'de> for Items<'_> {
    type Error = Error;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Error> {
        let Some(value) = self.rest.next() else {
            return Ok(None);
        };
        let marks = self.marks.and_then(|marks| marks.get(self.at));
        self.at += 1;
        read_at(marks, || seed.deserialize(Placed { value, marks })).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.rest.len())
    }
}

/// The name of a field, or the key of a map, which may be a number.
struct Name(String);

/// A key that is a number stands in JSON as text.
macro_rules! numbers {
    ($($read:ident $visit:ident $type:ty;)+) => {$(
        fn $read<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
            match self.0.parse::<$type>() {
                Ok(number) => visitor.$visit(number),
                Err(_) => visitor.visit_string(self.0),
            }
        }
    )+};
}

impl<'de> Deserializer<'de> for Name {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_string(self.0)
    }

    numbers! {
        deserialize_bool visit_bool bool;
        deserialize_i8 visit_i64 i64;
        deserialize_i16 visit_i64 i64;
        deserialize_i32 visit_i64 i64;
        deserialize_i64 visit_i64 i64;
        deserialize_u8 visit_u64 u64;
        deserialize_u16 visit_u64 u64;
        deserialize_u32 visit_u64 u64;
        deserialize_u64 visit_u64 u64;
        deserialize_i128 visit_i128 i128;
        deserialize_u128 visit_u128 u128;
        deserialize_f32 visit_f32 f32;
        deserialize_f64 visit_f64 f64;
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        visitor: V,
    ) -> Result<V::Value, Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        name: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Error> {
        let name_of_variant: StringDeserializer<Error> = self.0.into_deserializer();
        name_of_variant.deserialize_enum(name, variants, visitor)
    }

    forward_to_deserialize_any! {
        char str string bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::marker::PhantomData;

    use serde::Deserialize;
    use serde::de::DeserializeOwned;
    use serde_json::json;

    use super::*;

    fn read<T: DeserializeOwned>(value: Value) -> T {
        T::deserialize(Placed::new(value, None)).unwrap()
    }

    #[test]
    fn keys_of_a_map_may_be_numbers_of_any_kind() {
        let large = json!({ u128::MAX.to_string(): 1 });
        assert_eq!(read::<BTreeMap<u128, u8>>(large), [(u128::MAX, 1)].into());
        let small = json!({ i128::MIN.to_string(): 1 });
        assert_eq!(read::<BTreeMap<i128, u8>>(small), [(i128::MIN, 1)].into());
        let short = json!({ "-3": 1 });
        assert_eq!(read::<BTreeMap<i8, u8>>(short), [(-3, 1)].into());
        assert_eq!(read::<Key<f64>>(json!({ "0.5": 1 })).0.to_string(), "0.5");
        assert_eq!(read::<Key<f32>>(json!({ "0.1": 1 })).0.to_string(), "0.1");
    }

    /// The key of an object with one: numbers with a point have no order, so no map takes them.
    struct Key<T>(T);

    struct First<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for First<T> {
        type Value = Key<T>;

        fn expecting(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            to.write_str("an object")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Key<T>, M::Error> {
            let (key, _) = map.next_entry::<T, u8>()?.unwrap();
            Ok(Key(key))
        }
    }

    impl<'de, T: Deserialize<'de>> Deserialize<'de> for Key<T> {
        fn deserialize<From: Deserializer<'de>>(from: From) -> Result<Self, From::Error> {
            from.deserialize_map(First(PhantomData))
        }
    }
}
