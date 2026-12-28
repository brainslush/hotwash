//! A made-up map pack: one round island with a little of everything a map can show.
#![expect(
    clippy::cast_precision_loss,
    reason = "samples and counts are small numbers"
)]

use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::path::Path;

use arma_terrain_pack::{
    Building, BuildingKind, Checksum, Extender, FlatPart, Forest, Heights, Origin, PackError,
    Place, PlaceKind, Road, RoadClass, Rock, RockArea, Shape, SharedPart, Terrain, TerrainName,
    Wall, WallKind, Water, WaterKind,
};

/// What the made-up map is like.
#[derive(Debug, Clone)]
pub struct MapPlan {
    /// The terrain's name.
    pub name: String,
    /// Its version is this byte, 20 times.
    pub version: u8,
    /// Height samples a side.
    pub samples: u32,
    /// Metres between them.
    pub spacing_m: f32,
    /// How many buildings it has; the first stands where four pieces of 256 samples meet.
    pub buildings: u16,
    /// Parts it lacks.
    pub without: &'static [SharedPart],
}

impl MapPlan {
    /// 600 samples at 4 m with all parts.
    #[must_use]
    pub fn round(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            version: 1,
            samples: 600,
            spacing_m: 4.0,
            buildings: 20,
            without: &[],
        }
    }

    /// The height of a sample in metres: an island 60 m high with small waves on it, sea around.
    #[must_use]
    pub fn height(&self, col: u32, row: u32) -> f32 {
        let half = self.samples as f32 / 2.0;
        let (x, y) = (col as f32 - half, row as f32 - half);
        let from_middle = x.hypot(y) / (half * 0.8);
        60.0 * (from_middle * FRAC_PI_2).cos() + (x / 7.0).sin() * (y / 9.0).cos()
    }

    fn size_m(&self) -> f32 {
        self.samples as f32 * self.spacing_m
    }

    /// A place, from the middle of the island in parts of the map's side.
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [0.5 + x, 0.5 + y].map(|part| part * self.size_m())
    }
}

fn ring(middle: [f32; 2], radius: f32) -> Shape {
    let corner = |i: u8| {
        let (sin, cos) = (f32::from(i) / 8.0 * TAU).sin_cos();
        [middle[0] + cos * radius, middle[1] + sin * radius]
    };
    Shape::Area(vec![(0..8).map(corner).collect()])
}

fn rect([x, y]: [f32; 2], w: f32, h: f32) -> Shape {
    let (w, h) = (w / 2.0, h / 2.0);
    Shape::Area(vec![vec![
        [x - w, y - h],
        [x + w, y - h],
        [x + w, y + h],
        [x - w, y + h],
    ]])
}

const CELL_M: f32 = 32.0;

/// The forest: 5 x 5 cells with a hole round one corner, and two cells beside it in which only
/// opposite corners are dense, hanging together in the second.
fn forest(plan: &MapPlan) -> Vec<Forest> {
    let first = (plan.size_m() * 0.3 / CELL_M).floor();
    let cell = |i: u8, j: u8, corners| Forest {
        shape: rect(
            [
                (first + f32::from(i) + 0.5) * CELL_M,
                (first + f32::from(j) + 0.5) * CELL_M,
            ],
            CELL_M,
            CELL_M,
        ),
        corners,
    };
    let density = |i, j| if (i, j) == (2, 2) { 0.0 } else { 2.0 };
    let mut cells: Vec<Forest> = (0..25)
        .map(|k| (k % 5, k / 5))
        .map(|(i, j)| {
            let corners = [
                density(i, j),
                density(i + 1, j),
                density(i, j + 1),
                density(i + 1, j + 1),
            ];
            cell(i, j, corners)
        })
        .collect();
    cells.push(cell(8, 0, [1.5, 0.0, 0.0, 1.5]));
    cells.push(cell(8, 3, [2.5, 0.0, 0.0, 2.5]));
    cells
}

fn roads(plan: &MapPlan) -> [Road; 3] {
    let at = |x, y| plan.at(x, y);
    let road = |class, width_m, points: &[[f32; 2]]| Road {
        shape: Shape::Line(points.to_vec()),
        class,
        width_m,
    };
    [
        road(
            RoadClass::Main,
            8.0,
            &[at(-0.35, 0.0), at(0.0, 0.02), at(0.35, 0.0)],
        ),
        road(RoadClass::Track, 4.0, &[at(0.05, -0.3), at(0.05, 0.3)]),
        road(RoadClass::Path, 1.5, &[at(0.05, 0.1), at(0.2, 0.2)]),
    ]
}

