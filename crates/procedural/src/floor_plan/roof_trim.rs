//! A roof's trim and flashing, chosen (Paul 2026-12-25: "adjust the trim
//! and flashing ... changing the color and material to wood vinyl metal
//! etc"): one material and colour for the whole roof's trim, and any of
//! its parts set apart from that.
//!
//! The choices are one PlanRoof property, `Trim`: a list of the parts
//! that differ from how they're made by default, as `Part: Material r g
//! b` (sRGB) with a material file's path after it where one is drawn,
//! split by semicolons, as
//!
//! ```text
//! Trim: Plastic 1 1 1; Gutters: Metal 0.2 0.2 0.21
//! ```
//!
//! `Trim` (the whole roof) stands for the fascia, rakes, soffit, gutters
//! and flashing; the ridge caps keep the covering's own unless set apart.
//! A part left out is as the whole roof's, and with no whole roof choice
//! as it's always been made: painted in the plan's TrimColor, the soffit
//! in boards, the flashing in the roof's colour.

use axcenity_core::{Color3, Material};

use super::*;

/// The parts of a roof's trim a choice can be made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrimPart {
    /// The whole roof's trim: all the parts below but the ridge caps.
    Trim,
    /// The boards along the eaves (and round a flat roof's edge).
    Fascia,
    /// The boards up the gable ends.
    Rakes,
    /// Under the eaves: the soffit and the boards under each slab, the
    /// eave returns and open rafter tails.
    Soffit,
    /// Gutters, their hangers and caps, downspouts and their straps.
    Gutters,
    /// The sheet metal: valley and break flashing, the drip edge over the
    /// fascia, a flat roof's coping and round skylights' flashing.
    Flashing,
    /// The caps along the ridges and hips.
    RidgeCaps,
}

impl TrimPart {
    pub const ALL: [TrimPart; 7] = [
        TrimPart::Trim,
        TrimPart::Fascia,
        TrimPart::Rakes,
        TrimPart::Soffit,
        TrimPart::Gutters,
        TrimPart::Flashing,
        TrimPart::RidgeCaps,
    ];

    /// Its name in the `Trim` property.
    pub fn name(self) -> &'static str {
        match self {
            TrimPart::Trim => "Trim",
            TrimPart::Fascia => "Fascia",
            TrimPart::Rakes => "Rakes",
            TrimPart::Soffit => "Soffit",
            TrimPart::Gutters => "Gutters",
            TrimPart::Flashing => "Flashing",
            TrimPart::RidgeCaps => "RidgeCaps",
        }
    }

    fn of_name(name: &str) -> Option<TrimPart> {
        TrimPart::ALL.into_iter().find(|part| part.name() == name)
    }
}

/// How a part of the trim is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TrimLook {
    pub material: Material,
    /// sRGB; a material file is tinted by it.
    pub color: Color3,
    /// A material file drawn instead of `material`.
    pub variant: Option<String>,
}

impl TrimLook {
    pub fn look(&self) -> Look {
        part(self.material, self.color, 0.0).with_variant(self.variant.as_deref())
    }
}

/// A roof's trim choices (its `Trim` property).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RoofTrim {
    chosen: Vec<(TrimPart, TrimLook)>,
}

