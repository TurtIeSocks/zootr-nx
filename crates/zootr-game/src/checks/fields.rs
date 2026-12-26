//! Hand-set placement fields (`--field HASH.PATH=VALUE`), written into a
//! map's placements.

use anyhow::{Context, Result, bail, ensure};
use ounce_formats::Byml;

use super::{SCALE, actors_mut, hash_of};

/// A hand-set placement field, `HASH.PATH=VALUE` or `HASH.PATH+=AMOUNT`.
#[derive(Debug, PartialEq)]
pub struct FieldEdit<'a> {
    /// The placement.
    pub hash: u64,
    /// The field path under it, like `Gyaml` or `Dynamic.Drop__DropActor`.
    pub path: Vec<&'a str>,
    pub value: &'a str,
    /// `+=`: raise the number there by `value` instead of setting it.
    pub raise: bool,
}

/// Parse a hand-set placement field.
pub fn parse_field(arg: &str) -> Result<FieldEdit<'_>> {
    let (left, value) = arg
        .split_once('=')
        .context("fields look like HASH.PATH=VALUE")?;
    let (left, raise) = match left.strip_suffix('+') {
        Some(left) => (left, true),
        None => (left, false),
    };
    let mut path = left.split('.');
    let hash = path.next().unwrap_or_default();
    let hash = hash
        .parse()
        .with_context(|| format!("{hash} isn't a placement hash"))?;
    let path: Vec<&str> = path.collect();
    ensure!(!path.is_empty(), "{arg} names no field after the hash");
    Ok(FieldEdit {
        hash,
        path,
        value,
        raise,
    })
}

/// Set each of `fields` on the actor it names, making any map on its path,
/// or a missing [`SCALE`] as none, `[1, 1, 1]`.
/// A number in an array goes by its index (`Translate.1` is the height).
/// A value keeps the kind of the one it replaces. Where there was none it's
/// a Bool when it reads as one, and text otherwise.
/// `HASH.PATH+=AMOUNT` raises a number already there instead. Returns the
/// hashes changed in this document.
pub fn set_fields(root: &mut Byml, fields: &[String]) -> Result<Vec<u64>> {
    let fields = fields
        .iter()
        .map(|f| parse_field(f))
        .collect::<Result<Vec<_>>>()?;
    let mut changed = Vec::new();
    for actor in actors_mut(root)? {
        let Some(hash) = hash_of(actor) else {
            continue;
        };
        for FieldEdit {
            path, value, raise, ..
        } in fields.iter().filter(|f| f.hash == hash)
        {
            if *raise {
                let by = value
                    .parse()
                    .with_context(|| format!("{value} isn't a number"))?;
                raised(actor, path, by).with_context(|| format!("{hash}.{}", path.join(".")))?;
                changed.push(hash);
                continue;
            }
            let (last, maps) = path.split_last().context("no field")?;
            let mut at = &mut *actor;
            for key in maps {
                at = match at {
                    Byml::Array(items) => {
                        item(items, key).with_context(|| format!("{hash}.{}", path.join(".")))?
                    }
                    map => (map.as_mut_map()?.entry((*key).into())).or_insert_with(|| match *key {
                        SCALE => Byml::Array(vec![1.0f32.into(); 3]),
                        _ => Byml::Map(Default::default()),
                    }),
                };
            }
            match at {
                Byml::Array(items) => {
                    let slot =
                        item(items, last).with_context(|| format!("{hash}.{}", path.join(".")))?;
                    *slot = like(slot, value)
                        .with_context(|| format!("{hash}.{}: {value}", path.join(".")))?;
                }
                map => {
                    let map = map.as_mut_map()?;
                    let value = match map.get(*last) {
                        Some(old) => like(old, value)
                            .with_context(|| format!("{hash}.{}: {value}", path.join(".")))?,
                        None => match value.parse() {
                            Ok(yes) => Byml::Bool(yes),
                            Err(_) => Byml::String((*value).into()),
                        },
                    };
                    map.insert((*last).into(), value);
                }
            }
            changed.push(hash);
        }
    }
    Ok(changed)
}