fn places(plan: &MapPlan) -> [Place; 5] {
    let at = |x, y| plan.at(x, y);
    let place = |kind, name: &str, shape| Place {
        shape,
        kind,
        name: name.to_owned(),
        detail: String::new(),
        size: [0.0; 2],
        angle: 0.0,
    };
    [
        place(
            PlaceKind::Location,
            "Müllerhöhe",
            Shape::Point(at(0.0, 0.05)),
        ),
        place(PlaceKind::Location, "Застава", Shape::Point(at(-0.2, 0.1))),
        place(
            PlaceKind::Location,
            "<b>Hill</b>",
            Shape::Point(at(0.2, 0.1)),
        ),
        place(PlaceKind::Icon, "", Shape::Point(at(0.0, 0.0))),
        place(PlaceKind::Runway, "", rect(at(0.0, -0.25), 300.0, 30.0)),
    ]
}

/// Writes the map as a pack into the folder `packs`, in place of parts that are there.
///
/// # Errors
/// [`PackError`] for a name or size no terrain can have, or when it cannot be written.
pub fn write_map(packs: &Path, plan: &MapPlan) -> Result<Terrain, PackError> {
    let size = plan.size_m();
    let version = Checksum::new([plan.version; 20]);
    let terrain = Terrain::new(TerrainName::new(&plan.name)?, &plan.name, version, size)?;
    let mut to = Extender::open(packs, &terrain, BTreeMap::new(), "synth")?;

    let samples = (0..plan.samples).flat_map(|r| (0..plan.samples).map(move |c| (c, r)));
    let samples = samples.map(|(c, r)| plan.height(c, r)).collect();
    let heights = Heights::new(plan.samples, plan.samples, plan.spacing_m, samples)?;
    let key = SharedPart::Heights;
    if !plan.without.contains(&key) {
        to.add(&key.key(), "parquet", &Origin::default(), |f| {
            heights.write(f)
        })?;
    }

    let at = |x, y| plan.at(x, y);
    let crossing = 256.0 * plan.spacing_m;
    let buildings = (0..plan.buildings).map(|i| {
        let (col, row) = (f32::from(i % 5), f32::from(i / 5));
        Building {
            shape: rect([crossing + col * 30.0, crossing + row * 30.0], 12.0, 8.0),
            object: u32::from(i),
            height_m: 5.0,
            kind: BuildingKind::Residential,
            floors: 1,
            enterable: true,
        }
    });
    let wall = Wall {
        shape: Shape::Line(vec![at(0.1, -0.1), at(0.11, -0.1)]),
        object: 100,
        kind: WallKind::Wall,
        width_m: 0.4,
        military: false,
    };
    let rocks = [(1.0, 0.25), (6.0, 1.0), (20.0, 1.0)].map(|(long, cut_m)| Rock {
        shape: ring(at(-0.1, long / 100.0), long / 2.0),
        rocks: 1,
        cut_m,
        edges: vec![200; 8],
    });
    let large = rocks[1..].iter().map(|r| RockArea {
        shape: r.shape.clone(),
        rocks: r.rocks,
    });
    let pond = Water {
        shape: ring(at(0.15, -0.15), 40.0),
        kind: WaterKind::Pond,
    };
    add(&mut to, plan, SharedPart::Roads, &roads(plan))?;
    add(
        &mut to,
        plan,
        SharedPart::Buildings,
        &buildings.collect::<Vec<_>>(),
    )?;
    add(&mut to, plan, SharedPart::Forest, &forest(plan))?;
    add(&mut to, plan, SharedPart::Water, &[pond])?;
    add(&mut to, plan, SharedPart::Walls, &[wall])?;
    add(&mut to, plan, SharedPart::Rocks, &rocks)?;
    add(
        &mut to,
        plan,
        SharedPart::RockAreas,
        &large.collect::<Vec<_>>(),
    )?;
    add(&mut to, plan, SharedPart::Places, &places(plan))?;
    Ok(terrain)
}

fn add<T: FlatPart>(
    to: &mut Extender,
    plan: &MapPlan,
    part: SharedPart,
    rows: &[T],
) -> Result<(), PackError> {
    if plan.without.contains(&part) {
        return Ok(());
    }
    to.add(&part.key(), "parquet", &Origin::default(), |f| {
        T::write(rows, f)
    })
}
