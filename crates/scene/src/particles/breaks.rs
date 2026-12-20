//! What breaking throws up (Paul's showcase review, 2026-12-20: material
//! debris and dust): when a Fracture's piece comes loose (made loose when
//! its part shatters, or let go by a Progressive one), a puff of dust and a
//! spray of chips burst from it, by its part's `Material`. Brick and stone go up
//! in a cloud of their dust that hangs and drifts on the wind, with grit;
//! wood throws splinters and a little sawdust; glass and ice glinting
//! shards and no dust; metal a few sparks; anything else a little grey
//! dust. Chips take the piece's colour, dust mostly its material's.
//!
//! The pieces are the MeshParts whose `MeshId` names a piece of a
//! generated pieces file (`<file>.fracture.glb#PieceN`, `physics`
//! fracture.rs). Seen from the world on each device that draws, like
//! [`super::splashes`], so a client sees the dust of a wall the server
//! broke; cosmetic only.

use axcenity_core::{ClassName, InstanceId, Material, ParticleType, Value, World};
use axcenity_render::Sprite;
use axcenity_render::glam::Vec3;
use rustc_hash::FxHashMap;

use super::{Random, built_in, global_wind};

/// The attributes physics keeps on each piece (`physics` fracture.rs
/// `BROKE_FROM_MATERIAL`, `BROKE_FROM_COLOR`; scene doesn't depend on
/// physics).
const BROKE_FROM_MATERIAL: &str = "BrokeFromMaterial";
const BROKE_FROM_COLOR: &str = "BrokeFromColor";

/// The most grains out at once over every break, and from one piece.
pub(crate) const MOST_GRAINS: usize = 1500;
const MOST_A_PIECE: f32 = 24.0;

/// What a material throws up when it breaks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Debris {
    /// Puffs of dust for a piece of 1 cubic unit (more for bigger, fewer
    /// for smaller), and their colour.
    pub(crate) dust: f32,
    pub(crate) dust_color: [f32; 3],
    /// Chips for a piece of 1 cubic unit, how big against the piece's
    /// size, and how much they glow (sparks).
    pub(crate) chips: f32,
    pub(crate) chip_size: f32,
    pub(crate) glow: f32,
    /// Chips take the piece's colour, or are this colour (sparks).
    pub(crate) chip_color: Option<[f32; 3]>,
    /// How fast chips fly off (units a second), and how long they last.
    pub(crate) chip_speed: f32,
    pub(crate) chip_life: f32,
}

/// What `material` throws up when it breaks.
pub(crate) fn debris_of(material: Material) -> Debris {
    let stone = |dust_color| Debris {
        dust: 5.0,
        dust_color,
        chips: 6.0,
        chip_size: 0.12,
        glow: 0.0,
        chip_color: None,
        chip_speed: 9.0,
        chip_life: 1.4,
    };
    match material {
        Material::Brick => stone([0.66, 0.46, 0.36]),
        Material::Concrete | Material::Slate | Material::Granite => stone([0.68, 0.66, 0.62]),
        Material::Marble => stone([0.84, 0.82, 0.78]),
        Material::Sand => Debris {
            dust: 7.0,
            chips: 2.0,
            ..stone([0.8, 0.7, 0.54])
        },
        Material::Wood | Material::WoodPlanks => Debris {
            dust: 1.5,
            dust_color: [0.62, 0.52, 0.38],
            chips: 7.0,
            chip_size: 0.16,
            glow: 0.0,
            chip_color: None,
            chip_speed: 8.0,
            chip_life: 1.6,
        },
        Material::Glass | Material::Ice => Debris {
            dust: 0.0,
            dust_color: [0.9, 0.95, 1.0],
            chips: 10.0,
            chip_size: 0.08,
            glow: 0.25,
            chip_color: Some([0.86, 0.93, 1.0]),
            chip_speed: 10.0,
            chip_life: 1.2,
        },
        Material::Metal => Debris {
            dust: 0.5,
            dust_color: [0.5, 0.5, 0.52],
            chips: 4.0,
            chip_size: 0.06,
            glow: 3.0,
            chip_color: Some([1.0, 0.62, 0.25]),
            chip_speed: 14.0,
            chip_life: 0.5,
        },
        Material::Fabric | Material::Rubber => Debris {
            dust: 0.8,
            dust_color: [0.6, 0.6, 0.6],
            chips: 1.0,
            chip_size: 0.1,
            glow: 0.0,
            chip_color: None,
            chip_speed: 4.0,
            chip_life: 1.0,
        },
        _ => Debris {
            dust: 1.5,
            dust_color: [0.62, 0.62, 0.62],
            chips: 3.0,
            chip_size: 0.1,
            glow: 0.0,
            chip_color: None,
            chip_speed: 7.0,
            chip_life: 1.0,
        },
    }
}