/// `value` as the kind `old` is, text when that's neither a number nor a
/// true or false.
fn like(old: &Byml, value: &str) -> Result<Byml> {
    Ok(match old {
        Byml::Bool(_) => Byml::Bool(value.parse()?),
        Byml::I32(_) => Byml::I32(value.parse()?),
        Byml::U32(_) => Byml::U32(value.parse()?),
        Byml::I64(_) => Byml::I64(value.parse()?),
        Byml::U64(_) => Byml::U64(value.parse()?),
        Byml::Float(_) => Byml::Float(value.parse()?),
        Byml::Double(_) => Byml::Double(value.parse()?),
        _ => Byml::String(value.into()),
    })
}

/// The item of a list that `key` numbers.
fn item<'a>(items: &'a mut [Byml], key: &str) -> Result<&'a mut Byml> {
    (items.get_mut(key.parse::<usize>()?)).with_context(|| format!("no {key}"))
}

/// Raise the number at `path` in `at` by `by`.
fn raised(mut at: &mut Byml, path: &[&str], by: f32) -> Result<()> {
    for key in path {
        at = match at {
            Byml::Array(items) => item(items, key)?,
            map => (map.as_mut_map()?.get_mut(*key)).with_context(|| format!("no {key}"))?,
        };
    }
    match at {
        Byml::Float(f) => *f += by,
        other => bail!("{other:?} isn't a float"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::checks::tests::gyamls;
    use crate::checks::{DROP_ACTOR, DYNAMIC, GYAML, TRANSLATE, str_field, vec3};
    use crate::known::{actor, field, item};

    #[test]
    fn set_fields_writes_top_level_and_nested_fields() {
        needs_names!();
        let mut root = Byml::from_iter([(
            "Actors",
            Byml::Array(vec![
                Byml::from_iter([
                    ("Hash", Byml::from(1u64)),
                    (GYAML, item::OBJ_HEART_PIECE.to_string().into()),
                ]),
                Byml::from_iter([
                    ("Hash", Byml::from(2u64)),
                    (GYAML, actor::ENEMY_SKULLTULA_GOLD.to_string().into()),
                ]),
            ]),
        )]);
        let fields = [
            format!("1.Gyaml={}", item::OBJ_SHIELD_HYLIAN),
            format!(
                "2.Dynamic.{}={}",
                field::DROP_DROP_ACTOR,
                item::OBJ_HEART_PIECE
            ),
        ];
        assert_eq!(set_fields(&mut root, &fields).unwrap(), [1, 2]);
        let raise = ["1.Translate.1+=0.25".to_owned()];
        assert!(set_fields(&mut root, &raise).is_err(), "1 has no Translate");
        actors_mut(&mut root).unwrap()[0]
            .as_mut_map()
            .unwrap()
            .insert(
                TRANSLATE.into(),
                Byml::Array(vec![1.0f32.into(), 2.0f32.into(), 3.0f32.into()]),
            );
        assert_eq!(set_fields(&mut root, &raise).unwrap(), [1]);
        assert_eq!(
            vec3(&actors_mut(&mut root).unwrap()[0], TRANSLATE),
            Some([1.0, 2.25, 3.0])
        );
        let put = ["1.Translate.0=-4.5".to_owned()];
        assert_eq!(set_fields(&mut root, &put).unwrap(), [1]);
        assert_eq!(
            vec3(&actors_mut(&mut root).unwrap()[0], TRANSLATE),
            Some([-4.5, 2.25, 3.0])
        );
        // A new true or false is a Bool.
        let river = format!("1.{DYNAMIC}.{}=true", field::IS_IN_ZORA_RIVER);
        assert_eq!(set_fields(&mut root, &[river]).unwrap(), [1]);
        let actor = actors_mut(&mut root).unwrap()[0].as_map().unwrap().clone();
        assert_eq!(
            actor[DYNAMIC].as_map().unwrap()[field::IS_IN_ZORA_RIVER.get()],
            Byml::Bool(true)
        );
        // A missing scale starts as none, [1, 1, 1].
        let shrink = ["1.Scale.1=0.5".to_owned()];
        assert_eq!(set_fields(&mut root, &shrink).unwrap(), [1]);
        assert_eq!(
            vec3(&actors_mut(&mut root).unwrap()[0], SCALE),
            Some([1.0, 0.5, 1.0])
        );
        assert_eq!(
            gyamls(&root),
            [item::OBJ_SHIELD_HYLIAN.actor(), actor::ENEMY_SKULLTULA_GOLD]
        );
        let dynamic = &actors_mut(&mut root).unwrap()[1].as_map().unwrap()[DYNAMIC];
        assert_eq!(
            str_field(dynamic, DROP_ACTOR),
            Some(item::OBJ_HEART_PIECE.get())
        );
    }

    /// The game reads a value by its kind: `"3"` where a 3 was is no number.
    #[test]
    fn a_value_keeps_the_kind_it_replaces() {
        let fake = Byml::from_iter([
            ("FakeCount", Byml::I32(1)),
            ("FakeId", Byml::U64(1)),
            ("FakeOn", Byml::Bool(false)),
            ("FakeRate", Byml::Float(1.0)),
            ("FakeWord", Byml::String("one".into())),
            (
                "FakeList",
                Byml::Array(vec![Byml::I32(1), Byml::Float(1.0)]),
            ),
        ]);
        let actor = Byml::from_iter([("Hash", Byml::from(1u64)), (DYNAMIC, fake)]);
        let mut root = Byml::from_iter([("Actors", Byml::Array(vec![actor]))]);
        let fields = [
            "FakeCount=-3",
            "FakeId=18446744073709551615",
            "FakeOn=true",
            "FakeRate=0.5",
            "FakeWord=2",
            "FakeList.0=4",
            "FakeList.1=4",
            "FakeNew=5",
        ]
        .map(|f| format!("1.{DYNAMIC}.{f}"));
        set_fields(&mut root, &fields).unwrap();
        let set = &actors_mut(&mut root).unwrap()[0].as_map().unwrap()[DYNAMIC];
        let is = |key: &str, want: Byml| assert_eq!(set.as_map().unwrap()[key], want, "{key}");
        is("FakeCount", Byml::I32(-3));
        is("FakeId", Byml::U64(u64::MAX));
        is("FakeOn", Byml::Bool(true));
        is("FakeRate", Byml::Float(0.5));
        is("FakeWord", Byml::String("2".into()));
        is(
            "FakeList",
            Byml::Array(vec![Byml::I32(4), Byml::Float(4.0)]),
        );
        // Nothing there to take the kind from.
        is("FakeNew", Byml::String("5".into()));

        let wrong = [format!("1.{DYNAMIC}.FakeCount=many")];
        let err = format!("{:#}", set_fields(&mut root, &wrong).unwrap_err());
        assert!(err.contains("FakeCount") && err.contains("many"), "{err}");
    }

    #[test]
    fn a_field_past_a_list_is_set() {
        let item = Byml::from_iter([("FakeCount", Byml::I32(1))]);
        let actor = Byml::from_iter([
            ("Hash", Byml::from(1u64)),
            ("FakeList", Byml::Array(vec![item])),
        ]);
        let mut root = Byml::from_iter([("Actors", Byml::Array(vec![actor]))]);
        let fields = ["1.FakeList.0.FakeCount=2".to_owned()];
        assert_eq!(set_fields(&mut root, &fields).unwrap(), [1]);
        let actor = actors_mut(&mut root).unwrap()[0].as_map().unwrap();
        let item = &actor["FakeList"].as_array().unwrap()[0];
        assert_eq!(item.as_map().unwrap()["FakeCount"], Byml::I32(2));
        let past = ["1.FakeList.1.FakeCount=2".to_owned()];
        let err = format!("{:#}", set_fields(&mut root, &past).unwrap_err());
        assert!(err.contains("FakeList") && err.contains("no 1"), "{err}");
    }

    #[test]
    fn field_needs_a_hash_and_a_path() {
        assert!(parse_field("Gyaml=X").is_err());
        assert!(parse_field("1=X").is_err());
        assert_eq!(
            parse_field("1.Dynamic.A=B").unwrap(),
            FieldEdit {
                hash: 1,
                path: vec![DYNAMIC, "A"],
                value: "B",
                raise: false,
            }
        );
    }
}
