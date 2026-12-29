//! Confirmed entries that name a spot on the floor (puzzle links spec):
//! how a room file writes them, and how its links split into room links
//! and spot links.

use anyhow::{Context, Result, bail, ensure};
use schemars::JsonSchema;
use serde::Deserialize;
use toml::Spanned;

use super::{Check, Ends, Entry, Flag, Knowledge, Link, MAIN, RoomFile, Spot, Via};
use crate::rules::Expr;
use crate::rules::data::{Lines, Origin, debug_but_origin, placed};
use crate::rules::files::always;
use crate::shape::{Heights, Rings, fits};

/// A room file as written, before its links split into room links and
/// spot links.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(in crate::rules) struct RawFile {
    room: Option<u32>,
    name: Option<String>,
    hot: Option<bool>,
    #[serde(rename = "hot-parts")]
    hot_parts: Option<Vec<super::Key>>,
    #[serde(default)]
    #[schemars(with = "Vec<RawLink>")]
    link: Vec<Spanned<RawLink>>,
    #[serde(default)]
    #[schemars(with = "Vec<Check>")]
    check: Vec<Spanned<Check>>,
    #[serde(default)]
    #[schemars(with = "Vec<Flag>")]
    flag: Vec<Spanned<Flag>>,
    #[serde(default)]
    #[schemars(with = "Vec<Knowledge>")]
    knowledge: Vec<Spanned<Knowledge>>,
    #[serde(default)]
    #[schemars(with = "Vec<Spot>")]
    exit: Vec<Spanned<Spot>>,
    #[serde(default)]
    #[schemars(with = "Vec<Spot>")]
    arrival: Vec<Spanned<Spot>>,
    #[serde(default)]
    #[schemars(with = "Vec<FloorClaim>")]
    floor: Vec<Spanned<FloorClaim>>,
    #[serde(default)]
    #[schemars(with = "Vec<Part>")]
    part: Vec<Spanned<Part>>,
    #[serde(default, rename = "part-name")]
    #[schemars(with = "Vec<PartName>")]
    part_name: Vec<Spanned<PartName>>,
    #[serde(default)]
    #[schemars(with = "Vec<Wall>")]
    wall: Vec<Spanned<Wall>>,
    #[serde(default)]
    #[schemars(with = "Vec<super::Bean>")]
    bean: Vec<Spanned<super::Bean>>,
    #[serde(default)]
    #[schemars(with = "Vec<super::Rupee>")]
    rupee: Vec<Spanned<super::Rupee>>,
    #[serde(default)]
    #[schemars(with = "Vec<super::Level>")]
    level: Vec<Spanned<super::Level>>,
    #[serde(default)]
    #[schemars(with = "Vec<super::Pushable>")]
    pushable: Vec<Spanned<super::Pushable>>,
    #[serde(default)]
    #[schemars(with = "Vec<super::Mapped>")]
    mapped: Vec<Spanned<super::Mapped>>,
    #[serde(default)]
    #[schemars(with = "Vec<Grotto>")]
    grotto: Vec<Spanned<Grotto>>,
}

placed!(
    Check,
    Flag,
    Knowledge,
    Spot,
    FloorClaim,
    Part,
    PartName,
    Wall,
    super::Bean,
    super::Rupee,
    super::Level,
    super::Pushable,
    super::Mapped,
    Grotto
);

/// One part of a room past its main one (room parts spec, parts by
/// hand): the floor Link walks both ways from `at`. A confirmed file
/// names it; derive writes it into the baseline.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub key: super::Key,
    pub at: Point,
    pub why: String,
    /// The hand region it stands for: a hand rule's `region` names it
    /// once its area is live.
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// A zone's outline on the map, drawn by hand: a ring round each
    /// stretch of it and each hole, by its corners on the ground, x and z
    /// in the map's own metres. Only the map reads it (hand-owned places
    /// spec, A4).
    #[serde(default)]
    pub outline: Rings,
    /// How high each of its outline's corners is, in m, ring by ring: at
    /// any spot in it the zone's floor is the one nearest what they give
    /// there. None for a zone drawn before it was kept (map in 3D spec, 5).
    #[serde(default)]
    pub heights: Heights,
    /// The floor its outline is drawn on, by its label (`B1`): given with
    /// `outline` or not at all.
    #[serde(default)]
    pub floor: Option<String>,
    /// The zone it is on the other age's map, which names this one back:
    /// the editor changes the two as one (`draw::ages`).
    #[serde(rename = "other-age")]
    pub other_age: Option<super::Key>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Part {
    key,
    at,
    why,
    region,
    evidence,
    outline,
    heights,
    floor,
    other_age
});