/// A grain of dust or a chip.
#[derive(Clone, Copy, Debug)]
struct Grain {
    position: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    color: [f32; 3],
    glow: f32,
    /// Dust: swells, hangs and drifts; a chip flies and falls.
    dust: bool,
    turn: f32,
}

/// Every break's dust and chips, and the pieces being watched.
#[derive(Debug)]
pub(crate) struct BreakDust {
    on: bool,
    /// Each piece in the Workspace, and whether it was anchored when last
    /// seen. Read again when the Workspace's structure changes.
    pieces: FxHashMap<InstanceId, bool>,
    read_from: Option<(u64, u64)>,
    grains: Vec<Grain>,
    random: Random,
}

impl Default for BreakDust {
    fn default() -> Self {
        Self {
            on: true,
            pieces: FxHashMap::default(),
            read_from: None,
            grains: Vec::new(),
            random: Random(0x0B2E_A4D0_57C4_1F5B),
        }
    }
}

/// Dust's sizes are a share of a piece's, at least this (units).
const LEAST_PUFF: f32 = 0.5;

impl BreakDust {
    pub(crate) fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.clear();
        }
    }

    pub(crate) fn clear(&mut self) {
        self.grains.clear();
        self.pieces.clear();
        self.read_from = None;
    }

    pub(crate) fn count(&self) -> usize {
        self.grains.len()
    }

    /// Moves the grains on by `seconds`, and bursts dust and chips from
    /// each piece that came loose since the last update.
    pub(crate) fn update(&mut self, world: &World, seconds: f32) {
        if !self.on {
            return;
        }
        let wind = global_wind(world);
        let gravity = world
            .get(world.workspace())
            .and_then(|workspace| workspace.property("Gravity"))
            .and_then(Value::as_number)
            .map_or(196.2, |g| g as f32)
            * 0.15;
        self.grains.retain_mut(|grain| {
            grain.age += seconds;
            if grain.dust {
                grain.velocity *= (-2.0 * seconds).exp();
                grain.position += (grain.velocity + wind * 0.6) * seconds;
            } else {
                grain.velocity *= (-0.3 * seconds).exp();
                grain.velocity.y -= gravity * seconds;
                grain.position += grain.velocity * seconds;
            }
            grain.age < grain.life
        });
        let key = (
            world.identity(),
            world.structure_version_of(world.workspace()),
        );
        // The first look only learns what's there: pieces lying about when
        // a world opens broke long ago.
        let first = self.read_from.is_none();
        let listed = self.read_from != Some(key);
        if listed {
            self.read_from = Some(key);
            let now = pieces(world);
            self.pieces.retain(|id, _| now.contains(id));
            for id in now {
                if !self.pieces.contains_key(&id) {
                    // A new piece already loose broke just now; an anchored
                    // one is watched until it's let go.
                    let anchored = anchored(world, id);
                    if !anchored && !first {
                        self.burst(world, id);
                    }
                    self.pieces.insert(id, anchored);
                }
            }
        }
        if self.pieces.is_empty() {
            return;
        }
        let let_go: Vec<InstanceId> = self
            .pieces
            .iter()
            .filter(|&(&id, &was)| was && !anchored(world, id))
            .map(|(&id, _)| id)
            .collect();
        for id in let_go {
            self.pieces.insert(id, false);
            self.burst(world, id);
        }
    }

    /// Dust and chips from the piece `id`, as it flies.
    fn burst(&mut self, world: &World, id: InstanceId) {
        let Some(piece) = world.get(id) else {
            return;
        };
        let vector = |name| {
            piece
                .property(name)
                .and_then(Value::as_vector3)
                .map(|v| Vec3::new(v.x, v.y, v.z))
                .filter(|v| v.is_finite())
        };
        let (Some(at), Some(size)) = (vector("Position"), vector("Size")) else {
            return;
        };
        let velocity = vector("AssemblyLinearVelocity").unwrap_or(Vec3::ZERO);
        let size = size.abs();
        let volume = (size.x * size.y * size.z).max(1e-3);
        let across = volume.cbrt();
        // A piece keeps its part's Material and Color as attributes
        // (physics fracture.rs; a MeshPart has no Material).
        let material = piece
            .attribute(BROKE_FROM_MATERIAL)
            .and_then(Value::as_str)
            .and_then(Material::from_name)
            .unwrap_or(Material::Plastic);
        let color = piece
            .attribute(BROKE_FROM_COLOR)
            .and_then(Value::as_color3)
            .map_or([0.6; 3], |c| [c.r, c.g, c.b]);
        let look = debris_of(material);
        // Bigger pieces throw up more, though not in proportion (a share of
        // their faces), and every piece a little.
        let amount = volume.powf(2.0 / 3.0);
        let dust = (look.dust * amount).min(MOST_A_PIECE).round() as usize;
        let chips = (look.chips * amount).clamp(1.0, MOST_A_PIECE).round() as usize;
        let dust_color = [0, 1, 2].map(|i| look.dust_color[i] * 0.7 + color[i] * 0.3);
        let r = &mut self.random;
        let around =
            |r: &mut Random| Vec3::new(r.next() - 0.5, r.next() - 0.5, r.next() - 0.5) * size;
        for _ in 0..dust {
            if self.grains.len() >= MOST_GRAINS {
                return;
            }
            let spread = Vec3::new(r.next() - 0.5, r.next() * 0.6, r.next() - 0.5) * 4.0;
            self.grains.push(Grain {
                position: at + around(r),
                velocity: velocity * 0.25 + spread,
                age: 0.0,
                life: 2.2 + 1.6 * r.next(),
                size: (across * 0.8).max(LEAST_PUFF) * (0.7 + 0.6 * r.next()),
                color: dust_color,
                glow: 0.0,
                dust: true,
                turn: r.next() * 360.0,
            });
        }
        for _ in 0..chips {
            if self.grains.len() >= MOST_GRAINS {
                return;
            }
            let way = Vec3::new(r.next() - 0.5, r.next() * 0.8 + 0.2, r.next() - 0.5)
                .normalize_or(Vec3::Y);
            self.grains.push(Grain {
                position: at + around(r),
                velocity: velocity * 0.6 + way * look.chip_speed * (0.4 + 0.6 * r.next()),
                age: 0.0,
                life: look.chip_life * (0.6 + 0.8 * r.next()),
                size: (across * look.chip_size).clamp(0.03, 0.4) * (0.6 + 0.8 * r.next()),
                color: look.chip_color.unwrap_or(color),
                glow: look.glow,
                dust: false,
                turn: r.next() * 360.0,
            });
        }
    }

    /// The dust and chips to draw now.
    pub(crate) fn sprites(&self) -> impl Iterator<Item = Sprite> + '_ {
        let smoke = built_in(ParticleType::Smoke);
        let chip = built_in(ParticleType::Circle);
        self.grains.iter().map(move |g| {
            let t = (g.age / g.life).clamp(0.0, 1.0);
            let (size, opacity) = if g.dust {
                let swell = 1.0 + 2.5 * (1.0 - (1.0 - t).powi(2));
                let fade_in = (t / 0.08).min(1.0);
                (g.size * swell, 0.4 * fade_in * (1.0 - t).powf(1.5))
            } else {
                (g.size, 1.0 - t.powi(4))
            };
            Sprite {
                position: g.position,
                size,
                rotation_degrees: g.turn,
                color: g.color,
                opacity,
                brightness: 1.0,
                light_emission: g.glow * (1.0 - t),
                light_influence: if g.glow > 1.0 { 0.0 } else { 1.0 },
                texture: Some(if g.dust { smoke.clone() } else { chip.clone() }),
                frame: None,
            }
        })
    }
}

/// Whether a piece is anchored (a missing one counts as anchored, so it
/// throws nothing up as it goes).
fn anchored(world: &World, id: InstanceId) -> bool {
    world
        .get(id)
        .and_then(|piece| piece.property("Anchored"))
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Every Fracture piece in the Workspace: a MeshPart whose `MeshId` names
/// an object of a `.fracture.` pieces file.
fn pieces(world: &World) -> Vec<InstanceId> {
    world
        .all_below(world.workspace(), |class| class == ClassName::MeshPart)
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .and_then(|part| part.property("MeshId"))
                .and_then(Value::as_str)
                .is_some_and(|mesh| {
                    mesh.split_once('#')
                        .is_some_and(|(file, _)| file.to_ascii_lowercase().contains(".fracture."))
                })
        })
        .collect()
}