impl RoofTrim {
    /// The choices `text` lists. A part it can't read is left out.
    pub fn of(text: &str) -> RoofTrim {
        let mut trim = RoofTrim::default();
        for entry in text.split(';') {
            let Some((name, rest)) = entry.split_once(':') else {
                continue;
            };
            let Some(part) = TrimPart::of_name(name.trim()) else {
                continue;
            };
            let mut words = rest.split_whitespace();
            let Some(material) = words.next().and_then(Material::from_name) else {
                continue;
            };
            let numbers: Vec<f32> = words
                .by_ref()
                .take(3)
                .map(|word| word.parse().unwrap_or(f32::NAN))
                .collect();
            let [r, g, b] = numbers[..] else {
                continue;
            };
            if ![r, g, b].iter().all(|c| c.is_finite()) {
                continue;
            }
            let file = words.collect::<Vec<_>>().join(" ");
            trim.set(
                part,
                Some(TrimLook {
                    material,
                    color: Color3::new(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0)),
                    variant: (!file.is_empty()).then_some(file),
                }),
            );
        }
        trim
    }

    /// The `Trim` property's text for these choices.
    pub fn text(&self) -> String {
        let number = |c: f32| {
            let text = format!("{:.3}", c);
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        TrimPart::ALL
            .into_iter()
            .filter_map(|part| {
                let look = self.get(part)?;
                let mut entry = format!(
                    "{}: {} {} {} {}",
                    part.name(),
                    look.material.as_str(),
                    number(look.color.r),
                    number(look.color.g),
                    number(look.color.b),
                );
                if let Some(file) = &look.variant {
                    entry.push(' ');
                    entry.push_str(file);
                }
                Some(entry)
            })
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The choice made for `part` itself, if any.
    pub fn get(&self, part: TrimPart) -> Option<&TrimLook> {
        self.chosen
            .iter()
            .find(|(p, _)| *p == part)
            .map(|(_, look)| look)
    }

    /// Makes `look` the choice for `part`; `None` puts it back as the
    /// whole roof's (or for the whole roof, as it's made by default).
    pub fn set(&mut self, part: TrimPart, look: Option<TrimLook>) {
        self.chosen.retain(|(p, _)| *p != part);
        if let Some(look) = look {
            self.chosen.push((part, look));
        }
    }

    /// How `part` is drawn: its own choice, else the whole roof's (not
    /// for the ridge caps), else none (as it's made by default).
    pub fn chosen(&self, part: TrimPart) -> Option<&TrimLook> {
        self.get(part).or_else(|| match part {
            TrimPart::RidgeCaps | TrimPart::Trim => None,
            _ => self.get(TrimPart::Trim),
        })
    }
}

/// How `roof`'s `part` is drawn: as chosen, else `made` (how it's made
/// by default).
pub(super) fn dressed(roof: &Roof, part: TrimPart, made: Look) -> Look {
    roof.trim.chosen(part).map_or(made, TrimLook::look)
}

/// The painted trim boards' default look: satin paint in the plan's
/// TrimColor.
pub(super) fn painted(plan: &Plan) -> Look {
    part(Material::Plastic, plan.settings.trim_color, 0.0)
}

/// How `roof`'s fascia boards look.
pub(super) fn fascia_look(plan: &Plan, roof: &Roof) -> Look {
    dressed(roof, TrimPart::Fascia, painted(plan))
}

/// How `roof`'s rake boards look.
pub(super) fn rake_look(plan: &Plan, roof: &Roof) -> Look {
    dressed(roof, TrimPart::Rakes, painted(plan))
}

/// How `roof`'s gutters and downspouts look: painted aluminium (a satin
/// paint in the trim colour), not bare shiny metal.
pub(super) fn gutter_look(plan: &Plan, roof: &Roof) -> Look {
    dressed(roof, TrimPart::Gutters, painted(plan))
}

/// How `roof`'s soffit and the boards under its slabs look: painted
/// boards in the trim colour, the same over the whole underside.
pub(super) fn soffit_look(plan: &Plan, roof: &Roof) -> Look {
    dressed(roof, TrimPart::Soffit, super::roof_edges::soffit_look(plan))
}

/// How flashing looks (valleys, breaks, the drip edge, round skylights):
/// sheet metal painted the roof's colour, so a satin painted finish
/// (Plastic, as the gutters) rather than bare shiny Metal, which mirrors
/// the sky and reads as a bright blue strip on a dark roof. As dark as
/// the covering looks in that colour: its maps (and Plain's built-in
/// material) average about 0.6 of white, and shade it a little more, so
/// paint in the bare colour read as a pale band along a gambrel's knee.
///
/// Under a covering that isn't metal (clay or concrete tiles, slate,
/// shakes, shingles) it's grey as light as that, so it reads as metal on
/// a coloured covering, not as a strip of terracotta; on a metal covering
/// it's the same metal.
pub(super) fn flashing_look(roof: &Roof) -> Look {
    let shade = shaded(roof.color, COVERING_SHADE);
    let color = if roof.covering.acts_like() == Material::Metal {
        shade
    } else {
        let linear = |c: f32| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let light = 0.2126 * linear(shade.r) + 0.7152 * linear(shade.g) + 0.0722 * linear(shade.b);
        shaded(Color3::new(1.0, 1.0, 1.0), light)
    };
    dressed(
        roof,
        TrimPart::Flashing,
        part(Material::Plastic, color, 0.0),
    )
}

/// How much darker (linear) a covering's maps draw its colour.
const COVERING_SHADE: f32 = 0.55;

/// `color` (sRGB) `by` as bright in linear light.
fn shaded(color: Color3, by: f32) -> Color3 {
    let one = |c: f32| {
        let linear = if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        } * by;
        if linear <= 0.0031308 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    };
    Color3::new(one(color.r), one(color.g), one(color.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_choices_read_back_as_written() {
        let mut trim = RoofTrim::default();
        trim.set(
            TrimPart::Trim,
            Some(TrimLook {
                material: Material::Plastic,
                color: Color3::new(1.0, 1.0, 1.0),
                variant: None,
            }),
        );
        trim.set(
            TrimPart::Gutters,
            Some(TrimLook {
                material: Material::Metal,
                color: Color3::new(0.2, 0.25, 0.125),
                variant: Some(
                    "assets/materials/architecture/Matte black metal.material.json".into(),
                ),
            }),
        );
        let text = trim.text();
        assert_eq!(
            text,
            "Trim: Plastic 1 1 1; Gutters: Metal 0.2 0.25 0.125 \
             assets/materials/architecture/Matte black metal.material.json"
        );
        assert_eq!(RoofTrim::of(&text), trim);
        // A part with no choice of its own is the whole roof's; the
        // ridge caps keep the covering's.
        assert_eq!(trim.chosen(TrimPart::Fascia), trim.get(TrimPart::Trim));
        assert_eq!(trim.chosen(TrimPart::RidgeCaps), None);
        // Put back, it's the whole roof's again.
        trim.set(TrimPart::Gutters, None);
        assert_eq!(trim.chosen(TrimPart::Gutters), trim.get(TrimPart::Trim));
        // What can't be read is left out, not guessed.
        let read = RoofTrim::of("Fascia: Cheese 1 1 1; Rakes: Wood 1 x 1; Nope: Wood 1 1 1");
        assert_eq!(read, RoofTrim::default());
        assert_eq!(RoofTrim::of(""), RoofTrim::default());
    }
}