impl Part {
    /// An outline and its floor come together, each of the outline's rings
    /// with three corners at least, and a height for each corner or none.
    pub fn outlined(&self) -> Result<()> {
        ensure!(
            self.heights.is_empty() || fits(&self.outline, &self.heights),
            "part {}: `heights` has one for each corner of its `outline`",
            self.key
        );
        let closed = self.outline.iter().all(|ring| ring.len() >= 3);
        match (self.outline.is_empty(), &self.floor) {
            (true, None) => Ok(()),
            (false, Some(f)) if closed && !f.trim().is_empty() => Ok(()),
            (true, Some(_)) => bail!("part {}: a `floor` with no `outline`", self.key),
            (false, None) => bail!("part {}: an `outline` names its `floor`", self.key),
            _ => bail!(
                "part {}: an outline's ring has three corners at least, and its floor a label",
                self.key
            ),
        }
    }

    /// How high each of its outline's corners is: its own spot's height for
    /// all of them where none is kept.
    pub fn corner_heights(&self) -> Heights {
        match self.heights.is_empty() {
            true => (self.outline.iter())
                .map(|r| vec![self.at.0[1]; r.len()])
                .collect(),
            false => self.heights.clone(),
        }
    }
}

/// A part's name in words (map rooms layer spec): `part`'s, or with
/// `at`, the part whose spot that is, so the name stays on its floor when
/// a derive letters the parts afresh. Only yours: derive writes none.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartName {
    pub part: super::Key,
    #[serde(default)]
    pub at: Option<Point>,
    pub name: String,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(PartName { part, at, name });

/// How far under its mouth a part, check or stone lies to be in the
/// grotto, in m: every grotto lies 15 m or more down, and a sunken rim
/// beside a grave 1.5 m. Derive's parts and the map's tests share it.
pub const UNDER: f32 = 10.0;

/// A grotto under a hole in an area's map (grotto pins spec): the
/// entrance marker in its mouth, the parts under it (the one Link lands
/// in first), and the checks and named gossip stones in it, each stone by
/// its name's [`crate::known::hash`]. Derive writes it; a wrong one is a
/// derive fix.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Grotto {
    pub mouth: Point,
    pub parts: Vec<super::Key>,
    #[serde(default)]
    pub checks: Vec<u64>,
    #[serde(default)]
    pub stones: Vec<u64>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Grotto {
    mouth,
    parts,
    checks,
    stones
});

/// A link's `to` as written: a room, or text parsed after (a spot, a
/// part of this room, or a room and part), since an untagged enum drops
/// a variant's own error.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum To {
    Room(u32),
    Text(String),
}

/// Where a link starts or ends, parsed.
enum End {
    Spot(Point),
    /// A room (this one when `None`) and part.
    Part(Option<u32>, super::Key),
}

impl std::str::FromStr for End {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s.contains(',') {
            return Ok(End::Spot(s.parse()?));
        }
        let digits = s.trim_end_matches(|c: char| c.is_ascii_lowercase());
        let key = (s[digits.len()..].parse::<super::Key>()).with_context(|| {
            format!("`{s}` is no spot (x,y,z), part (b) or room and part (12b)")
        })?;
        let room = match digits {
            "" => None,
            n => Some(
                n.parse()
                    .with_context(|| format!("`{s}`: no room number"))?,
            ),
        };
        Ok(End::Part(room, key))
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RawLink {
    from: Option<String>,
    #[serde(rename = "from-at")]
    from_at: Option<Point>,
    to: To,
    #[serde(rename = "to-at")]
    to_at: Option<Point>,
    needs: String,
    via: Via,
    why: String,
    #[serde(default)]
    guess: bool,
    /// Switched off: logic reads it as `never`, its rule kept for when
    /// it's switched back on (hand-owned places spec, A3).
    #[serde(default)]
    off: bool,
    /// The other age's link between the same two zones is its own
    /// (`draw::ages`).
    #[serde(default, rename = "one-age")]
    one_age: bool,
    /// Where its arrow on the map starts and stops, x and z, once placed by
    /// hand (`draw::place`). Logic never reads it.
    ends: Option<Ends>,
    #[serde(default)]
    evidence: Vec<String>,
}

/// What a file says of its room itself, as plain keys at its top: only
/// a spots file has them (logic layout spec). Its name is its folder's.
#[derive(Debug, Default)]
pub(super) struct Top {
    pub room: Option<u32>,
    pub hot: Option<bool>,
    pub hot_parts: Option<Vec<super::Key>>,
}

impl RawFile {
    /// The tables it holds entries in.
    fn tables(&self) -> Vec<&'static str> {
        let held = [
            ("link", self.link.is_empty()),
            ("check", self.check.is_empty()),
            ("flag", self.flag.is_empty()),
            ("knowledge", self.knowledge.is_empty()),
            ("exit", self.exit.is_empty()),
            ("arrival", self.arrival.is_empty()),
            ("floor", self.floor.is_empty()),
            ("part", self.part.is_empty()),
            ("part-name", self.part_name.is_empty()),
            ("wall", self.wall.is_empty()),
            ("bean", self.bean.is_empty()),
            ("rupee", self.rupee.is_empty()),
            ("level", self.level.is_empty()),
            ("pushable", self.pushable.is_empty()),
            ("mapped", self.mapped.is_empty()),
            ("grotto", self.grotto.is_empty()),
        ];
        (held.into_iter())
            .filter(|(_, empty)| !empty)
            .map(|(table, _)| table)
            .collect()
    }
}

