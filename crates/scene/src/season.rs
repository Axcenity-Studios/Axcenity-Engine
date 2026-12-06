//! The time of year (seasons S1): Lighting's first `Season` as the draw
//! list's [`Season`], which turns and drops deciduous leaves, dries low
//! plants and grass, and freshens spring's leaves (`docs/rendering/seasons.md`).
//! Without a Season nothing changes.
//!
//! The year runs Spring, Summer, Autumn, Winter, each from its `Progress` 0
//! to 1, through [`YEAR`]'s points; summer's middle is all 0, as a world
//! without a Season looks. Lying snow taking it toward winter
//! (`FollowsWeather`) is the renderer's, from the eased weather
//! (`Season::uniform`).

use axcenity_core::{ClassName, Instance, Value, World};
use axcenity_render::Season;

/// Points through the year, each at its place (0 spring's start, 1
/// summer's, 2 autumn's, 3 winter's; the year wraps at 4) with how far
/// deciduous leaves have turned, the share fallen, how dry low plants are
/// and how fresh leaves are. Between points the values ease along a
/// straight line.
const YEAR: [(f32, [f32; 4]); 11] = [
    // Early spring: a few buds and last year's leaves on bare twigs.
    (0.0, [0.3, 0.85, 0.5, 0.8]),
    // Leaves coming in, light and yellow-green.
    (0.4, [0.0, 0.35, 0.25, 1.0]),
    (1.0, [0.0, 0.0, 0.05, 0.35]),
    // High summer: as without a Season.
    (1.4, [0.0; 4]),
    (1.6, [0.0; 4]),
    // Late summer: the first clusters turn, the grass browns.
    (2.0, [0.12, 0.0, 0.3, 0.0]),
    // Autumn's colours, falling.
    (2.5, [0.75, 0.2, 0.5, 0.0]),
    (3.0, [1.0, 0.7, 0.65, 0.0]),
    // Winter: bare, but for a few brown leaves that hang on.
    (3.4, [1.0, 0.95, 0.75, 0.0]),
    (3.75, [1.0, 0.95, 0.75, 0.0]),
    (4.0, [0.3, 0.85, 0.5, 0.8]),
];

/// The world's time of year: Lighting's first Season, or high summer
/// (which changes nothing) without one.
pub(crate) fn season_of(world: &World) -> Season {
    world
        .get(world.lighting())
        .and_then(|lighting| {
            lighting
                .children()
                .iter()
                .filter_map(|&id| world.get(id))
                .find(|child| child.class() == ClassName::Season)
        })
        .map_or_else(Season::default, read)
}

/// A Season Instance's look.
fn read(season: &Instance) -> Season {
    let number = |name, default: f64| match season.property(name) {
        Some(Value::Number(value)) if value.is_finite() => value.clamp(0.0, 1.0) as f32,
        _ => default as f32,
    };
    let start = match season.property("Season") {
        Some(Value::EnumItem(item)) => match item.item.as_str() {
            "Spring" => 0.0,
            "Autumn" => 2.0,
            "Winter" => 3.0,
            _ => 1.0,
        },
        _ => 1.0,
    };
    let strength = number("Strength", 1.0);
    let flag = |name| {
        season
            .property(name)
            .and_then(Value::as_bool)
            .unwrap_or(true)
    };
    // The calendar's look, or the leaves' own values (a Climate's).
    let look = if flag("FollowsCalendar") {
        at(start + number("Progress", 0.5))
    } else {
        [
            number("LeafColor", 0.0),
            number("LeafFall", 0.0),
            number("Dryness", 0.0),
            number("Freshness", 0.0),
        ]
    };
    let [turned, bare, dry, fresh] = look.map(|v| v * strength);
    Season {
        turned,
        bare,
        dry,
        fresh,
        follows_snow: if flag("FollowsWeather") {
            strength
        } else {
            0.0
        },
        litter: number("LeafLitter", 0.0) * strength,
        litter_fresh: number("LitterFreshness", 0.0),
    }
}

