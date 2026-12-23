//! u64s as strings: JavaScript numbers lose precision past 2^53.

use serde::{Deserialize, Deserializer, Serializer, de::Error};

pub fn serialize<S: Serializer>(n: &u64, s: S) -> Result<S::Ok, S::Error> {
    s.collect_str(n)
}

pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    String::deserialize(d)?.parse().map_err(D::Error::custom)
}

/// The same for one that may be missing.
pub mod maybe {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(n: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
        match n {
            Some(n) => s.collect_str(n),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
        (Option::<String>::deserialize(d)?)
            .map(|n| n.parse().map_err(D::Error::custom))
            .transpose()
    }
}

/// The same for a list of them.
pub mod many {
    use serde::ser::SerializeSeq;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(ns: &[u64], s: S) -> Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(ns.len()))?;
        ns.iter()
            .try_for_each(|n| seq.serialize_element(&n.to_string()))?;
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u64>, D::Error> {
        (Vec::<String>::deserialize(d)?.iter())
            .map(|n| n.parse().map_err(D::Error::custom))
            .collect()
    }
}