impl TryFrom<RawFile> for RoomFile {
    type Error = anyhow::Error;

    /// A whole room in one text, as a test or a report writes it. With no
    /// text to count lines in, every origin is blank.
    fn try_from(raw: RawFile) -> Result<Self> {
        let room = raw.room.context("a room file names its `room`")?;
        ensure!(raw.name.is_some(), "a room file names its room's `name`");
        Ok(RoomFile::from_raw(raw, room, &Lines::default())?.1)
    }
}

impl RoomFile {
    /// What the file at `path` holds of room `room`, each entry's origin
    /// set, and the keys at its top. `kind` is the file's kind: it holds
    /// that kind's tables alone, and only a spots file has top keys.
    pub(super) fn piece(path: &str, text: &str, room: u32, kind: &str) -> Result<(Top, Self)> {
        let raw: RawFile = toml::from_str(text)?;
        for table in raw.tables() {
            let home = super::tree::kind_of(table);
            ensure!(
                home == Some(kind),
                "[[{table}]] belongs in {}.toml, not {kind}",
                home.unwrap_or("no")
            );
        }
        ensure!(
            raw.name.is_none(),
            "a room's name is its folder's: no `name` at a file's top"
        );
        let top = raw.room.is_some() || raw.hot.is_some() || raw.hot_parts.is_some();
        ensure!(
            !top || kind == "spots",
            "a room's own keys (room, hot, hot-parts) go at the top of its spots"
        );
        RoomFile::from_raw(raw, room, &Lines::new(path, text))
    }

    /// The top of a spots file, before its room's number is known.
    pub(super) fn top(text: &str) -> Result<Top> {
        let raw: RawFile = toml::from_str(text)?;
        Ok(Top {
            room: raw.room,
            hot: raw.hot,
            hot_parts: raw.hot_parts,
        })
    }

    /// `other`'s entries after its own, table by table.
    pub(super) fn append(&mut self, other: RoomFile) {
        let RoomFile {
            room: _,
            name: _,
            hot: _,
            hot_parts: _,
            link,
            check,
            flag,
            knowledge,
            exit,
            arrival,
            spot_link,
            floor,
            part,
            part_name,
            wall,
            bean,
            rupee,
            level,
            pushable,
            mapped,
            grotto,
        } = other;
        self.link.extend(link);
        self.check.extend(check);
        self.flag.extend(flag);
        self.knowledge.extend(knowledge);
        self.exit.extend(exit);
        self.arrival.extend(arrival);
        self.spot_link.extend(spot_link);
        self.floor.extend(floor);
        self.part.extend(part);
        self.part_name.extend(part_name);
        self.wall.extend(wall);
        self.bean.extend(bean);
        self.rupee.extend(rupee);
        self.level.extend(level);
        self.pushable.extend(pushable);
        self.mapped.extend(mapped);
        self.grotto.extend(grotto);
    }