/// The year's values at `t` (0 to 4).
fn at(t: f32) -> [f32; 4] {
    let t = t.rem_euclid(4.0);
    for pair in YEAR.windows(2) {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        if t <= to {
            let k = ((t - from) / (to - from)).clamp(0.0, 1.0);
            return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k);
        }
    }
    YEAR[0].1
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::EnumItem;

    fn world_with(season: &str, progress: f64) -> World {
        let mut world = World::new();
        let id = world.create(ClassName::Season).unwrap();
        world.set_parent(id, Some(world.lighting())).unwrap();
        world
            .set_property(
                id,
                "Season",
                Value::EnumItem(EnumItem {
                    enum_name: "Season".to_owned(),
                    item: season.to_owned(),
                }),
            )
            .unwrap();
        world
            .set_property(id, "Progress", Value::Number(progress))
            .unwrap();
        world
    }

    #[test]
    fn without_a_season_or_in_high_summer_nothing_changes() {
        assert_eq!(season_of(&World::new()), Season::default());
        let summer = season_of(&world_with("Summer", 0.5));
        assert_eq!(
            [summer.turned, summer.bare, summer.dry, summer.fresh],
            [0.0; 4]
        );
        // Snow still takes it toward winter.
        assert_eq!(summer.follows_snow, 1.0);
    }

    #[test]
    fn autumn_turns_and_drops_leaves_and_winter_is_bare() {
        let autumn = season_of(&world_with("Autumn", 0.5));
        assert!(
            autumn.turned > 0.5 && autumn.bare > 0.0 && autumn.bare < 0.5,
            "{autumn:?}"
        );
        let winter = season_of(&world_with("Winter", 0.5));
        assert!(winter.bare > 0.9 && winter.turned == 1.0, "{winter:?}");
        let spring = season_of(&world_with("Spring", 0.4));
        assert!(spring.fresh > 0.9 && spring.turned == 0.0, "{spring:?}");
    }

    #[test]
    fn a_season_off_the_calendar_shows_its_own_leaves_and_litter() {
        let mut world = world_with("Summer", 0.5);
        let id = world.get(world.lighting()).unwrap().children()[0];
        for (name, value) in [
            ("FollowsCalendar", Value::Bool(false)),
            ("LeafColor", Value::Number(0.6)),
            ("LeafFall", Value::Number(0.3)),
            ("Dryness", Value::Number(0.2)),
            ("Freshness", Value::Number(0.0)),
            ("LeafLitter", Value::Number(0.5)),
            ("LitterFreshness", Value::Number(0.8)),
            ("Strength", Value::Number(0.5)),
        ] {
            world.set_property(id, name, value).unwrap();
        }
        let season = season_of(&world);
        assert_eq!(
            [season.turned, season.bare, season.dry, season.fresh],
            [0.3, 0.15, 0.1, 0.0]
        );
        assert_eq!((season.litter, season.litter_fresh), (0.25, 0.8));
    }

    #[test]
    fn the_year_wraps_without_a_jump() {
        assert_eq!(at(0.0), at(4.0));
        let late_winter = at(3.999);
        let early_spring = at(0.0);
        for i in 0..4 {
            assert!((late_winter[i] - early_spring[i]).abs() < 0.01);
        }
    }

    #[test]
    fn lying_snow_takes_summer_to_winter() {
        let summer = season_of(&world_with("Summer", 0.5));
        assert_eq!(summer.uniform(0.0), [0.0; 4]);
        let snowy = summer.uniform(0.8);
        assert!(snowy[1] > 0.9 && snowy[0] == 1.0, "{snowy:?}");
        let ignoring = Season {
            follows_snow: 0.0,
            ..summer
        };
        assert_eq!(ignoring.uniform(0.8), [0.0; 4]);
    }
}
