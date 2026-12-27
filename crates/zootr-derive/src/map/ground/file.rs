//! A ground as bytes: kept on disk, and drawn from by the app.

use anyhow::{Context, Result, ensure};
use ounce_romfs::Romfs;
use serde::{Deserialize, Serialize};
use zootr_game::known::MapName;
use zootr_game::per_dump::kept_bytes;
use zootr_game::world::Presence;

use super::{Clip, Ground, Kind, Mesh, Piece, Plans};
use crate::nav::sheets::Sheet;

/// What a kept ground's file starts with: all but its points and corners.
#[derive(Serialize, Deserialize)]
struct Head {
    room: f32,
    points: usize,
    triangles: usize,
    pieces: Vec<(String, Kind, bool, Gate, Option<u64>, usize)>,
    /// Each water's name, depth, gate, placement and triangles.
    waters: Vec<(String, f32, Gate, Option<u64>, usize)>,
    /// The part of the map its floors' plans are over, how wide they are, and
    /// how high all of them.
    plans: Option<([f32; 4], [usize; 2])>,
}

/// A presence: its flag, and whether it's read the other way round.
type Gate = Option<(String, bool)>;

const fn number(n: usize) -> usize {
    n * size_of::<f32>()
}

impl Ground {
    /// [`Self::of`], kept as `<name>.bin` until the dump or this build
    /// changes.
    pub fn kept(romfs: &Romfs, map: &MapName, clip: Option<&Clip>, name: &str) -> Result<Self> {
        let mut built = None;
        let bytes = kept_bytes(romfs, name, || {
            let ground = Self::of(romfs, map, clip)?;
            let bytes = ground.file()?;
            built = Some(ground);
            Ok(bytes)
        })?;
        built.map_or_else(|| Self::read(&bytes), Ok)
    }

    /// Its points (x, y, z), then each triangle's three corners in them,
    /// then each water's triangles, point by point: 32-bit, little end
    /// first. Then its floors' plans.
    pub fn body(&self) -> Vec<u8> {
        let waters = self.waters.iter().flat_map(|w| w.triangles.as_flattened());
        let floats = |p: &[f32; 3]| p.map(f32::to_le_bytes);
        let wet: usize = self.waters.iter().map(|w| w.triangles.len() * 9).sum();
        let mut out = Vec::with_capacity(number(
            self.mesh.points.len() * 3 + self.mesh.corners.len() * 3 + wet,
        ));
        for p in &self.mesh.points {
            out.extend_from_slice(floats(p).as_flattened());
        }
        for c in &self.mesh.corners {
            out.extend_from_slice(c.map(u32::to_le_bytes).as_flattened());
        }
        for p in waters {
            out.extend_from_slice(floats(p).as_flattened());
        }
        out.extend(self.plans.iter().flat_map(|p| &p.cells));
        out
    }

    /// Its file: how long the head is, the head, and the body.
    fn file(&self) -> Result<Vec<u8>> {
        let gate =
            |p: &Option<Presence>| -> Gate { p.as_ref().map(|p| (p.flag.clone(), p.negated)) };
        let head = serde_json::to_vec(&Head {
            room: self.room,
            points: self.mesh.points.len(),
            triangles: self.mesh.corners.len(),
            pieces: (self.mesh.pieces.iter())
                .map(|p| {
                    let gate = gate(&p.presence);
                    let len = p.triangles.len();
                    (p.name.clone(), p.kind, p.ridable, gate, p.placed, len)
                })
                .collect(),
            waters: (self.waters.iter())
                .map(|w| {
                    let gate = gate(&w.presence);
                    (w.name.clone(), w.deep, gate, w.placed, w.triangles.len())
                })
                .collect(),
            plans: self.plans.as_ref().map(|p| (p.frame, p.size)),
        })?;
        let mut out = (head.len() as u32).to_le_bytes().to_vec();
        out.extend(head);
        out.extend(self.body());
        Ok(out)
    }

    /// The ground a file holds.
    fn read(file: &[u8]) -> Result<Self> {
        let (len, rest) = file.split_first_chunk().context("no head")?;
        let (head, body) = (rest.split_at_checked(u32::from_le_bytes(*len) as usize))
            .context("the head is cut short")?;
        let head: Head = serde_json::from_slice(head)?;
        let wet: usize = head.waters.iter().map(|w| w.4).sum();
        let sizes = [head.points * 3, head.triangles * 3, wet * 9].map(number);
        let planned = head.plans.map_or(0, |(_, [w, h])| w * h);
        ensure!(
            body.len() == sizes.iter().sum::<usize>() + planned,
            "a ground cut short"
        );
        let (points, body) = body.split_at(sizes[0]);
        let (corners, body) = body.split_at(sizes[1]);
        let (waters, plans) = body.split_at(sizes[2]);
        let gate = |g: Gate| g.map(|(flag, negated)| Presence { flag, negated });
        let mut from = 0;
        let pieces = (head.pieces.into_iter())
            .map(|(name, kind, ridable, presence, placed, len)| {
                from += len;
                Piece {
                    name,
                    kind,
                    ridable,
                    presence: gate(presence),
                    placed,
                    triangles: from - len..from,
                }
            })
            .collect();
        let corners = threes(corners).map(|c| c.map(u32::from_le_bytes)).collect();
        let mut wet = threes(waters).map(|p| p.map(f32::from_le_bytes));
        let waters = (head.waters.into_iter())
            .map(|(name, deep, presence, placed, len)| Sheet {
                name,
                triangles: (0..len)
                    .map(|_| [(); 3].map(|()| wet.next().unwrap_or_default()))
                    .collect(),
                deep,
                presence: gate(presence),
                placed,
            })
            .collect();
        Ok(Self {
            mesh: Mesh::from_parts(
                threes(points).map(|p| p.map(f32::from_le_bytes)).collect(),
                corners,
                pieces,
            ),
            waters,
            plans: head.plans.map(|(frame, size)| Plans {
                frame,
                size,
                cells: plans.to_vec(),
            }),
            room: head.room,
        })
    }
}

/// `bytes` as threes of 32-bit numbers.
fn threes(bytes: &[u8]) -> impl Iterator<Item = [[u8; 4]; 3]> {
    let (numbers, _) = bytes.as_chunks::<4>();
    let (threes, _) = numbers.as_chunks::<3>();
    threes.iter().copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::ground::tests::{flag, ground, slab, water};

    #[test]
    fn a_ground_read_back_from_its_file_is_the_same() {
        let mut g = ground(
            vec![
                slab("bed", 100.0, None),
                slab("ice", 102.0, flag("FakeIce")),
            ],
            vec![water(101.0, None), water(103.0, flag("FakeHigh"))],
        );
        g.plans = Some(Plans {
            frame: [-1.5, 2.0, 1.0, 0.5],
            size: [2, 3],
            cells: vec![0, 255, 0, 0, 255, 0],
        });
        let file = g.file().unwrap();
        let back = Ground::read(&file).unwrap();
        assert_eq!(back.mesh.pieces, g.mesh.pieces);
        assert_eq!(back.waters, g.waters);
        assert_eq!(back.plans, g.plans);
        assert_eq!(back.floors(4.0, 3.0), g.floors(4.0, 3.0));
        assert_eq!(back.body(), g.body());
        assert!(Ground::read(&file[..file.len() - 4]).is_err(), "cut short");
    }
}