    fn from_raw(raw: RawFile, room: u32, lines: &Lines) -> Result<(Top, Self)> {
        let (mut link, mut spot_link) = (vec![], vec![]);
        for l in raw.link {
            let (l, origin) = lines.take(l);
            let RawLink {
                from,
                from_at,
                to,
                to_at,
                needs,
                via,
                why,
                guess,
                off,
                one_age,
                ends,
                evidence,
            } = l;
            let to = match to {
                To::Room(n) => End::Part(Some(n), MAIN),
                To::Text(s) => s.parse()?,
            };
            let from = match from {
                None => End::Part(None, MAIN),
                Some(s) => s.parse()?,
            };
            match (from, to) {
                (End::Part(None, from), End::Part(to, to_part)) => link.push(Link {
                    from,
                    to: to.unwrap_or(room),
                    to_part,
                    from_at,
                    to_at,
                    needs,
                    via,
                    why,
                    guess,
                    off,
                    one_age,
                    ends,
                    evidence,
                    expr: always(),
                    origin,
                }),
                (End::Part(Some(n), _), _) => {
                    bail!("a link's `from` is a part of its own room, not room {n}")
                }
                (End::Spot(..), End::Spot(..)) if off => {
                    bail!("a spot link isn't switched off: derive reads it, logic never does")
                }
                (End::Spot(from), End::Spot(to)) => spot_link.push(SpotLink {
                    from,
                    to,
                    needs,
                    via,
                    why,
                    guess,
                    evidence,
                    expr: always(),
                    origin,
                }),
                (End::Part(..), End::Spot(to)) => bail!("link to {to} names no `from` spot"),
                (End::Spot(from), End::Part(..)) => {
                    bail!("link from {from}: a spot link names a spot `to`")
                }
            }
        }
        let file = RoomFile {
            room,
            name: raw.name.unwrap_or_default(),
            hot: raw.hot.unwrap_or(false),
            hot_parts: raw.hot_parts.clone().unwrap_or_default(),
            link,
            check: lines.place(raw.check),
            flag: lines.place(raw.flag),
            knowledge: lines.place(raw.knowledge),
            exit: lines.place(raw.exit),
            arrival: lines.place(raw.arrival),
            spot_link,
            floor: lines.place(raw.floor),
            part: lines.place(raw.part),
            part_name: lines.place(raw.part_name),
            wall: lines.place(raw.wall),
            bean: lines.place(raw.bean),
            rupee: lines.place(raw.rupee),
            level: lines.place(raw.level),
            pushable: lines.place(raw.pushable),
            mapped: lines.place(raw.mapped),
            grotto: lines.place(raw.grotto),
        };
        let top = Top {
            room: raw.room,
            hot: raw.hot,
            hot_parts: raw.hot_parts,
        };
        Ok((top, file))
    }
}

/// A spot on the floor, written `"x,y,z"`: derive finds its face, room
/// and part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point(pub [f32; 3]);

impl std::str::FromStr for Point {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let xyz: Vec<f32> = (s.split(','))
            .map(|n| n.trim().parse::<f32>())
            .collect::<Result<_, _>>()
            .with_context(|| format!("spot `{s}` isn't x,y,z"))?;
        let [x, y, z] = xyz[..] else {
            bail!("spot `{s}` isn't x,y,z");
        };
        Ok(Point([x, y, z]))
    }
}

impl JsonSchema for Point {
    fn inline_schema() -> bool {
        true
    }
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Point".into()
    }
    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let n = r"\s*[-+]?(\d+\.?\d*|\.\d+)([eE][-+]?\d+)?\s*";
        schemars::json_schema!({ "type": "string", "pattern": format!("^{n},{n},{n}$") })
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

impl std::fmt::Display for Point {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [x, y, z] = self.0;
        write!(f, "{x},{y},{z}")
    }
}

/// A link between two spots, the first in this file's room.
#[derive(Clone)]
pub struct SpotLink {
    pub from: Point,
    pub to: Point,
    pub needs: String,
    pub via: Via,
    pub why: String,
    pub guess: bool,
    pub evidence: Vec<String>,
    pub expr: Expr,
    pub origin: Origin,
}

debug_but_origin!(SpotLink {
    from,
    to,
    needs,
    via,
    why,
    guess,
    evidence,
    expr
});

/// Floor walk-joined to `at` that no room had joins this file's room.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FloorClaim {
    pub at: Point,
    pub why: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(FloorClaim { at, why, evidence });

/// A wall the collision misses, from `from` to `to` (confirmed walls
/// spec): no walk or step crosses it.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Wall {
    pub from: Point,
    pub to: Point,
    /// How far it stands over `from` and `to`, in m.
    #[serde(default = "wall_tall")]
    pub tall: f32,
    pub why: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    #[serde(skip)]
    pub origin: Origin,
}

debug_but_origin!(Wall {
    from,
    to,
    tall,
    why,
    evidence
});

fn wall_tall() -> f32 {
    2.0
}

impl Entry for SpotLink {
    fn rule(&self) -> Option<(&str, &Expr)> {
        Some((&self.needs, &self.expr))
    }
    fn unproven(&mut self) -> Result<()> {
        self.guess = true;
        Ok(())
    }
    fn key(&self) -> String {
        format!("link from {} to {} by {:?}", self.from, self.to, self.via)
    }
    fn evidence(&self) -> &[String] {
        &self.evidence
    }
    fn origin(&self) -> &Origin {
        &self.origin
    }
}

/// A room's confirmed entries that name a spot. Derive reads them; logic
/// sees them only through the baseline derive writes.
#[derive(Clone, Debug, Default)]
pub struct Spots {
    pub link: Vec<SpotLink>,
    /// Flags with `at`.
    pub flag: Vec<Flag>,
    pub floor: Vec<FloorClaim>,
    /// The parts a confirmed file cuts its room into.
    pub part: Vec<Part>,
    pub wall: Vec<Wall>,
}
