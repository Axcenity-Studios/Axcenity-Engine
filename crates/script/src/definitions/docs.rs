use super::*;

/// What each property means. A test checks every property in `core` is here.
pub(super) const PROPERTY_DOCS: &[(ClassName, &str, &str)] = &[
    (
        ClassName::Part,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::MeshPart,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Model,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Folder,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Camera,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Annotation,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::PointLight,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::SpotLight,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::RectLight,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Climate,
        "Enabled",
        "Runs the climate during Play (true by default). When false, the Weather and Season stay as they are set.",
    ),
    (
        ClassName::Climate,
        "Biome",
        "The preset seasons (`Enum.ClimateBiome`) for every season without a ClimateSeason of its own: TemperateForest (the default), Boreal, Alpine or Arid. Setting it changes the seasons that have no ClimateSeason; Climate:ApplyBiome also rewrites the ClimateSeasons.",
    ),
    (
        ClassName::Climate,
        "Day",
        "Game days since the first spring began; the fraction is the time of day (0.25 is 06:00, the default, 0.5 noon). It moves on by itself during Play while ClockRunning is on. Set it to jump to another day.",
    ),
    (
        ClassName::Climate,
        "DayLength",
        "How many real seconds a full 24-hour game day takes at an even pace (1200, twenty minutes, by default). Daytime and night each take their share of it (a summer day with 15 hours of sun spends 15/24 of it in daylight); DaytimeScale and NightScale stretch them.",
    ),
    (
        ClassName::Climate,
        "DaysPerYear",
        "Game days in a year (28, four weeks, by default). The biome's seasons stretch to fit; a ClimateSeason's Length counts as it is.",
    ),
    (
        ClassName::Climate,
        "DaytimeScale",
        "How many times longer daytime lasts than at DayLength's even pace (1 by default): 2 makes daytime twice as long, 0.5 half as long. Only the hours the sun is up change pace.",
    ),
    (
        ClassName::Climate,
        "NightScale",
        "How many times longer the night lasts than at DayLength's even pace (1 by default): 0.5 makes nights pass twice as fast.",
    ),
    (
        ClassName::Climate,
        "EndlessDay",
        "If true, the clock runs on to noon and stops there, so the day never ends (false by default). The temperature, seasons and weather still follow Day.",
    ),
    (
        ClassName::Climate,
        "EndlessNight",
        "If true, the clock runs on to midnight and stops there, so the night never ends (false by default).",
    ),
    (
        ClassName::Climate,
        "SeasonalDaylight",
        "If true (the default), the sun follows the seasons as on Earth, from Lighting's GeographicLatitude: short days with a low sun in winter, long days with a high one in summer. The Climate sets Lighting's SunDeclination (SunMode Simple) or Date (Geographic) as the year goes. Only while DrivesClock is on.",
    ),
    (
        ClassName::Climate,
        "ClockRunning",
        "Whether Day moves on by itself during Play (true by default). When false, the time stands still but the climate still drives the Weather and Season for that moment.",
    ),
    (
        ClassName::Climate,
        "LengthUnit",
        "How a ClimateSeason's Length reads (`Enum.ClimateLengthUnit`): GameDays (the default) or RealMinutes.",
    ),
    (
        ClassName::Climate,
        "Seed",
        "Every random draw (fronts, storms) starts from it, so the same Seed gives the same year every time. 0 (the default) picks a new seed each Play and writes it here, so a run can be replayed.",
    ),
    (
        ClassName::Climate,
        "TransitionDays",
        "The game days over which one season eases into the next, half on each side of the change (3 by default).",
    ),
    (
        ClassName::Climate,
        "FrontStrength",
        "How many degrees passing cold and warm fronts move the temperature, at most (4 by default).",
    ),
    (
        ClassName::Climate,
        "FrontDays",
        "How many game days a front lasts, roughly (3.5 by default).",
    ),
    (
        ClassName::Climate,
        "RainSnowTemperature",
        "The temperature in degrees Celsius below which snow falls instead of rain (0 by default).",
    ),
    (
        ClassName::Climate,
        "SleetBand",
        "Within this many degrees either side of RainSnowTemperature, sleet falls: rain with wet flakes (1 by default; 0 for none).",
    ),
    (
        ClassName::Climate,
        "LapseRate",
        "How many degrees colder it is per 100 studs up, for GetTemperatureAt (0.2 by default).",
    ),
    (
        ClassName::Climate,
        "DrivesClock",
        "Whether it sets Lighting's ClockTime from the time of day in Day (true by default).",
    ),
    (
        ClassName::Climate,
        "DrivesWeather",
        "Whether its storms happen and it sets the Weather (true by default). When false, the climate runs day and night, the seasons, the temperature and the leaves only, and the Weather (and Clouds) stay as they are set.",
    ),
    (
        ClassName::Climate,
        "DrivesClouds",
        "Whether it sets the Clouds' Cover and Density from the storms: overcast through a storm, clearing after (true by default). Needs Clouds in Lighting.",
    ),
    (
        ClassName::Climate,
        "DrivesWind",
        "Whether it sets the World's GlobalWind: a breeze that wanders day by day, rising in storms (false by default).",
    ),
    (
        ClassName::Climate,
        "MaxSnowDepth",
        "The deepest snow lies, in studs, from 0 to 2 (1.5 by default). The Weather's SnowThickness follows the snow's depth up to it.",
    ),
    (
        ClassName::Climate,
        "SnowfallRate",
        "Studs of snow an hour of snowfall at full Intensity lays down in the open (0.1 by default). Sleet lays down a seventh as much; under a whole canopy of crowns a third gets through.",
    ),
    (
        ClassName::Climate,
        "StormVariance",
        "How much one storm's snowfall and one winter's differ from the usual, from 0 (all alike) to 1 (0.5 by default): some storms bury the ground, some dust it, and some winters are deep.",
    ),
    (
        ClassName::Climate,
        "MeltRate",
        "Studs of snow each degree above freezing melts an hour, out of the sun (0.004 by default). Rain on snow melts it faster; the meltwater wets the ground.",
    ),
    (
        ClassName::Climate,
        "SunMelt",
        "How much faster the noon sun melts snow in the open under a clear sky (1.5 by default: two and a half times as fast). Clouds take most of it away.",
    ),
    (
        ClassName::Climate,
        "CanopyMelt",
        "How fast snow under the crowns melts against the open's, out of the sun, from 0 to 1 (0.4 by default): the shade keeps it after the open's has gone.",
    ),
    (
        ClassName::Climate,
        "DryingRate",
        "The share of the ground's wetness that dries an hour at 9 degrees under cloud (0.08 by default); faster warm and in the sun, hardly at all below freezing, and not while it rains.",
    ),
    (
        ClassName::Climate,
        "DrivesLeaves",
        "Whether it sets the Season's leaves from its leaf year (true by default): FollowsCalendar off, and LeafColor, LeafFall, Dryness, Freshness, LeafLitter, LitterFreshness and FallingLeaves from the weather.",
    ),
    (
        ClassName::Climate,
        "LeafTurnTemperature",
        "Degrees Celsius below which deciduous leaves begin to turn, in the half of the year after midsummer (10 by default).",
    ),
    (
        ClassName::Climate,
        "LeafTurnRate",
        "The share of their turn the leaves make a day 8 degrees below LeafTurnTemperature (0.25 by default; frost turns them faster). Days are a 28-day year's: in a longer year it takes as many more days.",
    ),
    (
        ClassName::Climate,
        "LeafFallRate",
        "The share of a tree's leaves that falls a day once they've turned (0.25 by default); storms and frost strip them faster. Days are a 28-day year's.",
    ),
    (
        ClassName::Climate,
        "BudBurstWarmth",
        "Degree-days above 5 degrees Celsius after midwinter before leaves come out (15 by default): a cold spring leafs late. Days are a 28-day year's.",
    ),
    (
        ClassName::Climate,
        "LitterDecay",
        "The share of a full leaf litter that rots away a day (0.05 by default): faster warm and wet, slowly frozen. Days are a 28-day year's.",
    ),
    (
        ClassName::Climate,
        "Temperature",
        "Read-only: the temperature now in degrees Celsius, at height 0.",
    ),
    (
        ClassName::Climate,
        "CurrentSeason",
        "Read-only: the season now (`Enum.Season`).",
    ),
    (
        ClassName::Climate,
        "SeasonProgress",
        "Read-only: how far through the season it is, from 0 to 1.",
    ),
    (
        ClassName::Climate,
        "Storming",
        "Read-only: whether rain, sleet or snow is falling now.",
    ),
    (
        ClassName::Climate,
        "Year",
        "Read-only: the year, counted from 1 (Day 0 is the first day of spring in year 1).",
    ),
    (
        ClassName::Climate,
        "DayOfYear",
        "Read-only: the day of the year, from 1 to DaysPerYear.",
    ),
    (
        ClassName::Climate,
        "DayOfSeason",
        "Read-only: the day of the season, from 1.",
    ),
    (
        ClassName::Climate,
        "IsDaytime",
        "Read-only: whether the sun is up now.",
    ),
    (
        ClassName::Climate,
        "SunriseTime",
        "Read-only: the clock hour the sun rises today (6 on an equinox day). With the midnight sun or in the polar night, DaylightHours is 24 or 0.",
    ),
    (
        ClassName::Climate,
        "SunsetTime",
        "Read-only: the clock hour the sun sets today (18 on an equinox day).",
    ),
    (
        ClassName::Climate,
        "DaylightHours",
        "Read-only: how many hours the sun is up today, from 0 to 24.",
    ),
    (
        ClassName::Climate,
        "SnowDepth",
        "Read-only: how deep the snow lies now in the open, in studs.",
    ),
    (
        ClassName::Climate,
        "CanopySnowDepth",
        "Read-only: how deep the snow lies now under a whole canopy of crowns, in studs.",
    ),
    (
        ClassName::Climate,
        "LeafColor",
        "Read-only: how far deciduous leaves have turned now, from 0 to 1.",
    ),
    (
        ClassName::Climate,
        "LeafFall",
        "Read-only: the share of deciduous leaves fallen now, from 0 to 1.",
    ),
    (
        ClassName::Climate,
        "LeafLitter",
        "Read-only: how thickly fallen leaves lie on the ground now, from 0 to 1.",
    ),
    (
        ClassName::ClimateSeason,
        "Season",
        "Which season it sets (`Enum.Season`): Spring (the default), Summer, Autumn or Winter. Of two for the same season, the later one is used.",
    ),
    (
        ClassName::ClimateSeason,
        "Length",
        "How long the season lasts, in the Climate's LengthUnit (7 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "MinTemperature",
        "The season's mean daily low, degrees Celsius, reached around 06:00 (4 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "MaxTemperature",
        "The season's mean daily high, degrees Celsius, reached around 15:00 (15 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "PrecipitationChance",
        "The chance a storm starts on a given day, from 0 to 1 (0.45 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "StormMinHours",
        "The shortest a storm lasts, in game hours (2 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "StormMaxHours",
        "The longest a storm lasts, in game hours (10 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "DrySpellMinHours",
        "After a storm, no other starts for at least this many game hours (8 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "DrySpellMaxHours",
        "A drought breaks after this many game hours without a storm (30 by default; 0 for no limit).",
    ),
    (
        ClassName::ClimateSeason,
        "IntensityMin",
        "How hard the weakest storm gets at its peak, from 0 to 1 (0.3 by default).",
    ),
    (
        ClassName::ClimateSeason,
        "IntensityMax",
        "How hard the strongest storm gets at its peak, from 0 to 1 (0.7 by default).",
    ),
    (
        ClassName::Weathering,
        "Enabled",
        "Ages what it's in (true by default). When false, nothing it covers is aged, even by a Weathering further out or in Lighting.",
    ),
    (
        ClassName::Weathering,
        "Age",
        "How old and neglected it looks, from 0 (new) to 1 (long abandoned); 0.5 by default. Grime comes first, then damp, rust, moss and peeling paint.",
    ),
    (
        ClassName::Weathering,
        "Moss",
        "How much moss and lichen grows on tops, feet and damp, shaded spots, from 0 to 1 (0.6 by default). Stone and plaster take the most, metal hardly any.",
    ),
    (
        ClassName::Weathering,
        "Damp",
        "How much damp darkens walls rising from the ground, from 0 to 1 (0.6 by default).",
    ),
    (
        ClassName::Weathering,
        "Rust",
        "How much metal parts rust, from 0 to 1 (0.6 by default), with runs streaking down below the patches.",
    ),
    (
        ClassName::Weathering,
        "PeelingPaint",
        "How much paint flakes off painted (Plastic and Wood) parts, from 0 to 1 (0.5 by default), showing plaster or gray wood under it.",
    ),
    (
        ClassName::Weathering,
        "Grime",
        "How much dirt streaks down from tops, settles in corners and splashes up from the ground, from 0 to 1 (0.6 by default).",
    ),
    (
        ClassName::Weathering,
        "DampHeight",
        "How high damp rises from the ground, in units (3 by default, up to 50). The ground is the bottom of what it's in; from Lighting, each part's own foot.",
    ),
    (
        ClassName::Weathering,
        "FollowsClimate",
        "If true (the default), a Climate grows more moss, damp and rust in a wet, mild year and less in a dry or frozen one.",
    ),
    (
        ClassName::Weathering,
        "Seed",
        "Moves where the patches fall, so two houses with the same settings don't look alike (0 by default).",
    ),
    (
        ClassName::Rope,
        "Attachment0",
        "The Attachment it hangs from. It must be on a part; with none it isn't simulated or drawn.",
    ),
    (
        ClassName::Rope,
        "Attachment1",
        "The Attachment its other end is tied to, or nil to let that end hang free, Length below Attachment0.",
    ),
    (
        ClassName::Rope,
        "Enabled",
        "When false it's left out of the simulation and not drawn (true by default).",
    ),
    (
        ClassName::Rope,
        "Length",
        "How long it is, in units (10 by default). Shorter than the gap between its attachments, it's pulled taut and stretches as its Stiffness lets it.",
    ),
    (
        ClassName::Rope,
        "Thickness",
        "How thick it's drawn and collides, in units (0.2 by default).",
    ),
    (
        ClassName::Rope,
        "Color",
        "Its color (a rope's tan by default), tinting its Material's look.",
    ),
    (
        ClassName::Rope,
        "Material",
        "What it looks like it's made of (`Enum.Material`, Fabric by default), as for a part.",
    ),
    (
        ClassName::Rope,
        "Mass",
        "How much the whole rope weighs, in the same mass as parts (1 by default). Heavier ropes sag the same but pull harder on what they hold and swing slower when struck.",
    ),
    (
        ClassName::Rope,
        "Stiffness",
        "How little it stretches, from 0 (a bungee cord) to 1 (the default: it hardly stretches, even holding up a part much heavier than itself).",
    ),
    (
        ClassName::Rope,
        "BendStiffness",
        "How much it keeps its curve, from 0 (a floppy rope that folds anywhere) to 1 (a stiff cable or hose); 0.05 by default.",
    ),
    (
        ClassName::Rope,
        "Damping",
        "How quickly its swinging dies down, from 0 (swings on) to 1 (stops at once); 0.1 by default.",
    ),
    (
        ClassName::Rope,
        "Segments",
        "How many pieces it's simulated in, 1 to 199, or 0 (the default) for about two a unit of Length. More is smoother and costs more.",
    ),
    (
        ClassName::Rope,
        "WindAffected",
        "When true (the default) the Workspace's GlobalWind blows it about.",
    ),
    (
        ClassName::Rope,
        "CanCollide",
        "When true (the default) it rests on, drapes over and pushes parts and terrain, and parts land on it. It never collides with the parts its own ends are on.",
    ),
    (
        ClassName::Cloth,
        "Attachment0",
        "Where its top edge starts. With Attachment1 it's held along the line between them.",
    ),
    (
        ClassName::Cloth,
        "Attachment1",
        "Where its top edge ends. A Cloth needs both Attachments.",
    ),
    (
        ClassName::Cloth,
        "Enabled",
        "When false it isn't simulated or drawn.",
    ),
    (
        ClassName::Cloth,
        "Height",
        "How far it hangs below its top edge, in units, from 0.1 to 500. The default is 4.",
    ),
    (
        ClassName::Cloth,
        "Pinned",
        "How its top edge is held. \"Edge\" (the default): all along it, like a curtain, banner, flag or cape. \"Corners\": only at its two top corners, so it's a little wider than the gap and sags between them, like a sheet on two hooks.",
    ),
    (ClassName::Cloth, "Color", "Its color."),
    (
        ClassName::Cloth,
        "Material",
        "What it's made of, which sets how it looks (Fabric by default).",
    ),
    (
        ClassName::Cloth,
        "Transparency",
        "From 0 (solid, the default) to 1 (invisible).",
    ),
    (
        ClassName::Cloth,
        "Mass",
        "How much it weighs in all, in the same mass as parts. The default is 1.",
    ),
    (
        ClassName::Cloth,
        "Stiffness",
        "From 0 (stretches like rubber) to 1 (the default: hardly stretches).",
    ),
    (
        ClassName::Cloth,
        "BendStiffness",
        "From 0 (folds like silk) to 1 (stiff canvas that keeps its shape). The default is 0.02.",
    ),
    (
        ClassName::Cloth,
        "Damping",
        "From 0 to 1: how quickly its swinging and flapping die down. The default is 0.1.",
    ),
    (
        ClassName::Cloth,
        "Resolution",
        "How many points across its top edge it's simulated with, 2 to 48, or 0 (the default) for about two a unit of its width, at most 16. Points down follow from its Height. More is smoother and costs more: 16 across is about 1 ms a step.",
    ),
    (
        ClassName::Cloth,
        "Thickness",
        "How thick it is where it touches things, in units. The default is 0.05.",
    ),
    (
        ClassName::Cloth,
        "WindAffected",
        "When true (the default) the Workspace's GlobalWind blows it and makes it flap.",
    ),
    (
        ClassName::Cloth,
        "CanCollide",
        "When true (the default) it drapes over and pushes against parts and terrain. It never collides with an unanchored part it hangs from.",
    ),
    (
        ClassName::ClothSimulation,
        "Enabled",
        "When false the garment is drawn moving with the body only, as it is without a ClothSimulation.",
    ),
    (
        ClassName::ClothSimulation,
        "Looseness",
        "From 0 to 1: how far the cloth may swing from where it's worn, for each unit it hangs off the body. At 0 nothing swings. The default is 0.5. Parts of the garment that sit on the skin, such as a waistband or cuffs, stay on it whatever this is.",
    ),
    (
        ClassName::ClothSimulation,
        "Stiffness",
        "From 0 (stretches like jersey) to 1 (hardly stretches). The default is 0.8.",
    ),
    (
        ClassName::ClothSimulation,
        "Damping",
        "From 0 to 1: how quickly its swinging dies down. The default is 0.15.",
    ),
    (
        ClassName::ClothSimulation,
        "WindAffected",
        "When true (the default) the Workspace's GlobalWind blows the loose cloth.",
    ),
    (
        ClassName::ClothSimulation,
        "Folds",
        "From 0 to 1: how deep the folds are that the cloth makes where the body squeezes it, such as inside a bent elbow or knee, or at the waist when the character bends. At 0 it makes none. The default is 1, as deep as real cloth folds to take up what's squeezed. Tight cloth folds too, though it doesn't swing.",
    ),
    (
        ClassName::Rope,
        "LinkMesh",
        "A model drawn along the rope instead of the round rope, such as a chain link, a piece of cable or a bead: its file in the project, as a MeshPart's MeshId. Its longest side goes along the rope and it's sized so it's as wide as Thickness. Empty (the default) draws a round rope in its Color and Material. Only the look changes: it's simulated and collides as before.",
    ),
    (
        ClassName::Rope,
        "LinkStyle",
        "How LinkMesh is laid along the rope. \"Links\" (the default): stiff copies one after another, each turned LinkTwist further round, like a chain. \"Bend\": the copies bend with the rope, like a cable or a braid.",
    ),
    (
        ClassName::Rope,
        "LinkLength",
        "Units from one LinkMesh copy to the next along the rope, or 0 (the default) for the model's own length. Set it shorter than the model for links that hook into each other. The spacing is stretched a little so a whole number of copies fit.",
    ),
    (
        ClassName::Rope,
        "LinkTwist",
        "Degrees each LinkMesh link turns about the rope from the one before, with LinkStyle \"Links\". 90 (the default) hooks a chain's links into each other; 0 keeps them all the same way up.",
    ),
    (
        ClassName::Season,
        "Season",
        "The time of year (`Enum.Season`): Spring, Summer (the default), Autumn or Winter.",
    ),
    (
        ClassName::Season,
        "Progress",
        "How far through the Season it is, from 0 (its start) to 1 (its end, where the next one starts); 0.5 by default. Leaves turn through autumn, are down by winter's middle and come back through spring.",
    ),
    (
        ClassName::Season,
        "Strength",
        "How much the time of year shows, from 0 (high summer whatever the Season says) to 1 (the default).",
    ),
    (
        ClassName::Season,
        "FollowsWeather",
        "When true (the default), snow lying on the world (a Weather's SnowCover, or snow that has settled) takes the trees toward deep winter as it settles: bare, the last leaves brown, low plants dry.",
    ),
    (
        ClassName::Season,
        "FollowsCalendar",
        "When true (the default), the leaves follow Season and Progress (the calendar's look). When false, they show LeafColor, LeafFall, Dryness and Freshness instead; a Climate sets it false and drives them from its leaf year.",
    ),
    (
        ClassName::Season,
        "LeafColor",
        "How far deciduous trees' leaves have turned to their autumn colors, from 0 (green, the default) to 1, when FollowsCalendar is false. Each cluster turns at its own time; a species with an earlier `axcenity_season_shift` turns sooner.",
    ),
    (
        ClassName::Season,
        "LeafFall",
        "The share of deciduous trees' leaf clusters fallen, from 0 (the default) to 1, when FollowsCalendar is false.",
    ),
    (
        ClassName::Season,
        "Dryness",
        "How dry low plants and grass are, from 0 (green, the default) to 1 (straw), when FollowsCalendar is false.",
    ),
    (
        ClassName::Season,
        "Freshness",
        "How fresh leaves are, from 0 (the default) to 1 (spring's light yellow-green), when FollowsCalendar is false.",
    ),
    (
        ClassName::Season,
        "LeafLitter",
        "How thickly fallen leaves lie on the terrain facing up, from 0 (none, the default) to 1 (a carpet), thickest under trees' crowns and none under roofs; snow covers them and rain darkens them. Shown whatever FollowsCalendar says.",
    ),
    (
        ClassName::Season,
        "LitterFreshness",
        "The share of the fallen leaves still in their autumn colors, from 0 (all brown, the default) to 1.",
    ),
    (
        ClassName::Season,
        "FallingLeaves",
        "How many leaves fall from trees' crowns round the camera now, from 0 (none, the default) to 1: they flutter and tumble down on the wind and settle on the ground under them, then fade into the litter.",
    ),
    (
        ClassName::ParticleEmitter,
        "Locked",
        "If true, the editor's viewport can't select or change it, and the building tools leave it alone. It has no effect in a running game.",
    ),
    (
        ClassName::Part,
        "BlueprintTexture",
        "If true, a plain Plastic part is drawn in a prototype grid texture while editing, to build by. It never shows in Play or in a built game.",
    ),
    (
        ClassName::Frame,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::Frame,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Frame,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Frame,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Frame,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Frame,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::TextLabel,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::TextLabel,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextLabel,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextLabel,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextLabel,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextLabel,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::TextButton,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::TextButton,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextButton,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextButton,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextButton,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextButton,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::ImageLabel,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::ImageLabel,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ImageLabel,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ImageLabel,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ImageLabel,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ImageLabel,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::TextBox,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::TextBox,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextBox,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextBox,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextBox,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::TextBox,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::PageLayout,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::PageLayout,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::PageLayout,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::PageLayout,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::PageLayout,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::PageLayout,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::Table,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::Table,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Table,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Table,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Table,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Table,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::ScrollingFrame,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::ScrollingFrame,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ScrollingFrame,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ScrollingFrame,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ScrollingFrame,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ScrollingFrame,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::Slider,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::Slider,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Slider,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Slider,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Slider,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Slider,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::Toggle,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::Toggle,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Toggle,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Toggle,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Toggle,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Toggle,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::Dropdown,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::Dropdown,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Dropdown,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Dropdown,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Dropdown,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::Dropdown,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::ProgressBar,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::ProgressBar,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ProgressBar,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ProgressBar,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ProgressBar,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ProgressBar,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::ItemGrid,
        "Selectable",
        "If true, keyboard and controller navigation can focus it (CSS :focus). On by default for buttons, text boxes, sliders, toggles and dropdowns.",
    ),
    (
        ClassName::ItemGrid,
        "NextSelectionUp",
        "The Id of the element focus moves to when up is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ItemGrid,
        "NextSelectionDown",
        "The Id of the element focus moves to when down is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ItemGrid,
        "NextSelectionLeft",
        "The Id of the element focus moves to when left is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ItemGrid,
        "NextSelectionRight",
        "The Id of the element focus moves to when right is pressed while this is focused. Empty picks the nearest selectable element that way.",
    ),
    (
        ClassName::ItemGrid,
        "AccessibleName",
        "The name navigation and scripts use for it, such as one a screen reader would say. Empty uses its Name; reading it from a script gives the name in use.",
    ),
    (
        ClassName::ScreenGui,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::ScreenGui,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::ScreenGui,
        "Enabled",
        "If true, the UI in this Screen is drawn.",
    ),
    (
        ClassName::ScreenGui,
        "ScaleMode",
        "Fixed keeps positions and sizes as authored. Fit lays this Screen out at DesignWidth by DesignHeight, then scales it uniformly so it stays proportional and inside the screen. Scale scales it the same way but lays it out over the whole screen, so elements anchored to an edge stay there.",
    ),
    (
        ClassName::ScreenGui,
        "DesignWidth",
        "The width, in pixels, this Screen is designed at: Fit and Scale scale it from this size. Ignored when ScaleMode is Fixed.",
    ),
    (
        ClassName::ScreenGui,
        "DesignHeight",
        "The height, in pixels, this Screen is designed at: Fit and Scale scale it from this size. Ignored when ScaleMode is Fixed.",
    ),
    (
        ClassName::Frame,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::Frame,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::Frame,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Frame,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Frame,
        "BackgroundColor",
        "The frame's background color.",
    ),
    (
        ClassName::Frame,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::Frame,
        "Visible",
        "If false, this frame and its children are hidden.",
    ),
    (
        ClassName::TextLabel,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::TextLabel,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::TextLabel,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextLabel,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextLabel,
        "BackgroundColor",
        "The label's background color.",
    ),
    (
        ClassName::TextLabel,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::TextLabel,
        "Text",
        "The text to display. With a TextKey, this is the source text, shown when the string table has no value for it.",
    ),
    (
        ClassName::TextLabel,
        "TextKey",
        "A key in the project's string table, such as \"menu.play\": shows its value in LocalizationService.Language instead of Text. Empty, or a key or language with no value, shows Text.",
    ),
    (ClassName::TextLabel, "TextColor", "The text color."),
    (ClassName::TextLabel, "TextSize", "The text size in pixels."),
    (
        ClassName::TextLabel,
        "TextScaled",
        "If true, the text is drawn at the largest size up to TextSize (or CSS font-size) that fits its box.",
    ),
    (
        ClassName::TextLabel,
        "RichText",
        "If true, tags in Text style parts of it: <b>, <i>, <u>, <s>, <font color size face weight>, <stroke color thickness>, <uc> and <br/>. Write &lt; and &amp; for < and &.",
    ),
    (
        ClassName::TextLabel,
        "Visible",
        "If false, this label is hidden.",
    ),
    (
        ClassName::TextButton,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::TextButton,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::TextButton,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextButton,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextButton,
        "BackgroundColor",
        "The button's background color.",
    ),
    (
        ClassName::TextButton,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::TextButton,
        "Text",
        "The text to display. With a TextKey, this is the source text, shown when the string table has no value for it.",
    ),
    (
        ClassName::TextButton,
        "TextKey",
        "A key in the project's string table, such as \"menu.play\": shows its value in LocalizationService.Language instead of Text. Empty, or a key or language with no value, shows Text.",
    ),
    (ClassName::TextButton, "TextColor", "The text color."),
    (
        ClassName::TextButton,
        "TextSize",
        "The text size in pixels.",
    ),
    (
        ClassName::TextButton,
        "TextScaled",
        "If true, the text is drawn at the largest size up to TextSize (or CSS font-size) that fits its box.",
    ),
    (
        ClassName::TextButton,
        "RichText",
        "If true, tags in Text style parts of it: <b>, <i>, <u>, <s>, <font color size face weight>, <stroke color thickness>, <uc> and <br/>. Write &lt; and &amp; for < and &.",
    ),
    (
        ClassName::TextButton,
        "Image",
        "The project-relative path of an icon. Empty shows no picture. With Text, the icon sits beside the label.",
    ),
    (
        ClassName::TextButton,
        "ImageTransparency",
        "The icon opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::TextButton,
        "Visible",
        "If false, this button is hidden and cannot be activated.",
    ),
    (
        ClassName::TextBox,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::TextBox,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::TextBox,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextBox,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::TextBox,
        "BackgroundColor",
        "The box's background color.",
    ),
    (
        ClassName::TextBox,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::TextBox, "Text", "The text the player has typed."),
    (
        ClassName::TextBox,
        "Placeholder",
        "Gray text shown while Text is empty.",
    ),
    (ClassName::TextBox, "TextColor", "The text color."),
    (ClassName::TextBox, "TextSize", "The text size in pixels."),
    (
        ClassName::TextBox,
        "TextScaled",
        "If true, the text is drawn at the largest size up to TextSize (or CSS font-size) that fits its box.",
    ),
    (
        ClassName::TextBox,
        "RichText",
        "If true, tags in Text style parts of it: <b>, <i>, <u>, <s>, <font color size face weight>, <stroke color thickness>, <uc> and <br/>. Write &lt; and &amp; for < and &.",
    ),
    (
        ClassName::TextBox,
        "MultiLine",
        "If false, Enter finishes typing. If true, Enter starts a new line and clicking away finishes typing.",
    ),
    (
        ClassName::TextBox,
        "Visible",
        "If false, this text box is hidden.",
    ),
    (
        ClassName::PageLayout,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::PageLayout,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::PageLayout,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::PageLayout,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::PageLayout,
        "BackgroundColor",
        "The layout's background color.",
    ),
    (
        ClassName::PageLayout,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::PageLayout,
        "Visible",
        "If false, this layout and its pages are hidden.",
    ),
    (
        ClassName::PageLayout,
        "CurrentPage",
        "The Name of the child Panel to show. Empty shows the first child Panel. A name that matches no Panel is rejected and the current page stays.",
    ),
    (
        ClassName::Table,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::Table,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::Table,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Table,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Table,
        "BackgroundColor",
        "The table's background color.",
    ),
    (
        ClassName::Table,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::Table,
        "Visible",
        "If false, this table is hidden.",
    ),
    (
        ClassName::Table,
        "Columns",
        "How many cells sit in one row. Cells are the table's children, left to right then top to bottom, each the same size.",
    ),
    (
        ClassName::Frame,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::Frame,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::TextLabel,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::TextLabel,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::TextButton,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::TextButton,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::ImageLabel,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::ImageLabel,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::TextBox,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::TextBox,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::PageLayout,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::PageLayout,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::Table,
        "Interactable",
        "If false, it takes no hover or clicks (a button doesn't fire Activated, a text box can't be typed in) and CSS :disabled styles it.",
    ),
    (
        ClassName::Table,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::TextButton,
        "HoverSound",
        "A sound file (a path in the project) played once when the pointer comes onto the button. Empty plays nothing.",
    ),
    (
        ClassName::TextButton,
        "ClickSound",
        "A sound file (a path in the project) played once when the button is clicked. Empty plays nothing.",
    ),
    (
        ClassName::BillboardGui,
        "Class",
        "Space-separated CSS class names used to style descendants of this billboard.",
    ),
    (
        ClassName::BillboardGui,
        "Id",
        "The CSS identifier used to style this billboard.",
    ),
    (
        ClassName::BillboardGui,
        "Enabled",
        "If false, this billboard is not drawn.",
    ),
    (
        ClassName::BillboardGui,
        "Size",
        "The on-screen size, in scale of the viewport plus a pixel offset.",
    ),
    (
        ClassName::BillboardGui,
        "UnitsOffset",
        "World units added to the parent part's position. The offset is not rotated with the part.",
    ),
    (
        ClassName::BillboardGui,
        "MaxDistance",
        "The billboard hides past this many units from the camera. 0 shows it at any distance.",
    ),
    (
        ClassName::ImageLabel,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::ImageLabel,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::ImageLabel,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ImageLabel,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ImageLabel,
        "BackgroundColor",
        "The image label's background color.",
    ),
    (
        ClassName::ImageLabel,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::ImageLabel,
        "Image",
        "The project-relative path of the image to display.",
    ),
    (
        ClassName::ImageLabel,
        "ImageTransparency",
        "The image opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::ImageLabel,
        "Visible",
        "If false, this image is hidden.",
    ),
    (
        ClassName::Sound,
        "SoundId",
        "The audio file inside the project folder, such as \"assets/audio/chime.wav\".",
    ),
    (
        ClassName::Sound,
        "Volume",
        "Playback volume as a non-negative amplitude; 1 is the original level and 0 is silent.",
    ),
    (
        ClassName::Sound,
        "Looped",
        "If true, playback repeats until Stop is called or the game session stops.",
    ),
    (
        ClassName::Sound,
        "PlaybackSpeed",
        "How fast the sound plays: 1 is normal, 2 twice as fast (and an octave higher), 0.5 half. Changes apply while it plays.",
    ),
    (
        ClassName::Sound,
        "Playing",
        "True while the sound plays. Set it to false to pause and true to carry on. Saved as true, the sound plays as soon as the game starts, with no script needed.",
    ),
    (
        ClassName::Sound,
        "TimePosition",
        "Playback position in seconds. Setting it seeks the sound to that time.",
    ),
    (
        ClassName::Sound,
        "TimeLength",
        "Total length of the sound clip in seconds. Read-only in scripts.",
    ),
    (
        ClassName::Sound,
        "Spatial",
        "If true, the sound is placed in the world and panned as the camera moves. If false, it plays the same in both ears.",
    ),
    (
        ClassName::Sound,
        "Position",
        "Where a spatial sound plays from, in units, when it is not inside a Part, MeshPart or Terrain. Inside one of those, that ancestor's Position is used instead.",
    ),
    (
        ClassName::Sound,
        "RollOffMinDistance",
        "A spatial sound stays at full volume within this many units of the camera. 10 by default. Not used while Spatial is false.",
    ),
    (
        ClassName::Sound,
        "RollOffMaxDistance",
        "A spatial sound is silent from this many units out. 150 by default. Kept at least as large as RollOffMinDistance.",
    ),
    (
        ClassName::Sound,
        "Outdoors",
        "On a sound that isn't Spatial: an outdoor ambience bed, such as wind in the trees, birds or rain. Out of doors it's heard as it is. Indoors it comes in through the doorways and windows: quieter and duller the more shut in the camera is (a porch a little, a shut room as through two walls), and from the side the openings are on, fading as the camera moves. Off (the default), the sound is the same everywhere.",
    ),
    (
        ClassName::Sound,
        "Caption",
        "Its words, shown at the bottom of the screen while it plays and a player can hear it (a spatial sound within its RollOffMaxDistance, any other anywhere), with that player's GuiService.Captions on: what's said, such as an announcement or a character's line, or for a sound effect a few words in brackets, such as \"[door creaks]\". At most two captions show at once, the nearest first, and each stays long enough to read. Empty (the default) shows nothing.",
    ),
    (
        ClassName::Sound,
        "CaptionKind",
        "What its Caption is (`Enum.CaptionKind`): Speech (the default), shown whenever captions are on, or SoundEffect, shown only to players who turned GuiService.CaptionSounds on.",
    ),
    (
        ClassName::Sound,
        "RollOffMode",
        "How a spatial sound gets quieter between RollOffMinDistance and RollOffMaxDistance (`Enum.RollOffMode`): Inverse (the default, as sound behaves in the open: half as loud at twice the min distance), Linear, LinearSquare (quieter sooner) or InverseTapered (Inverse, fading out smoothly before the max distance).",
    ),
    (
        ClassName::SoundService,
        "Occlusion",
        "If true (the default), anchored solid parts and Terrain between a spatial sound and the camera muffle it, each by its Material and thickness: a thin glass pane or cloth a little, a brick or concrete wall as much as one and a half plain walls, a thick one more (up to three walls' worth). Each wall's worth halves it and takes off more of the highs.",
    ),
    (
        ClassName::SoundService,
        "AutoReverb",
        "If true (the default), the room round the camera is heard: rays out from it find how closed in, how big and how hard (by Material: stone and concrete ring, wood less, fabric and sand soak it up) it is, and every spatial sound takes that reverb, fading over 0.4 seconds as the camera moves from room to room. Out in the open there's none. A ReverbZone the camera is in always wins.",
    ),
    (
        ClassName::SoundService,
        "Footsteps",
        "If true (the default), characters' feet make footstep sounds as they land: by what they step on (the part's Material, MaterialVariant or a FootstepSurface attribute, or the Terrain layer) and the weather there, so the same path sounds dry, wet and squelchy in rain, or crunchy in snow. A Folder named Footsteps in SoundService with Sounds named after a set (Concrete, Wood, Metal, Grass, Dirt, Gravel, Sand, Snow, Fabric, Wet, Splash, Mud) replaces that set's built-in recordings; a SoundGroup named Footsteps in SoundService is what they play through. A character with the attribute Footsteps false is silent.",
    ),
    (
        ClassName::SoundService,
        "FootstepVolume",
        "How loud footsteps are (a multiplier like Sound.Volume, 1 by default). A character's FootstepVolume attribute multiplies it again.",
    ),
    (
        ClassName::SoundService,
        "WeatherSounds",
        "If true (the default), the weather is heard with no Sounds placed: rain as hard as it falls (a hiss, single drops and a roar in a downpour), a faint hush of falling snow, wind by Workspace.GlobalWind (gusting, with a whistle in a gale) and thunder after each lightning flash, a crack first when it's near. Indoors it's quieter and duller and comes from the openings, as a Sound with Outdoors does. A SoundGroup named Weather in SoundService is what it plays through.",
    ),
    (
        ClassName::SoundService,
        "WeatherVolume",
        "How loud all the weather's sounds are (a multiplier like Sound.Volume, 1 by default, up to 4).",
    ),
    (
        ClassName::SoundService,
        "RainVolume",
        "How loud the rain is (a multiplier, 1 by default, up to 4), times WeatherVolume.",
    ),
    (
        ClassName::SoundService,
        "SnowVolume",
        "How loud falling snow is (a multiplier, 1 by default, up to 4), times WeatherVolume.",
    ),
    (
        ClassName::SoundService,
        "WindVolume",
        "How loud the wind is (a multiplier, 1 by default, up to 4), times WeatherVolume.",
    ),
    (
        ClassName::SoundService,
        "ThunderVolume",
        "How loud thunder is (a multiplier, 1 by default, up to 4), times WeatherVolume.",
    ),
    (
        ClassName::Sound,
        "SoundGroup",
        "The SoundGroup it plays through, so that group's Volume and effects (and its parent groups') apply to it. nil plays it straight out.",
    ),
    (
        ClassName::SoundGroup,
        "Volume",
        "A multiplier on everything played through it, as Sound.Volume: 1 leaves it as it is, 0 silences it. A SoundGroup inside another is a sub-bus, so both apply.",
    ),
    (
        ClassName::SoundGroup,
        "UserAdjustable",
        "If true, the default audio settings UI (the AudioSettings Screen) has a volume slider for it.",
    ),
    (
        ClassName::ReverbZone,
        "ReverbType",
        "The room it sounds like (`Enum.ReverbType`): Room (the default), StoneRoom, Hallway, Cave, ConcertHall, Arena or SewerPipe.",
    ),
    (
        ClassName::ReverbZone,
        "FadeTime",
        "Seconds the reverb takes to blend in when the camera comes in, and out when it leaves. 1 by default.",
    ),
    (
        ClassName::GraphicsVolume,
        "Enabled",
        "If false, it changes nothing.",
    ),
    (
        ClassName::GraphicsVolume,
        "BlendDistance",
        "Units outside its faces over which its look fades in as the camera comes closer, and out as it leaves (5 by default). Inside it, the look is whole. 0 switches it on at the faces.",
    ),
    (
        ClassName::GraphicsVolume,
        "Priority",
        "Where volumes overlap, the one with the higher Priority wins (0 by default). Equal ones follow Explorer order, the later winning.",
    ),
    (
        ClassName::WeatherVolume,
        "Enabled",
        "If false, it changes nothing.",
    ),
    (
        ClassName::WeatherVolume,
        "Precipitation",
        "Whether rain and snow fall inside it (false by default). False keeps the drops, their splashes and drips out even under open sky; true lets them fall inside even under a roof, such as an open-sided shed or an overhang the wind blows under.",
    ),
    (
        ClassName::WeatherVolume,
        "Snow",
        "How much of the world's snow lies inside it, from 0 to 2 (0 by default): 0 none, 1 as much as under open sky, 2 twice as deep. It takes the place of the shelter the engine finds, so 1 puts snow under a roof. Above 1 the snow is deeper (terrain rises further and the snow on things stands higher) but no whiter.",
    ),
    (
        ClassName::WeatherVolume,
        "Wetness",
        "How much of the world's wetness is inside it, from 0 to 2 (0 by default): 0 dry, 1 as wet as under open sky, more wetter still, up to soaked. It takes the place of the shelter the engine finds, so 1 wets the floor under a roof.",
    ),
    (
        ClassName::WeatherVolume,
        "BlendDistance",
        "Units over which its snow and wetness fade across its faces, half outside them and half inside (1 by default). 0 switches at the faces. Rain and snow stop at the faces whatever it is.",
    ),
    (
        ClassName::WeatherVolume,
        "Priority",
        "Where volumes overlap, the one with the higher Priority wins (0 by default). Equal ones follow Explorer order, the later winning.",
    ),
    (
        ClassName::WaterVolume,
        "Enabled",
        "If false, it holds no water: nothing floats or swims in it. It's still drawn.",
    ),
    (
        ClassName::WaterVolume,
        "WaterColor",
        "The color deep water shows.",
    ),
    (
        ClassName::WaterVolume,
        "WaterClarity",
        "How many units of water light crosses before only about a third of what's under it still shows. Bigger is clearer.",
    ),
    (
        ClassName::WaterVolume,
        "WaveHeight",
        "How high the biggest wave rises above the water's surface at rest, in units. With more WaveVariation the waves share it more evenly, and they calm where the water is shallow.",
    ),
    (
        ClassName::WaterVolume,
        "WaveLength",
        "How long the biggest wave is from crest to crest, in units.",
    ),
    (
        ClassName::WaterVolume,
        "WaveSpeed",
        "How fast the waves roll, as a share of how fast real waves of their length would. 0 stills them.",
    ),
    (
        ClassName::WaterVolume,
        "WaveDirection",
        "Which way the waves roll, in degrees: 0 toward +X, 90 toward +Z.",
    ),
    (
        ClassName::WaterVolume,
        "WaveVariation",
        "How much the waves differ from place to place, 0 to 1: 0 makes every crest alike and straight; more gathers them into drifting patches of higher and calmer water with bent crests.",
    ),
    (
        ClassName::WaterVolume,
        "SwellHeight",
        "How high the long swell under the waves rises, in units (0 by default, none). Swell is what a storm far off sends: long, low, rounded waves from nearly one way that come in sets, a few big ones and then a lull. The waves ride on it, shallows calm it, and what floats with WavePhysics rides it too. About 0.5 to 2 for a coastal or open sea; none for a pond, a lake or a river.",
    ),
    (
        ClassName::WaterVolume,
        "SwellLength",
        "How long the swell's biggest wave is, crest to crest, in units (160 by default; 1 or more). Real swell is far longer than the wind's waves: 100 to 400 units.",
    ),
    (
        ClassName::WaterVolume,
        "SwellDirection",
        "Which way the swell rolls, in degrees: 0 toward +X, 90 toward +Z. It needn't be the wind's way (WaveDirection): swell comes from where the storm was.",
    ),
    (
        ClassName::WaterVolume,
        "WaterTurbidity",
        "0 to 1 (0 by default, none): how much silt, clay or algae the water holds. It scatters light, so the water clouds sooner (at 1 about a third of what's under it shows through a quarter of a unit) and takes TurbidityColor in place of WaterColor. About 0.2 for a muddy river.",
    ),
    (
        ClassName::WaterVolume,
        "TurbidityColor",
        "The color of what the water holds (silt, clay or algae), which WaterTurbidity shows.",
    ),
    (
        ClassName::WaterVolume,
        "DepthTint",
        "0 to 1 (0 by default): how much what's seen through the water takes the water's color as it gets deeper. The water soaks up the colors WaterColor has least of fastest, so peat water turns what's under it amber and then black, and the sea turns it cyan. 0 darkens all colors alike.",
    ),
    (
        ClassName::WaterVolume,
        "Disturbance",
        "0 to 1 (0 by default, none): how often small rings spread here and there on the surface, as insects land, bubbles rise and drops fall from plants. Most seen on calm water.",
    ),
    (
        ClassName::WaterVolume,
        "FluidDensity",
        "The water's density, in the same units as parts' Density (1 by default, fresh water's; 0.01 to 100). A part less dense than it floats, a denser one sinks: Wood (0.35) floats high, Plastic (1.0) hovers, Metal (7.85) sinks. Salt water is about 1.03.",
    ),
    (
        ClassName::WaterVolume,
        "FluidDrag",
        "How hard the water drags on what moves through it (1 by default, water's own; 0 none, more for mud). Everything that floats settles in about a second at 1. The water's current counts: what's still in a current is carried along.",
    ),
    (
        ClassName::WaterVolume,
        "FluidAngularDrag",
        "Spin lost a second on top of FluidDrag, by the share of a part under (1 by default; 0 or more): rolling resistance for balls.",
    ),
    (
        ClassName::WaterVolume,
        "WaterCurrent",
        "How the water flows, in units a second (none by default): what's in it is carried along.",
    ),
    (
        ClassName::WaterVolume,
        "Buoyancy",
        "Whether the water holds up what's in it (true by default). False makes it water to look at and swim in only.",
    ),
    (
        ClassName::WaterVolume,
        "Swimmable",
        "Whether characters swim in it (true by default). False lets them wade through, however deep.",
    ),
    (
        ClassName::WaterVolume,
        "WavePhysics",
        "Whether what floats rides the drawn waves (false by default), the same on every device and the server; off, it floats on the surface at rest, which is cheaper and steadier, while the waves are still drawn.",
    ),
    (
        ClassName::WaterVolume,
        "Priority",
        "Where waters overlap, the one with the higher Priority wins (0 by default; a Terrain's water is 0); between equals, the higher surface.",
    ),
    (
        ClassName::ExposureEffect,
        "Enabled",
        "If false, it changes nothing.",
    ),
    (
        ClassName::ExposureEffect,
        "Exposure",
        "Multiplies the scene's brightness before tone mapping, in place of Lighting's Exposure (1 by default).",
    ),
    (
        ClassName::FogEffect,
        "Enabled",
        "If false, it changes nothing.",
    ),
    (
        ClassName::FogEffect,
        "Color",
        "The fog's color. Light gray by default.",
    ),
    (
        ClassName::FogEffect,
        "Start",
        "Units from the camera where the fog begins (0 by default).",
    ),
    (
        ClassName::FogEffect,
        "End",
        "Units from the camera where everything is the fog's color (200 by default).",
    ),
    (
        ClassName::FogEffect,
        "Density",
        "Above 0, the fog is dust or mist filling the volume's box, seen from anywhere, instead of distance fog: it takes away this much of the light per unit (0.02 hides about half of what's 35 units away), and Color is how much of the light it takes it scatters back. It's lit by the sun and its shadows (shafts of light, with volumetric fog on), by lamps and by the light around it (light probes), and it thins to nothing over BlendDistance at the box's faces. 0 by default.",
    ),
    (
        ClassName::FogEffect,
        "Glare",
        "How much of the dust's light goes forward, away from the sun, from 0 to 10 (0 by default): more makes it glow brighter looking toward the sun.",
    ),
    (
        ClassName::FogEffect,
        "HeightFalloff",
        "Units above the volume's bottom over which its dust thins by e, for haze lying low in a valley; 0 (the default) keeps it even all the way up.",
    ),
    (
        ClassName::FogEffect,
        "Interior",
        "Makes the volume an interior (a room, a building): inside its box the air outside is cleared (an Atmosphere's fog, Lighting's fog and lower volumes' dust), and only this effect's own Density fills it, 0 for clear air. False by default.",
    ),
    (
        ClassName::BloomEffect,
        "Enabled",
        "If false, it changes nothing.",
    ),
    (
        ClassName::BloomEffect,
        "Intensity",
        "How much of the bloom is added to the picture, in place of Lighting's BloomIntensity (0.35 by default). 0 turns bloom off there.",
    ),
    (
        ClassName::BloomEffect,
        "Threshold",
        "Only light brighter than this blooms, in place of Lighting's BloomThreshold (1 by default).",
    ),
    (
        ClassName::ReverbSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::ReverbSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::ReverbSoundEffect,
        "DecayTime",
        "Seconds the reverb's tail takes to die away, from 0.1 to 20. 1.5 by default.",
    ),
    (
        ClassName::ReverbSoundEffect,
        "Density",
        "From 0 to 1: lower is darker and sparser, 1 (the default) a bright, smooth wash.",
    ),
    (
        ClassName::ReverbSoundEffect,
        "DryLevel",
        "Decibels of the sound as it is, from -80 to 20. -6 by default.",
    ),
    (
        ClassName::ReverbSoundEffect,
        "WetLevel",
        "Decibels of the reverb, from -80 to 20. 0 by default.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "LowGain",
        "Decibels added below MidRange's X (negative turns them down), from -80 to 10.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "MidGain",
        "Decibels added between MidRange's X and Y, from -80 to 10.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "HighGain",
        "Decibels added above MidRange's Y, from -80 to 10.",
    ),
    (
        ClassName::EqualizerSoundEffect,
        "MidRange",
        "The mids, in hertz: from X to Y. 400 to 4000 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Threshold",
        "Decibels, from -60 to 0, above which the sound is turned down. -40 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Ratio",
        "How much it's turned down above Threshold, from 1 (not at all) to 50: 4 lets through a quarter. 40 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Attack",
        "Seconds it takes to turn the sound down once it's over Threshold. 0.1 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "Release",
        "Seconds it takes to turn back up once it's under. 0.1 by default.",
    ),
    (
        ClassName::CompressorSoundEffect,
        "GainMakeup",
        "Decibels, from 0 to 30, everything is turned back up by after.",
    ),
    (
        ClassName::EchoSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::EchoSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::EchoSoundEffect,
        "Delay",
        "Seconds between repeats, from 0.01 to 5. 1 by default.",
    ),
    (
        ClassName::EchoSoundEffect,
        "Feedback",
        "Decibels each repeat is quieter than the one before, from -80 to 0. -3 by default.",
    ),
    (
        ClassName::EchoSoundEffect,
        "DryLevel",
        "Decibels of the sound as it is, from -80 to 20.",
    ),
    (
        ClassName::EchoSoundEffect,
        "WetLevel",
        "Decibels of the repeats, from -80 to 20.",
    ),
    (
        ClassName::DistortionSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::DistortionSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::DistortionSoundEffect,
        "Level",
        "How much it's overdriven, from 0 (clean) to 1 (fuzz). 0.75 by default.",
    ),
    (
        ClassName::PitchShiftSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::PitchShiftSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::PitchShiftSoundEffect,
        "Octave",
        "How much higher it sounds, from 0.5 (an octave down) to 2 (an octave up), at the same speed. 1.25 by default.",
    ),
    (
        ClassName::LowPassSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::LowPassSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::LowPassSoundEffect,
        "Cutoff",
        "Hertz above which the sound fades away: lower is more muffled. 1000 by default.",
    ),
    (
        ClassName::LowPassSoundEffect,
        "Resonance",
        "From 0 to 1: how much it rings at Cutoff. 0 by default.",
    ),
    (
        ClassName::HighPassSoundEffect,
        "Enabled",
        "If false, the sound passes this effect by as if it weren't there. Changes apply while it plays.",
    ),
    (
        ClassName::HighPassSoundEffect,
        "Priority",
        "Effects with a higher Priority are applied first; equal ones go in their order among the children. 0 by default.",
    ),
    (
        ClassName::HighPassSoundEffect,
        "Cutoff",
        "Hertz below which the sound fades away: higher is thinner. 500 by default.",
    ),
    (
        ClassName::HighPassSoundEffect,
        "Resonance",
        "From 0 to 1: how much it rings at Cutoff. 0 by default.",
    ),
    (
        ClassName::Workspace,
        "Gravity",
        "How hard unanchored parts and the characters are pulled down, in units a second squared: 196.2 by default. Halve it and things fall slower and characters jump higher.",
    ),
    (
        ClassName::RemoteEvent,
        "Unreliable",
        "Off (the default), every firing arrives, in order. On, each firing between devices goes on its own as soon as it's sent: some may be lost and they may arrive out of order, but they never wait behind other messages, which suits things sent many times a second, such as where a player aims. Arguments may take at most 900 bytes; firing more is an error. On one device (single player, or Play without clients) nothing is lost.",
    ),
    (
        ClassName::RemoteFunction,
        "InvokeTimeout",
        "How long a Script's `InvokeClient` waits for the player's answer, in seconds: 30 by default. Past it, or when the player leaves first, `InvokeClient` raises an error the Script can catch with `pcall`. 0 waits for ever.",
    ),
    (
        ClassName::Workspace,
        "MaxSpawnedDecals",
        "The most decals `world:SpawnDecal` keeps at once on each side: 200 by default. Past it, the oldest goes first.",
    ),
    (
        ClassName::Workspace,
        "PhysicsInterpolation",
        "On (the default), moving parts are drawn smoothly between physics steps, which run 60 times a second, so they don't move in steps on faster screens. What's drawn trails the simulation by under a step; scripts, touches and the network still see the stepped values. Off, parts are drawn where the last step left them.",
    ),
    (
        ClassName::Workspace,
        "StreamingEnabled",
        "On, each device only has what's near it (world streaming): joined players' devices are sent only what's within their radius, and the rest stays off the GPU. Off by default, so a project plays exactly as before.",
    ),
    (
        ClassName::Workspace,
        "StreamingMinRadius",
        "Everything nearer than this many units is always loaded: 64 by default.",
    ),
    (
        ClassName::Workspace,
        "StreamingTargetRadius",
        "Things load out to this many units, as the network and the machine allow, and unload a bit past it: 1024 by default. Never less than StreamingMinRadius.",
    ),
    (
        ClassName::Model,
        "ModelStreamingMode",
        "How the Model streams. Default: a Model with no Models inside loads and unloads whole, and one with Models inside streams each piece on its own. Atomic: always whole, with the Models inside. Persistent: always on every device.",
    ),
    (
        ClassName::Decal,
        "Texture",
        "The picture, a project path such as \"assets/textures/logo.png\". Its alpha is its shape. Empty shows a plain square.",
    ),
    (
        ClassName::Decal,
        "Face",
        "The face of its part it's on: `Enum.NormalId.Front` (the default, -Z), `Back`, `Left`, `Right`, `Top` or `Bottom`.",
    ),
    (
        ClassName::Decal,
        "Color",
        "Tints the picture: white shows it as it is.",
    ),
    (
        ClassName::Decal,
        "Transparency",
        "0 shows the picture as it is, 1 hides it.",
    ),
    (
        ClassName::Decal,
        "UnitsPerTileU",
        "Units one copy of the picture covers across the face; it repeats to fill it. 0 (the default) stretches one copy across.",
    ),
    (
        ClassName::Decal,
        "UnitsPerTileV",
        "Units one copy of the picture covers down the face; it repeats to fill it. 0 (the default) stretches one copy down.",
    ),
    (
        ClassName::ProjectedDecal,
        "Texture",
        "The picture, a project path such as \"assets/textures/hole.png\". Its alpha is its shape. Empty shows a plain square.",
    ),
    (
        ClassName::ProjectedDecal,
        "Color",
        "Tints the picture: white shows it as it is.",
    ),
    (
        ClassName::ProjectedDecal,
        "Transparency",
        "0 shows the picture as it is, 1 hides it. `SpawnDecal`'s decals fade by raising it.",
    ),
    (
        ClassName::ProjectedDecal,
        "Position",
        "The middle of its box, in units.",
    ),
    (
        ClassName::ProjectedDecal,
        "Orientation",
        "Its turn in degrees (Z, then X, then Y). The picture faces the box's front, -Z (its Transform's LookVector); the default, 90 around X, faces up, so it lies on the ground below.",
    ),
    (
        ClassName::ProjectedDecal,
        "Size",
        "The picture's width and height, then how deep the box reaches (half in front of its middle, half behind): only surfaces inside the box are painted.",
    ),
    (
        ClassName::ProjectedDecal,
        "FadeAngle",
        "Degrees a surface may turn away from the picture's facing before the decal is gone from it: 75 by default. It fades over the second half of that turn, so the sides of what's in the box aren't smeared.",
    ),
    (
        ClassName::ProjectedDecal,
        "IgnoreCharacters",
        "On (the default), characters walking through the box stay bare: it paints only the world around them.",
    ),
    (
        ClassName::ProjectedDecal,
        "OnlyOnSnow",
        "On, it shows only where snow lies, as much as lies there, pressed into the snow as slush: its picture's color in place of the snow's, wet and smoother, on the snow's own shape. For tire ruts, trodden paths and the slushy band along a curb; off (the default), snow covers it like any surface.",
    ),
    (
        ClassName::ProjectedDecal,
        "NormalMap",
        "An OpenGL normal map (green up the picture) for its bumps: cracks, grit and tread show their edges in the light. Empty (the default), it takes the surface's own shape.",
    ),
    (
        ClassName::ProjectedDecal,
        "NormalStrength",
        "How strongly NormalMap tips the light: 0 flat, 1 (the default) as painted, up to 4.",
    ),
    (
        ClassName::ProjectedDecal,
        "Roughness",
        "How matte it is, 0 (a mirror, like fresh oil) to 1 (dry dust), where there is no RoughnessMap. 0.8 by default.",
    ),
    (
        ClassName::ProjectedDecal,
        "RoughnessMap",
        "A picture of how matte it is in each place (its red: black glossy, white matte), in place of Roughness.",
    ),
    (
        ClassName::ProjectedDecal,
        "HeightMap",
        "A picture of how deep each place is (its red: white at the surface, black the deepest). Its hollows are shaded, and with Depth up close they sink in.",
    ),
    (
        ClassName::ProjectedDecal,
        "Depth",
        "How far below the surface its HeightMap's black lies, in units: up close (within about 40 units) the picture sinks in by parallax, so a crack or a trail looks dug in. 0 (the default) keeps it flat.",
    ),
    (
        ClassName::Workspace,
        "GlobalWind",
        "The wind everywhere, in units a second. It carries particles from emitters with WindAffectsDrag, pushes unanchored parts with WindAffected, carries Lighting's Clouds along (its level part), and blows the Weather's rain and snow.",
    ),
    (
        ClassName::Lighting,
        "ShadowsEnabled",
        "If false, the sun casts no shadows. Turn this off on low-end machines.",
    ),
    (
        ClassName::Lighting,
        "ShadowDistance",
        "How far from the camera sun shadows reach, in units. Shorter distances give sharper shadows.",
    ),
    (
        ClassName::Lighting,
        "ShadowSoftness",
        "How soft shadow edges are, from 0 (crisp) to 1 (very soft). Edges stay sharp where a part touches what it shades and soften further away, like real shadows.",
    ),
    (
        ClassName::Lighting,
        "AmbientOcclusionIntensity",
        "How strongly ambient occlusion darkens the ambient and sky light in corners and creases between parts, from 0 (not at all) to 2. 1 is normal. It's drawn only where the player's graphics settings turn ambient occlusion on, and never darkens sunlight, lamps or glowing parts.",
    ),
    (
        ClassName::Lighting,
        "GroundFromWorld",
        "If true, the light bounced up off the ground comes from the ground round the camera, what's really drawn there (grass, a road, sand), instead of GroundColor, so a wall in the shade over a lawn is lit as brightly and warmly as the lawn makes it. It changes over a couple of seconds as the camera moves from one ground to another. It needs SkyOcclusion's grid round the camera; without it, or until enough of the ground is known, GroundColor is used. Off for worlds made before it; new projects turn it on.",
    ),
    (
        ClassName::Lighting,
        "RoomBounce",
        "If true (the default), the daylight that comes into a room through its windows and doors, and the light of the lamps in it, bounces round the room off its walls, floor and ceiling, as bright and as coloured as they're drawn, so a room with a window isn't black inside with ray traced GI off. It's worked out on SkyOcclusion's grid round the camera; ray traced GI and light probe volumes light a room in its place where they're on. Turn it off for the older, darker rooms.",
    ),
    (
        ClassName::Lighting,
        "SkyOcclusion",
        "If true (the default), the sky's light is dimmed under roofs and floors, so rooms are darker than the open street instead of lit as if they had no ceiling. Lit rooms still get their light from lamps, light probe volumes and ray traced GI. Turn it off for the older look.",
    ),
    (
        ClassName::Lighting,
        "SkyTopColor",
        "The sky's color straight up.",
    ),
    (
        ClassName::Lighting,
        "SkyHorizonColor",
        "The sky's color at the horizon.",
    ),
    (
        ClassName::Lighting,
        "GroundColor",
        "The color of the ground below the horizon, as the sky and reflections see it.",
    ),
    (
        ClassName::Lighting,
        "EnvironmentIntensity",
        "How strongly the sky lights and is reflected by parts. 0 turns it off.",
    ),
    (
        ClassName::Lighting,
        "SkyImage",
        "A picture of the whole sky, such as \"assets/sky/noon.hdr\", shown behind the world and reflected by parts in place of the sky colors, with its light on everything. A Radiance .hdr file keeps the sun brighter than white; a PNG or JPEG also works. It wraps once around the world, its middle toward -Z and top straight up. Empty for the sky colors. Only drawn where the player's graphics settings have reflection quality above Low.",
    ),
    (
        ClassName::Lighting,
        "FogColor",
        "The color far things fade into with distance fog (FogStart to FogEnd). Not used while Lighting has an Atmosphere, whose fog takes the sky's color.",
    ),
    (
        ClassName::Lighting,
        "FogStart",
        "How many units from the camera distance fog starts. Nearer is clear.",
    ),
    (
        ClassName::Lighting,
        "FogEnd",
        "How many units from the camera everything is FogColor, including the sky. The default, 100000, is further than anything is seen, so there's no fog. An Atmosphere's fog takes its place.",
    ),
    (
        ClassName::Lighting,
        "ClockTime",
        "The time of day in hours, from 0 to 24 (25 becomes 1). The sun rises due east at 6, is highest at 12 and sets due west at 18; the moon, opposite it, lights the night, when the stars come out. Worlds made before it existed start at about 10.27, where their sun always was.",
    ),
    (
        ClassName::Lighting,
        "GeographicLatitude",
        "How far north of the equator the world is, in degrees (negative is south). The noon sun stands this far from straight up, toward +Z north of the equator.",
    ),
    (
        ClassName::Lighting,
        "SunMode",
        "How the sun is placed. Simple (the default): an equinox day, rising due east at 6 and setting due west at 18, from ClockTime and GeographicLatitude only. Geographic: the real sun for Date, ClockTime on the TimeZone's clock, GeographicLatitude and GeographicLongitude (NOAA's solar calculator), with north NorthOffset degrees from -Z.",
    ),
    (
        ClassName::Lighting,
        "Moonlight",
        "How bright the night is. Bright (the default, as worlds made before it had): a strong full moon, a twentieth of the sun, so automatic exposure makes a moonlit night look like a dim day. Natural (new projects): a full moon about nine stops under the sun, so night reads as night, dusk falls over about 45 minutes after sunset, and lamps and lit windows win. Moonless: no moon, only a faint starlit sky, so it's near black outdoors and a player needs lamps or a flashlight to move about. The moon is always full and opposite the sun.",
    ),
    (
        ClassName::Lighting,
        "GeographicLongitude",
        "How far east of Greenwich the world is, in degrees (negative is west). Used when SunMode is Geographic.",
    ),
    (
        ClassName::Lighting,
        "Date",
        "The day the sun is worked out for, as \"YYYY-MM-DD\" (such as \"2026-06-21\"). Used when SunMode is Geographic; a date that doesn't read counts as 2026-03-20.",
    ),
    (
        ClassName::Lighting,
        "TimeZone",
        "How many hours ClockTime is ahead of UTC (New York in winter is -5, in summer -4). Used when SunMode is Geographic.",
    ),
    (
        ClassName::Lighting,
        "NorthOffset",
        "Which way north is: degrees from -Z, clockwise seen from above (90 puts north along +X). Used when SunMode is Geographic.",
    ),
    (
        ClassName::Lighting,
        "SunDeclination",
        "How far north of the equator the sun stands, in degrees, when SunMode is Simple: 0 (the default) is the equinox day, rising at 6 and setting at 18; about +23.4 is June's, when north of the equator days are longer and the noon sun higher. A Climate with SeasonalDaylight sets it as the year goes.",
    ),
    (
        ClassName::Lighting,
        "LightUnits",
        "How lights are set. Artistic (the default): lamps by Brightness and the sun at its own strength. Physical: lamps by Lumens and the sun by SunIlluminance, so the editor's Illuminance view reads true lux everywhere, and a lamp is as dim next to the sun as a real one (use the camera's exposure indoors).",
    ),
    (
        ClassName::Lighting,
        "SunIlluminance",
        "The sun's light overhead on a clear day, in lux, when LightUnits is Physical: 100000 (the default) is a high summer sun and draws the sun as Artistic does.",
    ),
    (
        ClassName::Lighting,
        "PostProcessingEnabled",
        "If false, the scene is drawn with no tone mapping or bloom.",
    ),
    (
        ClassName::Lighting,
        "Exposure",
        "Brightens or darkens the whole image before tone mapping. 1 is neutral. Not used while AutoExposure is on.",
    ),
    (
        ClassName::Lighting,
        "AutoExposure",
        "If true, the picture brightens in the dark and darkens in bright light, as an eye does. New projects start with it on; worlds saved without it keep it off.",
    ),
    (
        ClassName::Lighting,
        "ExposureCompensation",
        "With AutoExposure on: stops added to the exposure it picks. 1 is twice as bright, -1 half (0 by default).",
    ),
    (
        ClassName::Lighting,
        "MinExposure",
        "With AutoExposure on: how far it may darken a bright scene, in stops (-2 by default; 0 never darkens).",
    ),
    (
        ClassName::Lighting,
        "MaxExposure",
        "With AutoExposure on: how far it may brighten a dark scene, in stops (2 by default; 0 never brightens).",
    ),
    (
        ClassName::Lighting,
        "ExposureAdaptationSpeed",
        "With AutoExposure on: how quickly it follows a change of light. 1 adapts mostly in a second; higher is faster (1.5 by default).",
    ),
    (
        ClassName::Lighting,
        "ExposureBrightenSpeed",
        "With AutoExposure on: how quickly it brightens when the light falls (walking from a bright street into a forest or a room), in the same measure as ExposureAdaptationSpeed. 0 (the default) brightens at ExposureAdaptationSpeed; lower is slower, as an eye adapts to the dark.",
    ),
    (
        ClassName::Lighting,
        "ExposureDarkKeep",
        "With AutoExposure on: the share of a dark scene's darkness it keeps, 0 to 1. 0 (the default) brightens every dark scene to the same level; 0.5 brightens a scene two stops too dark by one, so rooms and deep forest stay darker than the open street.",
    ),
    (
        ClassName::Lighting,
        "LocalExposure",
        "With AutoExposure on: how much of the gap between the picture's bright and dark areas it evens out, 0 to 1, as an eye or a camera's local tone mapping does. 0 (the default) exposes the whole picture alike; 0.5 brings an area four stops brighter than the picture's mean two stops down and one four stops darker two stops up, each keeping its own detail, so bright snow beside a dark wood at night shows both.",
    ),
    (
        ClassName::Lighting,
        "AutoWhiteBalance",
        "With AutoExposure on: indoors, takes out some of the lamps' and the daylight's warmth or blue, as eyes and cameras adapt to the light they're in, so a white wall under a warm evening lamp looks warm white instead of orange. Only the warm-to-cool shift is metered (a green lawn or a red sofa doesn't count), from the parts of the picture near its usual brightness, at most 1.5 stops either way, and eased at ExposureAdaptationSpeed. It works only where RoomBounce finds the room the camera is in: outdoors, shade stays blue and a sunset gold. WhiteBalanceStrength says how much. Off for worlds made before it.",
    ),
    (
        ClassName::Lighting,
        "WhiteBalanceStrength",
        "With AutoWhiteBalance on: how much of the light's warmth or blue it takes out indoors, 0 (none) to 1 (all, up to 1.5 stops either way). Low values keep the blue of shade and the gold of sunset, gentler; 0.5 is the default.",
    ),
    (
        ClassName::Lighting,
        "ToneMapping",
        "The curve that turns bright light into colors a screen can show. Classic (worlds made before it existed) keeps colors under 0.6 as they are and flattens brighter ones; Neutral (new worlds) keeps colors close to how they were picked and rolls highlights off without changing their hue; Filmic adds contrast for a cinematic look; AgX (as in Blender) is gentler over a wider range of light and takes very bright colors toward white instead of neon or clipped.",
    ),
    (
        ClassName::Lighting,
        "BloomEnabled",
        "If false, bright parts don't glow.",
    ),
    (
        ClassName::Lighting,
        "BloomIntensity",
        "How strong the glow around bright parts is.",
    ),
    (
        ClassName::Lighting,
        "BloomThreshold",
        "How bright a pixel must be before it glows.",
    ),
    (
        ClassName::PointLight,
        "Enabled",
        "If false, the light is off.",
    ),
    (ClassName::PointLight, "Color", "The light's color."),
    (
        ClassName::PointLight,
        "Brightness",
        "How bright the light is, when Lighting's LightUnits is Artistic (the default). 1 is a modest lamp next to the sun's 3, far brighter than a real one.",
    ),
    (
        ClassName::PointLight,
        "Lumens",
        "How much light it gives off in lumens (shining the same every way), used in place of Brightness when Lighting's LightUnits is Physical. A 60 watt bulb is about 800.",
    ),
    (
        ClassName::PointLight,
        "Temperature",
        "Its color temperature in kelvin, tinting Color: 6500 (the default) is white, lower is warmer (a household bulb is about 2700, a candle 1900), higher is cooler (a clear sky is over 10000). Kept from 1000 to 20000.",
    ),
    (
        ClassName::PointLight,
        "SitsOnPart",
        "Inside a part: true (the default), it shines from just above the part; false, from its own Position and Orientation, an offset on the part as an Attachment's, so it keeps its place there and moves with the part. Unused when it isn't in a part.",
    ),
    (
        ClassName::PointLight,
        "Range",
        "How far the light reaches, in units.",
    ),
    (
        ClassName::PointLight,
        "Shadows",
        "If true, parts around the light cast shadows on every side of it. Only the few point lights nearest the camera do, as the graphics settings allow.",
    ),
    (
        ClassName::PointLight,
        "ShadowStart",
        "Units from the light before anything casts its shadows, every way, in both shadow maps and ray traced shadows. Set it to the size of a fixture the light sits inside, such as a lantern's frame, so the fixture doesn't throw its own shadow across the room. 0 (the default) keeps nothing out but the light's own part, if it's in one.",
    ),
    (
        ClassName::PointLight,
        "SourceRadius",
        "How big the light's bulb is: its radius in units. 0 (the default) shines from a single point. Bigger spreads shiny surfaces' highlights into the bulb's round reflection, softens ray traced shadows' edges (where the graphics settings have soft shadows) and wraps its light a little round what it shines on.",
    ),
    (
        ClassName::SpotLight,
        "Enabled",
        "If false, the light is off.",
    ),
    (ClassName::SpotLight, "Color", "The light's color."),
    (
        ClassName::SpotLight,
        "Brightness",
        "How bright the light is, when Lighting's LightUnits is Artistic (the default). 1 is a modest lamp next to the sun's 3, far brighter than a real one.",
    ),
    (
        ClassName::SpotLight,
        "Lumens",
        "How much light it gives off in lumens (counted as the point light its cone is cut from, so a narrower cone is no brighter), used in place of Brightness when Lighting's LightUnits is Physical. A 60 watt bulb is about 800.",
    ),
    (
        ClassName::SpotLight,
        "Temperature",
        "Its color temperature in kelvin, tinting Color: 6500 (the default) is white, lower is warmer (a household bulb is about 2700, a candle 1900), higher is cooler (a clear sky is over 10000). Kept from 1000 to 20000.",
    ),
    (
        ClassName::SpotLight,
        "SitsOnPart",
        "Inside a part: true (the default), it shines from just above the part; false, from its own Position and Orientation, an offset on the part as an Attachment's, so it keeps its place there and moves with the part. Unused when it isn't in a part.",
    ),
    (
        ClassName::SpotLight,
        "Range",
        "How far the light reaches, in units.",
    ),
    (
        ClassName::SpotLight,
        "Angle",
        "The full width of the cone, in degrees.",
    ),
    (
        ClassName::SpotLight,
        "ConeSoftness",
        "How much of the cone, from its edge in, fades out: 0 is a hard edge, 1 fades all the way from the middle. 0.2 (the default) fades the outer fifth. The editor's inner cone handle shows where the fade starts.",
    ),
    (
        ClassName::SpotLight,
        "Direction",
        "The way the beam points, relative to the parent part (or to its own Orientation when it isn't in a part).",
    ),
    (
        ClassName::SpotLight,
        "Shadows",
        "If true, parts in the beam cast shadows. Only the few spot lights nearest the camera do, as the graphics settings allow.",
    ),
    (
        ClassName::SpotLight,
        "ShadowStart",
        "Units from the light before anything casts its shadows, every way, in both shadow maps and ray traced shadows. Set it to the size of a fixture the light sits inside, such as a lantern's frame, so the fixture doesn't throw its own shadow across the room. 0 (the default) keeps nothing out but the light's own part, if it's in one.",
    ),
    (
        ClassName::SpotLight,
        "SourceRadius",
        "How big the light's bulb is: its radius in units. 0 (the default) shines from a single point. Bigger spreads shiny surfaces' highlights into the bulb's round reflection, softens ray traced shadows' edges (where the graphics settings have soft shadows) and wraps its light a little round what it shines on.",
    ),
    (
        ClassName::PointLight,
        "Position",
        "Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.",
    ),
    (
        ClassName::PointLight,
        "Orientation",
        "How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.",
    ),
    (
        ClassName::SpotLight,
        "Position",
        "Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.",
    ),
    (
        ClassName::SpotLight,
        "Orientation",
        "How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.",
    ),
    (
        ClassName::RectLight,
        "Position",
        "Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.",
    ),
    (
        ClassName::RectLight,
        "Orientation",
        "How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.",
    ),
    (
        ClassName::ParticleEmitter,
        "Position",
        "Where it is in the world when it isn't inside a part, in units. Inside a part it works from the part and this isn't used.",
    ),
    (
        ClassName::ParticleEmitter,
        "Orientation",
        "How it's turned when it isn't inside a part, in degrees, as a part's Orientation. Inside a part it turns with the part.",
    ),
    (
        ClassName::RectLight,
        "Enabled",
        "If false, the light is off.",
    ),
    (ClassName::RectLight, "Color", "The light's color."),
    (
        ClassName::RectLight,
        "Brightness",
        "How bright the light is, when Lighting's LightUnits is Artistic (the default). 1 is a modest lamp next to the sun's 3, far brighter than a real one. From afar it lights as a PointLight of the same Brightness does; up close its light is spread over its whole rectangle, so a bigger one is gentler near it, as a window is, and shiny surfaces reflect its whole shape.",
    ),
    (
        ClassName::RectLight,
        "Lumens",
        "How much light it gives off in lumens (all out of its front), used in place of Brightness when Lighting's LightUnits is Physical. A 60 watt bulb is about 800.",
    ),
    (
        ClassName::RectLight,
        "Temperature",
        "Its color temperature in kelvin, tinting Color: 6500 (the default) is white, lower is warmer (a household bulb is about 2700, a candle 1900), higher is cooler (a clear sky is over 10000). Kept from 1000 to 20000.",
    ),
    (
        ClassName::RectLight,
        "SitsOnPart",
        "Inside a part: true (the default), it shines from just above the part (from the face it looks out of); false, from its own Position and Orientation, an offset on the part as an Attachment's, so it keeps its place there and moves with the part. Unused when it isn't in a part.",
    ),
    (
        ClassName::RectLight,
        "Range",
        "How far the light reaches, in units.",
    ),
    (
        ClassName::RectLight,
        "Width",
        "How wide the rectangle the light shines from is, in units.",
    ),
    (
        ClassName::RectLight,
        "Height",
        "How tall the rectangle the light shines from is, in units.",
    ),
    (
        ClassName::RectLight,
        "Direction",
        "The way the rectangle's front faces, relative to the parent part (or to its own Orientation when it isn't in a part).",
    ),
    (
        ClassName::RectLight,
        "Shadows",
        "If true, parts in front of it cast shadows. Only the few lights nearest the camera do, as the graphics settings allow.",
    ),
    (
        ClassName::RectLight,
        "ShadowStart",
        "Units from the light before anything casts its shadows, every way, in both shadow maps and ray traced shadows. Set it to the size of a fixture the light sits inside, such as a lantern's frame, so the fixture doesn't throw its own shadow across the room. 0 (the default) keeps nothing out but the light's own part, if it's in one.",
    ),
    (
        ClassName::ReflectionProbe,
        "Bake",
        "The bake the editor saved for it (Lighting > Bake Probes), such as \"assets/probes/Hall.probe.hdr\". Empty, or a file that's missing, reflects the sky instead.",
    ),
    (
        ClassName::ReflectionProbe,
        "BlendDistance",
        "How far inside the part's faces, in units, its reflection fades in from what's around it. Inserted into a part, it starts at an eighth of the box's narrower side (2 to 32). Keep it short (1 to 2) for a room whose box ends at its walls, so what's outside doesn't show in them; outdoors, where the sky is reflected all round, make it long (about a fifth of the box) so its edge doesn't show as a line across wet ground.",
    ),
    (
        ClassName::LightProbeVolume,
        "Bake",
        "The bake the editor saved for it (Lighting > Bake Probes), such as \"assets/probes/Hall.lightprobes.json\". Empty, or a file that's missing, leaves the sky's light instead.",
    ),
    (
        ClassName::LightProbeVolume,
        "Spacing",
        "About how many units apart its probes stand along each side of the part (at most 16 probes a side). Bake again after changing it.",
    ),
    (
        ClassName::LightProbeVolume,
        "BlendDistance",
        "How far inside the part's faces, in units, its light fades in from what's around it. Inserted into a part, it starts at an eighth of the box's narrower side (2 to 32). Keep it short (1 to 2) for a room whose box ends at its walls, so the light outside doesn't leak in; outdoors, where the sky lights what's around it, make it long (about 2.5 times Spacing) so its edge doesn't show as a straight line across the ground.",
    ),
    (
        ClassName::Atmosphere,
        "Density",
        "How thick the air is, from 0 (none: a black sky and a white sun, and no fog) to 1. 0.395 is Earth's: its fog hides half of what's 500 units away at ground level.",
    ),
    (
        ClassName::Atmosphere,
        "Offset",
        "How high above the ground the sky is seen from, from 0 to 1 (one height of the air up, where the sky above darkens). The fog is thickest at the bottom of the air and thins with height, every 50 units by about a third; Offset lifts the world above that bottom (by 250 units at 1), so the fog thins.",
    ),
    (
        ClassName::Atmosphere,
        "Color",
        "Tints the whole sky. The default gray leaves it as the air scatters it.",
    ),
    (
        ClassName::Atmosphere,
        "Decay",
        "Tints the sky away from the sun. The default blue-gray leaves it as the air scatters it.",
    ),
    (
        ClassName::Atmosphere,
        "Glare",
        "Brightens the glow around the sun, from 0 to 10, and tightens its glow in the fog.",
    ),
    (
        ClassName::Atmosphere,
        "Haze",
        "Adds dust and haze to the air, from 0 to 10: a paler horizon, a wider glow around the sun, a dimmer, redder sun, and thicker fog (1 + Haze times as thick).",
    ),
    (
        ClassName::Atmosphere,
        "AerialPerspective",
        "How thick the air between the camera and what it sees is, from 0 (none) to 10: far things fade into the sky's own colors, bluer and paler the further they are, until they melt into the sky behind them; under overcast clouds they fade into gray. 0.5 by default.",
    ),
    (
        ClassName::Atmosphere,
        "NightGlow",
        "Light from a town or a lit shore below, cast up onto the air low in the sky round the horizon (light pollution): the color at the horizon, fading out about 7 degrees up. Black (the default) adds none. At night a dim warm gray lifts the horizon, so far buildings stand out dark against it and the sea's horizon melts into the sky.",
    ),
    (
        ClassName::Atmosphere,
        "SunsetWarmth",
        "How deep the sun's color and the sky round it go as the sun nears the horizon, from 0 (a white sun at any height) to 2 (a deep red one); 1, the default, is as the air makes them. The sun is as bright either way.",
    ),
    (
        ClassName::Atmosphere,
        "SunsetTint",
        "Tints the sun's light as it sets: none while it stands over 30 degrees up, all of it from about 6 degrees down to the horizon. White (the default) leaves it as it is.",
    ),
    (
        ClassName::Atmosphere,
        "FogDensity",
        "How many times thicker the height fog is than Density and Haze make it, from 0 (no fog, the sky kept) to 100, leaving the sky and the sun's color as they are. 1 by default.",
    ),
    (
        ClassName::Atmosphere,
        "FogHeight",
        "The height in units (world Y) at and below which the fog is thickest; above it, it thins by FogFalloff. Offset lowers it further, by up to 250 units. 0 by default.",
    ),
    (
        ClassName::Atmosphere,
        "FogFalloff",
        "How many units above FogHeight the fog thins by about two thirds (e): small values keep it low to the ground as a mist, large ones spread it up the sky. 50 by default, at least 0.1.",
    ),
    (
        ClassName::Atmosphere,
        "FogStart",
        "How many units from the camera the fog starts: nearer is clear of it, so the foreground keeps its contrast. 0 by default.",
    ),
    (
        ClassName::Clouds,
        "Cover",
        "How much of the sky is cloud, from 0 (a clear sky) to 1 (overcast).",
    ),
    (
        ClassName::Clouds,
        "Density",
        "How thick the clouds are, from 0 (none) to 1: thicker clouds are whiter on top, darker underneath, and cast deeper shadows.",
    ),
    (
        ClassName::Clouds,
        "Color",
        "The clouds' own color, which the sun and sky light. White by default.",
    ),
    (
        ClassName::Clouds,
        "Speed",
        "How fast the clouds drift on their own, in units a second (20 by default; 0 to hold them still). world.GlobalWind adds to it. Their shadows move with them.",
    ),
    (
        ClassName::Clouds,
        "Direction",
        "Which way the clouds drift on their own, in degrees turned from +X (east, 0) toward +Z (south, 90).",
    ),
    (
        ClassName::OutlineEffect,
        "Enabled",
        "Whether the lines are drawn. Off (or with no OutlineEffect in Lighting) they cost nothing.",
    ),
    (
        ClassName::OutlineEffect,
        "Color",
        "The lines' color. Black by default.",
    ),
    (
        ClassName::OutlineEffect,
        "Thickness",
        "How thick the lines are, in pixels of a view 1080 pixels tall (1 by default), scaled with the view's height and never under one pixel.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Enabled",
        "Whether it changes the picture. Off (or with no ColorCorrectionEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Brightness",
        "Added to every color channel, from -1 (black) to 1 (white). 0 by default.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Contrast",
        "Above 0 spreads colors away from mid-gray; below it squeezes them toward it, down to -1 (flat gray). 0 by default.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Saturation",
        "Above 0 makes colors more vivid; below it grays them, down to -1 (black and white). 0 by default.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "TintColor",
        "Multiplies every color. White (the default) changes nothing.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "ShadowTint",
        "Split toning: tints the dark colors, keeping their brightness (a pale blue cools the shadows). White (the default) changes nothing.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "HighlightTint",
        "Split toning: tints the light colors, keeping their brightness. White (the default) changes nothing.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Balance",
        "Where ShadowTint gives way to HighlightTint, from -1 (more of the picture takes the shadow tint) to 1 (more takes the highlight tint). 0 by default.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Curve",
        "An S-curve on each color channel, from -1 to 1: above 0 it deepens what's darker than CurvePivot and lifts what's lighter, easing into black and white without clipping; below 0 it flattens colors toward the pivot. 0 (the default) changes nothing.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "CurvePivot",
        "The shade, from 0 (black) to 1 (white), that Curve turns about and keeps. 0.5 by default.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "LookupTable",
        "A lookup table in the project every color is looked up in: a .cube file, or a strip image of N squares of N × N pixels side by side (such as 256 × 16). \"\" for none.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Posterize",
        "How many levels each color channel is cut down to, 2 or more, for a flat, poster look. 0 (the default) leaves them smooth.",
    ),
    (
        ClassName::ColorCorrectionEffect,
        "Palette",
        "An image in the project whose colors (up to 64) every pixel is snapped to the nearest of, for a retro look. \"\" for none.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "Enabled",
        "Whether it blurs anything. Off (or with no DepthOfFieldEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "FocusDistance",
        "How far from the camera, in units, the middle of what's sharp is (20 by default). Not used while AutoFocus is on.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "InFocusRadius",
        "How far either side of FocusDistance stays sharp, in units (10 by default).",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "NearIntensity",
        "How blurred what's nearer than the sharp range gets, from 0 (not at all) to 1, growing toward the camera. 0.75 by default.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "FarIntensity",
        "How blurred what's farther than the sharp range gets, from 0 (not at all) to 1, reached at twice the sharp range's far edge, the sky included. 0.75 by default.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "ApertureBlades",
        "The shape a small bright light takes when it's blurred (bokeh), as a real lens's iris makes it: 0 round, or the number of blades, 3 to 12 (6 draws hexagons). 0 by default.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "BladeRotation",
        "How far the ApertureBlades' shape is turned, in degrees. 0 by default.",
    ),
    (
        ClassName::DepthOfFieldEffect,
        "AutoFocus",
        "If true, the camera focuses by itself on whatever is in the middle of the view, easing to it in a fraction of a second as a real camera's focus does, and FocusDistance isn't used. InFocusRadius and the intensities still say how much stays sharp around it. False by default.",
    ),
    (
        ClassName::VignetteEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no VignetteEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::VignetteEffect,
        "Intensity",
        "How much of Color the corners take, from 0 to 1 (0.5 by default).",
    ),
    (
        ClassName::VignetteEffect,
        "Size",
        "Where the darkening starts, from the middle (0) to the corners (1). 0.5 by default.",
    ),
    (
        ClassName::VignetteEffect,
        "Color",
        "What the corners turn toward. Black by default.",
    ),
    (
        ClassName::FilmGrainEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no FilmGrainEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::FilmGrainEffect,
        "Intensity",
        "How strong the noise is, from 0 to 1 (0.3 by default).",
    ),
    (
        ClassName::FilmGrainEffect,
        "Size",
        "Each grain's size, in pixels of a view 1080 pixels tall (1 by default), scaled with the view's height and never under one pixel.",
    ),
    (
        ClassName::ChromaticAberrationEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no ChromaticAberrationEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::ChromaticAberrationEffect,
        "Intensity",
        "How far red and blue drift apart toward the picture's edges: 1 parts them by 1% of its width at the left and right edges, and nothing in the middle. 0.5 by default.",
    ),
    (
        ClassName::SharpenEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no SharpenEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::SharpenEffect,
        "Intensity",
        "How much crisper the edges between colors get, from 0 (no change) to 1 (strong). 0.5 by default.",
    ),
    (
        ClassName::SunRaysEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no SunRaysEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::SunRaysEffect,
        "Intensity",
        "How bright the shafts are, from 0 (none) to 1 (strong). 0.25 by default.",
    ),
    (
        ClassName::SunRaysEffect,
        "Spread",
        "How far the shafts reach from the sun across the picture, from 0 (a glow around it) to 1 (the whole way across). 0.5 by default.",
    ),
    (
        ClassName::LensFlareEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no LensFlareEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::LensFlareEffect,
        "Intensity",
        "How bright the ghosts and halo are, from 0 (none) to 1 (strong). 0.3 by default.",
    ),
    (
        ClassName::LensFlareEffect,
        "Dirt",
        "How brightly smudges on the lens light up around bright lights, from 0 (a clean lens) to 1. 0 by default.",
    ),
    (
        ClassName::MotionBlurEffect,
        "Enabled",
        "Whether it's drawn. Off (or with no MotionBlurEffect in Lighting) it costs nothing.",
    ),
    (
        ClassName::MotionBlurEffect,
        "Intensity",
        "How much of the way something moved across the view in a frame it streaks over, from 0 (none) to 1 (all of it, a shutter open the whole frame). 0.5 by default. Streaks are at most 1/18 of the view's height long.",
    ),
    (
        ClassName::MotionBlurEffect,
        "CameraBlur",
        "How much the camera's own turning and moving streaks the view, from 0 to 1 (the default). At 0 only what moves in the world streaks (moving parts, characters, vehicles, plants in the wind), and the world stays sharp however fast the view turns, as many games offer for players who find full motion blur too much. Something the camera follows, or that moves with it, such as a held tool, stays sharp at any setting.",
    ),
    (
        ClassName::Weather,
        "Enabled",
        "Turns the weather system on or off (true by default). When false, precipitation stops and surfaces dry and clear over TransitionTime.",
    ),
    (
        ClassName::Weather,
        "Precipitation",
        "What falls around the camera (`Enum.Precipitation`): None, Rain (the default), Snow or Sleet. Rain wets surfaces as it falls, up to its Intensity; snow covers the ones facing up; sleet (rain with wet flakes that don't settle) wets them.",
    ),
    (
        ClassName::Weather,
        "Intensity",
        "How hard the rain or snow falls, from 0 to 1 (0.5 by default): more drops, and wetter or deeper on the ground.",
    ),
    (
        ClassName::Weather,
        "Wetness",
        "How wet surfaces are whatever is falling, from 0 (dry, the default) to 1 (soaked): darker and glossier, with puddles on level ground from 0.35. Rain wets them at least as much as its Intensity, and while it falls its drops ring the puddles and splash on solid surfaces.",
    ),
    (
        ClassName::Weather,
        "SnowCover",
        "How much snow lies on surfaces facing up whatever is falling, from 0 (none, the default) to 1: light cover lies in patches, more whitens flat tops fully and reaches further down slopes. Walls stay bare; plants are capped with it. Falling snow covers them at least as much as its Intensity.",
    ),
    (
        ClassName::Weather,
        "SnowThickness",
        "How deep the snow lies, in units, from 0 to 2 (0.35 by default): snow on terrain rises that far (in drifts a little deeper and shallower), burying the foot of whatever stands on the ground, and footprints press that deep into it.",
    ),
    (
        ClassName::Weather,
        "OpenSnowShare",
        "The share of SnowThickness that lies in the open, from 0 to 1 (1 by default). A Climate sets it from its snow depths.",
    ),
    (
        ClassName::Weather,
        "CanopySnowShare",
        "The share of SnowThickness that lies under a whole canopy of crowns, from 0 to 1 (0.35 by default: the crowns catch the rest). A Climate sets it from its snow depths, so the shade's snow outlasts the open's in spring.",
    ),
    (
        ClassName::Weather,
        "Icicles",
        "How long the icicles hanging from the eaves of roofs are, from 0 (none, the default) to 1 (up to about 1.4 units). They hang wherever a roof's edge stands well over the ground beside it near the camera. A Climate grows them while roof snow melts in sunny frost and melts them in a thaw, when they drip.",
    ),
    (
        ClassName::Weather,
        "Lightning",
        "How often lightning flashes, from 0 (never, the default) to 1: the chance of a flash every 2.6 seconds. A flash is two or three strokes within half a second from somewhere in the clouds; it lights what's open to the sky (a tenth as much under a roof or in an interior) and glows inside the cloud round it. It needs no rain, but only shows in the sky where there are Clouds.",
    ),
    (
        ClassName::Weather,
        "TransitionTime",
        "Seconds a change takes to ease in (10 by default): rain starting and stopping, surfaces wetting and drying, snow settling and melting. 0 changes at once.",
    ),
    (
        ClassName::Weather,
        "OcclusionEnabled",
        "When true (the default), rain and snow are occluded by solid roofs and geometry, and sheltered interior surfaces stay dry and bare.",
    ),
    (
        ClassName::Weather,
        "FootprintsEnabled",
        "When true (the default), moving characters and objects press dynamic footprints and trails into snow-covered ground.",
    ),
    (
        ClassName::Weather,
        "FootprintFadeTime",
        "Seconds a snow footprint or trail takes to fill back in (30 by default).",
    ),
    (
        ClassName::Weather,
        "SnowSlowdown",
        "0 to 1: the share of its speed a character loses wading through snow up to its thighs (0.6 by default). Shallower snow slows it less, and snow below its ankle or a roof over it not at all; a controller's SnowSpeedScale says how much of this it feels.",
    ),
    (
        ClassName::Weather,
        "SurfaceMask",
        "Manual interior/exterior surface mask cells painted in the editor (format: \"x,z:I;x,z:E\"). Overrides automatic sky-visibility detection.",
    ),
    (
        ClassName::ParticleEmitter,
        "Enabled",
        "If false, it stops giving off particles; those already out live on.",
    ),
    (
        ClassName::Animator,
        "StateMachine",
        "The state machine file it plays on its parent, inside the project folder, such as \"assets/animations/hero/hero.statemachine.json\". Empty plays only the AnimationTracks loaded on it. The Animator tab makes and edits them.",
    ),
    (
        ClassName::Animator,
        "Enabled",
        "If false, everything it animates holds still: the animator stops moving on.",
    ),
    (
        ClassName::Animator,
        "Speed",
        "Plays everything this many times as fast (1 is normal, 0 pauses).",
    ),
    (
        ClassName::Sequence,
        "SequenceId",
        "The sequence file inside the project folder, such as \"assets/sequences/Intro.sequence.json\".",
    ),
    (
        ClassName::Sequence,
        "AutoPlay",
        "If true, it plays when the game starts.",
    ),
    (
        ClassName::Sequence,
        "Skippable",
        "If true, the Menu action (Escape, or Start on a controller) jumps it to its end while it plays: what it keys is left at its last values and Completed fires once.",
    ),
    (
        ClassName::Sequence,
        "LockPlayerInput",
        "If true, the character doesn't move and scripts and prompts get no presses from the player while it plays or is paused. Control comes back when it ends or stops.",
    ),
    (
        ClassName::Animation,
        "Clip",
        "The clip file inside the project folder, such as \"assets/animations/Door/Open.anim.json\".",
    ),
    (
        ClassName::Animation,
        "AutoPlay",
        "If true, the Animator on the same parent plays it by itself when the game starts.",
    ),
    (
        ClassName::Animation,
        "Enabled",
        "If false, playback pauses at its current time; set true to continue.",
    ),
    (
        ClassName::Animation,
        "Speed",
        "Plays the clip this many times as fast (1 is normal, 0 pauses).",
    ),
    (
        ClassName::Animation,
        "Looped",
        "If true, playback repeats instead of firing Completed at the end.",
    ),
    (
        ClassName::ParticleEmitter,
        "ParticleType",
        "The built-in picture each particle shows: Circle, Spark, Smoke, Fire, Star or Magic. Texture, if set, is used instead.",
    ),
    (
        ClassName::ParticleEmitter,
        "Texture",
        "An image file inside the project folder each particle shows instead of ParticleType, such as \"assets/particles/spark_01.png\" (Kenney's free Particle Pack works well). Its alpha is the shape; it's tinted by Color.",
    ),
    (
        ClassName::ParticleEmitter,
        "Rate",
        "How many particles a second it gives off while Enabled.",
    ),
    (
        ClassName::ParticleEmitter,
        "Lifetime",
        "How many seconds each particle lives (each one a little more or less).",
    ),
    (
        ClassName::ParticleEmitter,
        "Speed",
        "How fast particles leave, in units a second, along Direction.",
    ),
    (
        ClassName::ParticleEmitter,
        "Direction",
        "The way particles leave, relative to the parent part (up by default).",
    ),
    (
        ClassName::ParticleEmitter,
        "SpreadAngle",
        "How wide the cone particles leave in is, in degrees: 0 is a straight line, 360 every way.",
    ),
    (
        ClassName::ParticleEmitter,
        "Acceleration",
        "Added to every particle's speed each second, in world units (gravity is Vector3.new(0, -196.2, 0)).",
    ),
    (
        ClassName::ParticleEmitter,
        "Drag",
        "How quickly particles slow down: 0 never, higher sooner.",
    ),
    (
        ClassName::ParticleEmitter,
        "WindAffectsDrag",
        "If true, Drag slows particles toward world.GlobalWind instead of to a stop, so the wind carries them. Needs a Drag above 0.",
    ),
    (
        ClassName::ParticleEmitter,
        "Size",
        "How many units across a particle is when it's born.",
    ),
    (
        ClassName::ParticleEmitter,
        "SizeEnd",
        "How many units across a particle is when it dies; it grows or shrinks smoothly.",
    ),
    (
        ClassName::ParticleEmitter,
        "Color",
        "A particle's color when it's born. It tints the picture.",
    ),
    (
        ClassName::ParticleEmitter,
        "ColorEnd",
        "A particle's color when it dies; it fades smoothly from Color.",
    ),
    (
        ClassName::ParticleEmitter,
        "Transparency",
        "From 0 (solid) to 1 (invisible) when a particle is born.",
    ),
    (
        ClassName::ParticleEmitter,
        "TransparencyEnd",
        "From 0 (solid) to 1 (invisible) when a particle dies.",
    ),
    (
        ClassName::ParticleEmitter,
        "SizeOverLife",
        "A NumberSequence of units across over each particle's life, from birth (0) to death (1), in place of Size and SizeEnd. nil (the default) uses them.",
    ),
    (
        ClassName::ParticleEmitter,
        "ColorOverLife",
        "A ColorSequence over each particle's life, in place of Color and ColorEnd. nil (the default) uses them.",
    ),
    (
        ClassName::ParticleEmitter,
        "TransparencyOverLife",
        "A NumberSequence from 0 (solid) to 1 (invisible) over each particle's life, in place of Transparency and TransparencyEnd. nil (the default) uses them.",
    ),
    (
        ClassName::ParticleEmitter,
        "SpeedOverLife",
        "A NumberSequence that multiplies Speed over each particle's life, from birth (0) to death (1): how far it moves each moment, with Acceleration and Drag still acting on its velocity. Envelopes aren't used. nil (the default) keeps Speed.",
    ),
    (
        ClassName::ParticleEmitter,
        "Shape",
        "Where in the part particles are born: `Enum.ParticleEmitterShape.Box` (the default, the whole part), `Sphere` (the ball inside it), `Cylinder` (upright along the part's Y) or `Disc` (flat across its middle, facing its Y). A Box's particles head along Direction within SpreadAngle; the round shapes' head away from their middle (see ShapeInOut).",
    ),
    (
        ClassName::ParticleEmitter,
        "ShapeStyle",
        "`Enum.ParticleEmitterShapeStyle.Volume` (the default) gives off particles anywhere inside the Shape; `Surface` only on it: a box's faces, the sphere, a cylinder's round side or a disc's rim.",
    ),
    (
        ClassName::ParticleEmitter,
        "ShapeInOut",
        "Which way particles head from the Shape, within SpreadAngle: `Enum.ParticleEmitterShapeInOut.Outward` (the default: along Direction for a Box; away from the middle for a Sphere, and from the upright axis for a Cylinder or Disc), `Inward` (the other way) or `InAndOut` (either, at random).",
    ),
    (
        ClassName::ParticleEmitter,
        "VelocityInheritance",
        "How much of the part's own velocity each particle starts with, from 0 (none, the default) to 1 (all of it), so sparks from a moving car keep up with it.",
    ),
    (
        ClassName::ParticleEmitter,
        "Collides",
        "On, particles bounce off parts with CanCollide on and the ground (not off the emitter's own part, nor parts with CanCollide off), and come to rest on a floor. A big emitter moving its particles on the GPU lands them only on what the camera sees. Default false.",
    ),
    (
        ClassName::ParticleEmitter,
        "Bounce",
        "How much of a colliding particle's speed into a surface it keeps, back out of it: 0 lands dead, 1 bounces as high as it fell. Speed along the surface is kept. Default 0.5.",
    ),
    (
        ClassName::ParticleEmitter,
        "LifetimeLoss",
        "How much of its life a colliding particle loses each time it lands, from 0 (none, the default) to 1 (it dies where it lands).",
    ),
    (
        ClassName::ParticleEmitter,
        "EmitOn",
        "Inside another ParticleEmitter, `Enum.ParticleEmitterEmitOn.Birth`, `Death` or `Collision` makes this one a sub-emitter: while Enabled it gives off EmitCount particles where each of its parent's particles is born, dies or lands, heading out along its own Direction (turned by its Orientation), and nothing by its Rate. `Always` (the default) gives off as any emitter does.",
    ),
    (
        ClassName::ParticleEmitter,
        "EmitCount",
        "How many particles a sub-emitter (EmitOn Birth, Death or Collision) gives off at each of its parent's events. Default 10.",
    ),
    (
        ClassName::ParticleEmitter,
        "Bursts",
        "A NumberSequence of bursts while Enabled: each keypoint gives off Value particles (give or take Envelope) at its Time of every Duration seconds, over and over. Rate still adds its steady flow. A keypoint at time 1 is the next loop's start, so it gives off nothing: put that count at time 0. nil (the default) is no bursts.",
    ),
    (
        ClassName::ParticleEmitter,
        "Duration",
        "How long one loop of Bursts takes, in seconds (default 1, at least 0.05).",
    ),
    (
        ClassName::ParticleEmitter,
        "Rotation",
        "How far each particle is turned when it's born, in degrees.",
    ),
    (
        ClassName::ParticleEmitter,
        "FlipbookLayout",
        "Cuts the Texture into a grid of frames that each particle shows one at a time, read left to right, then top to bottom: `Enum.ParticleFlipbookLayout.Grid2x2`, `Grid4x4` or `Grid8x8` (4, 16 or 64 frames). `None` (the default) shows the whole Texture. The built-in ParticleType pictures have no frames, so it needs a Texture.",
    ),
    (
        ClassName::ParticleEmitter,
        "FlipbookMode",
        "Which frame a particle shows as it ages: `Enum.ParticleFlipbookMode.Loop` (the default: in order at FlipbookFramerate, then from the first again), `OneShot` (every frame once over its life, whatever the frame rate), `PingPong` (in order, then back) or `Random` (a frame at random, again at the frame rate).",
    ),
    (
        ClassName::ParticleEmitter,
        "FlipbookFramerate",
        "How many flipbook frames a second each particle moves on (default 1). OneShot ignores it.",
    ),
    (
        ClassName::ParticleEmitter,
        "FlipbookStartRandom",
        "When true, each particle starts on a frame of its own instead of the first (Loop and PingPong), so a puff of smoke doesn't animate in step.",
    ),
    (
        ClassName::ParticleEmitter,
        "RotSpeed",
        "How fast particles spin, in degrees a second.",
    ),
    (
        ClassName::ParticleEmitter,
        "LightEmission",
        "From 0 (particles paint over what's behind them, like smoke) to 1 (they add their light, like fire and sparks).",
    ),
    (
        ClassName::ParticleEmitter,
        "LightInfluence",
        "From 0 (particles keep their color whatever the hour) to 1 (they are lit by the sun, the sky and the ambient light, so dust and smoke go dark at night). Lamps and shadows don't count.",
    ),
    (
        ClassName::ParticleEmitter,
        "Brightness",
        "How brightly particles glow: 1 is their color as it is; higher values bloom.",
    ),
    (
        ClassName::Part,
        "Anchored",
        "If true, the part stays where it is. If false, it falls and collides with other parts.",
    ),
    (
        ClassName::Part,
        "Shape",
        "Block, Ball, Cylinder (along X), Wedge, Capsule (along X, with round ends) or CornerWedge (rising to a point over its back right corner).",
    ),
    (
        ClassName::Part,
        "Position",
        "Where the part's center is, in units. Setting it on an unanchored part teleports it and stops it moving.",
    ),
    (
        ClassName::Part,
        "Orientation",
        "Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.",
    ),
    (
        ClassName::Part,
        "Size",
        "The part's size in units along X, Y and Z.",
    ),
    (ClassName::Part, "Color", "The part's color."),
    (
        ClassName::Part,
        "Material",
        "Plastic, Metal, Glass (see-through) or Neon (glows). Setting it resets Metalness and Roughness.",
    ),
    (
        ClassName::Part,
        "MaterialVariant",
        "A material file in the project, such as \"assets/materials/brick.material.json\", drawn in place of Material, Metalness, Roughness and Emission; Color tints it and Transparency fades it. A SurfaceAppearance inside the part wins over it. Empty for none.",
    ),
    (
        ClassName::Part,
        "Metalness",
        "From 0 (not metal) to 1 (metal).",
    ),
    (
        ClassName::Part,
        "Roughness",
        "From 0 (mirror-smooth) to 1 (matte).",
    ),
    (
        ClassName::Part,
        "CastShadow",
        "If false, the part casts no sun shadow. It's still shaded by other parts' shadows.",
    ),
    (
        ClassName::Part,
        "WeatherSurface",
        "Whether rain and snow reach the part's own surface: `Enum.WeatherSurface.Auto` (the default) as the sky over it says, so a roof keeps them off; `Interior` never, so it stays dry and bare even in the open; `Exterior` always, so it gets wet and snowed on even under a roof; `SnowBank` as Exterior, and drawn only while snow lies, fading in as the snow comes (from a `Weather.SnowCover` of about 0.2, whole from 0.6), for a bank of snow heaped along a curb, round a tree or by a door that isn't there on a dry day. Only its own surface: what it shelters stays sheltered. The Weather paint brush sets it on what it touches.",
    ),
    (
        ClassName::Part,
        "TerrainBlend",
        "How far up from the ground, in units, a Terrain the part stands in blends its own look over it: where the part meets the ground it takes the terrain's layers (grass, soil, rock, snow) and lighting, fading back to its own surface over this height with a ragged edge, so a rock, a wall or a post seems to grow out of the ground instead of standing on it. 0 (the default) blends nothing. Only a solid part that doesn't sway or move with a pose blends. The editor's Blend into Terrain sets it on what it levels the ground under.",
    ),
    (
        ClassName::Part,
        "Transparency",
        "From 0 (as solid as its material) to 1 (invisible).",
    ),
    (
        ClassName::Part,
        "CanCollide",
        "If false, other parts pass through it. It still fires Touched. An unanchored part that can't collide falls through the floor.",
    ),
    (
        ClassName::Part,
        "WindAffected",
        "If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.",
    ),
    (
        ClassName::Part,
        "CollisionGroup",
        "The collision group it's in, `\"Default\"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.",
    ),
    (
        ClassName::Part,
        "CanQuery",
        "If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.",
    ),
    (
        ClassName::Part,
        "PivotOffset",
        "Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.",
    ),
    (
        ClassName::MeshPart,
        "PivotOffset",
        "Where the part's pivot is, from its center, and how it's turned: the point the editor's Move and Rotate tools hold it by and turn it about (set with the Pivot tool). At the center, unturned, at first.",
    ),
    (
        ClassName::Model,
        "PivotOffset",
        "Where the Model's pivot is, from the middle of the box round its parts, and how it's turned: the point the editor's Move and Rotate tools hold the Model by and turn it about (set with the Pivot tool). At the middle, unturned, at first.",
    ),
    (
        ClassName::Part,
        "CanTouch",
        "If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.",
    ),
    (
        ClassName::Part,
        "LinearDrag",
        "Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.",
    ),
    (
        ClassName::Part,
        "AngularDrag",
        "Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.",
    ),
    (
        ClassName::Part,
        "RollingFriction",
        "Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.",
    ),
    (
        ClassName::Part,
        "Massless",
        "If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.",
    ),
    (
        ClassName::Part,
        "CustomPhysicalProperties",
        "Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for its Material's. Read `CurrentPhysicalProperties` for the ones in use.",
    ),
    (
        ClassName::Part,
        "AssemblyLinearVelocity",
        "How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.",
    ),
    (
        ClassName::Part,
        "AssemblyAngularVelocity",
        "How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.",
    ),
    (
        ClassName::Part,
        "EmissiveColor",
        "The color the part glows in when Emission is above 0.",
    ),
    (
        ClassName::Part,
        "Emission",
        "How brightly the part glows in EmissiveColor: 0 is no glow, 1 as bright as a white surface in full light, higher values bloom.",
    ),
    (
        ClassName::Part,
        "TileSize",
        "Units one copy of a SurfaceAppearance's textures covers. 0 leaves the shape's own coordinates unscaled.",
    ),
    (
        ClassName::Part,
        "TextureRotation",
        "Turns whatever textures the part shows (its Material's, a MaterialVariant's or a SurfaceAppearance's), in degrees, on top of their own turn: `part.TextureRotation = 90` gives them a quarter turn.",
    ),
    (
        ClassName::Part,
        "TextureOffset",
        "Slides whatever textures the part shows along their own U and V, in units (after TextureRotation), so the textures of parts laid side by side can meet without a seam: `part.TextureOffset = Vector2.new(2, 0)`.",
    ),
    (
        ClassName::GroupedParts,
        "Origin",
        "Where the grouped MeshPart it's in was when Group as Mesh made it. Ungroup Mesh moves and turns the parts by how the MeshPart has moved and turned since.",
    ),
    (
        ClassName::GroupedParts,
        "OriginSize",
        "The grouped MeshPart's Size when Group as Mesh made it. Ungroup Mesh stretches the parts by how the MeshPart has been resized since.",
    ),
    (
        ClassName::UnionOperation,
        "UsePartColor",
        "If true, the whole solid is drawn in Color. If false (the default), each face keeps the color and material of the part it came from.",
    ),
    (
        ClassName::UnionOperation,
        "Color",
        "The color the whole solid is drawn in while UsePartColor is on. Union sets it to the first part's.",
    ),
    (
        ClassName::MeshPart,
        "CastShadow",
        "If false, the part casts no sun shadow. It's still shaded by other parts' shadows.",
    ),
    (
        ClassName::MeshPart,
        "WeatherSurface",
        "Whether rain and snow reach the part's own surface: `Enum.WeatherSurface.Auto` (the default) as the sky over it says, so a roof keeps them off; `Interior` never, so it stays dry and bare even in the open; `Exterior` always, so it gets wet and snowed on even under a roof; `SnowBank` as Exterior, and drawn only while snow lies, fading in as the snow comes (from a `Weather.SnowCover` of about 0.2, whole from 0.6), for a bank of snow heaped along a curb, round a tree or by a door that isn't there on a dry day. Only its own surface: what it shelters stays sheltered. The Weather paint brush sets it on what it touches.",
    ),
    (
        ClassName::MeshPart,
        "TerrainBlend",
        "How far up from the ground, in units, a Terrain the part stands in blends its own look over it: where the part meets the ground it takes the terrain's layers (grass, soil, rock, snow) and lighting, fading back to its own surface over this height with a ragged edge, so a rock, a wall or a post seems to grow out of the ground instead of standing on it. 0 (the default) blends nothing. Only a solid part that doesn't sway or move with a pose blends. The editor's Blend into Terrain sets it on what it levels the ground under.",
    ),
    (
        ClassName::MeshPart,
        "Transparency",
        "From 0 (as solid as its model) to 1 (invisible).",
    ),
    (
        ClassName::MeshPart,
        "CanCollide",
        "If false, other parts pass through it. It still fires Touched.",
    ),
    (
        ClassName::MeshPart,
        "CollisionFidelity",
        "What it collides as: `Enum.CollisionFidelity.Default` (a MeshPart's default: the model's own collision pieces, its objects named `<name>_COL`, when it has any, else its hull), `Box` (its box), `Hull` (a UnionPart's default: the convex hull of its corners, hollows filled in) or `PreciseConvexDecomposition` (convex pieces that follow its hollows, so a character walks through a doorway and a ball rolls into a crater). Precise takes longer to build, which is slow for a big model. A union has no pieces, so Default is its hull.",
    ),
    (
        ClassName::MeshPart,
        "WindAffected",
        "If true and the part isn't anchored, world.GlobalWind pushes it, harder for parts with bigger faces.",
    ),
    (
        ClassName::MeshPart,
        "CollisionGroup",
        "The collision group it's in, `\"Default\"` at first. Parts in two groups set not to collide (the Collision Groups window, or `PhysicsService:CollisionGroupSetCollidable`) pass through each other and don't touch. A name that isn't registered counts as Default.",
    ),
    (
        ClassName::MeshPart,
        "CanQuery",
        "If false, scripts' raycasts, shape casts and overlap queries (`world:Raycast`, `GetPartsInPart`, ...) pass it by. It still collides.",
    ),
    (
        ClassName::MeshPart,
        "CanTouch",
        "If false, it fires no Touched or TouchEnded, and touching it fires neither on other parts. It still collides.",
    ),
    (
        ClassName::MeshPart,
        "LinearDrag",
        "Air resistance on its speed: each second its assembly loses about that share of it (1 takes away about 63%). 0 at first. Welded parts use their root part's.",
    ),
    (
        ClassName::MeshPart,
        "AngularDrag",
        "Air resistance on its spin, like LinearDrag. 0.5 at first, so a spinning part slows by itself; 0 spins on.",
    ),
    (
        ClassName::MeshPart,
        "RollingFriction",
        "Extra spin slowing while its assembly touches anything, so a ball rolls to a stop on the ground but spins on in the air. 0 at first. Welded parts use their root part's.",
    ),
    (
        ClassName::MeshPart,
        "Massless",
        "If true, the part adds no mass to an assembly it shares with other parts. A part on its own (every part, until welds exist) keeps its own mass.",
    ),
    (
        ClassName::MeshPart,
        "CustomPhysicalProperties",
        "Its own density, friction, elasticity and their weights (`PhysicalProperties.new(...)`), or nil for Plastic's. Read `CurrentPhysicalProperties` for the ones in use.",
    ),
    (
        ClassName::MeshPart,
        "AssemblyLinearVelocity",
        "How fast the part moves, in units a second. Physics updates it as the part moves; setting it throws the part. Anchored parts don't move.",
    ),
    (
        ClassName::MeshPart,
        "AssemblyAngularVelocity",
        "How fast the part spins, in radians a second around each world axis. Physics updates it; setting it spins the part.",
    ),
    (
        ClassName::MeshPart,
        "Anchored",
        "If true, the part stays where it is. If false, it falls and collides with other parts.",
    ),
    (
        ClassName::MeshPart,
        "MeshId",
        "The model's glTF or FBX file, inside the project folder, such as \"assets/models/chair.glb\"; `#` after it picks objects in the file (\"assets/models/props.fbx#Bench\"). The editor's Import Model sets it.",
    ),
    (
        ClassName::MeshPart,
        "DrawDistance",
        "How far from the camera, in units, it's still drawn, fading out over the last tenth; 0 (the default) draws it at any distance. For small things there are many of, such as grass tufts, so far ones cost nothing. Only drawing changes: past it the part still collides.",
    ),
    (
        ClassName::MeshPart,
        "DetailScale",
        "How much farther it keeps its model's finer levels of detail: 1 as measured, 2 keeps each level twice as far (a held weapon at full detail in third person), 0.5 drops to simpler ones at half the distance. Levels are picked by how big the part is on screen; this counts it that many times bigger. Only drawing changes.",
    ),
    (
        ClassName::MeshPart,
        "MaterialVariant",
        "A material file in the project, such as \"assets/materials/brick.material.json\", drawn in place of every material of the model, except one a SurfaceAppearance replaces. Empty for none.",
    ),
    (
        ClassName::MeshPart,
        "TextureRotation",
        "Turns its textures, in degrees, on top of their own turn. For tiling textures (a MaterialVariant's or a SurfaceAppearance's): a model's own unwrapped texture only fits it unturned.",
    ),
    (
        ClassName::MeshPart,
        "Position",
        "Where the center of the model's box is, in units. Setting it on an unanchored part teleports it and stops it moving.",
    ),
    (
        ClassName::MeshPart,
        "Orientation",
        "Rotation in degrees around X, Y and Z, applied Z first, then X, then Y.",
    ),
    (
        ClassName::MeshPart,
        "Size",
        "The size of the model's box in units along X, Y and Z. The model stretches to fill it.",
    ),
    (
        ClassName::SurfaceAppearance,
        "MaterialName",
        "On a MeshPart, the model's material whose maps this replaces. Unused on a Part. Import Model sets it.",
    ),
    (
        ClassName::SurfaceAppearance,
        "Color",
        "Multiplies the material's color (and its ColorMap).",
    ),
    (
        ClassName::SurfaceAppearance,
        "ColorMap",
        "The base color texture, a file inside the project folder such as \"assets/textures/wood.png\". Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "NormalMap",
        "The normal map's file, for bumps and grooves. Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "MetalnessMap",
        "The metalness map's file (read from MetalnessChannel). Empty for the model's own metalness.",
    ),
    (
        ClassName::SurfaceAppearance,
        "RoughnessMap",
        "The roughness map's file (read from RoughnessChannel). Empty for the model's own roughness.",
    ),
    (
        ClassName::SurfaceAppearance,
        "EmissiveMap",
        "The file of colors the surface glows in. Empty for the model's own glow.",
    ),
    (
        ClassName::SurfaceAppearance,
        "AmbientOcclusionMap",
        "The ambient occlusion map's file: dark where ambient light can't reach. Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "OpacityMap",
        "The opacity map's file (read from OpacityChannel): the surface is cut out where it's below half. Empty for the color map's alpha.",
    ),
    (
        ClassName::SurfaceAppearance,
        "SpecularMap",
        "How strongly non-metal parts shine, for older materials: mid gray is the usual. Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "HeightMap",
        "How high each point of the surface stands (light is high, read from its red), drawn as real depth up close: bricks stand out of their mortar and hide it as the camera moves. Read in the opacity map's place, so it's left out when there's an OpacityMap. Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "NormalStrength",
        "How far the normal map tips the surface: 1 as made, 0 flat.",
    ),
    (
        ClassName::SurfaceAppearance,
        "NormalMapDirectX",
        "True for normal maps made for DirectX, whose green points the other way.",
    ),
    (
        ClassName::SurfaceAppearance,
        "MetalnessChannel",
        "Which channel of MetalnessMap holds metalness, for packed textures.",
    ),
    (
        ClassName::SurfaceAppearance,
        "RoughnessChannel",
        "Which channel of RoughnessMap holds roughness, for packed textures.",
    ),
    (
        ClassName::SurfaceAppearance,
        "InvertRoughness",
        "True if RoughnessMap is a glossiness or smoothness map: white is smooth.",
    ),
    (
        ClassName::SurfaceAppearance,
        "AmbientOcclusionChannel",
        "Which channel of AmbientOcclusionMap holds it, for packed textures.",
    ),
    (
        ClassName::SurfaceAppearance,
        "AmbientOcclusionStrength",
        "How much AmbientOcclusionMap darkens, from 0 to 1.",
    ),
    (
        ClassName::SurfaceAppearance,
        "OpacityChannel",
        "Which channel of OpacityMap holds opacity.",
    ),
    (
        ClassName::SurfaceAppearance,
        "InvertOpacity",
        "True if OpacityMap is white where the surface is see-through.",
    ),
    (
        ClassName::SurfaceAppearance,
        "EmissiveStrength",
        "Multiplies the glow.",
    ),
    (
        ClassName::SurfaceAppearance,
        "ParallaxDepth",
        "Units from the HeightMap's lightest to its darkest, 0 to 0.5 (0 keeps the surface flat). Fades out past about 40 units from the camera.",
    ),
    (
        ClassName::SurfaceAppearance,
        "ClearCoat",
        "A clear varnish over the surface, 0 (none) to 1: car paint, lacquered wood, a polished floor. The coat gives a sharp white reflection of the light and sky on top of the color, smooth even where the NormalMap is bumpy. 0 keeps the model's or material file's own coat.",
    ),
    (
        ClassName::SurfaceAppearance,
        "ClearCoatRoughness",
        "How blurred the clear coat's reflection is, 0 (a mirror) to 1. Only with ClearCoat above 0.",
    ),
    (
        ClassName::SurfaceAppearance,
        "DetailMap",
        "A small texture tiled many times over the other maps, so the surface keeps fine grain up close (wood fibers, pores in stone, the weave of cloth). Packed as Unity HDRP's detail maps: red is brightness (mid gray changes nothing), green the normal's Y, blue smoothness (mid gray changes nothing), alpha the normal's X. It fades out by itself farther away. Read in the specular map's place, so it's left out when there's a SpecularMap. Empty for none.",
    ),
    (
        ClassName::SurfaceAppearance,
        "DetailTiling",
        "How many times the DetailMap repeats over one copy of the other maps.",
    ),
    (
        ClassName::SurfaceAppearance,
        "DetailStrength",
        "How strongly the DetailMap shows: 0 not at all, 1 as painted, up to 2.",
    ),
    (
        ClassName::SurfaceAppearance,
        "Tiling",
        "How many times as often the maps repeat, across and down: `Vector2.new(2, 2)` repeats them twice as often. On a Part, on top of its TileSize.",
    ),
    (
        ClassName::SurfaceAppearance,
        "Offset",
        "Shifts the maps across and down, in copies of the texture: `Vector2.new(0.5, 0)` moves them half a copy across.",
    ),
    (
        ClassName::SurfaceAppearance,
        "TextureRotation",
        "Turns the maps, in degrees, about the middle of a copy of the texture (after Tiling and Offset). The normal map turns with them, so bumps stay lit the right way.",
    ),
    (
        ClassName::Terrain,
        "Position",
        "The middle of the terrain's bottom: its lowest possible ground.",
    ),
    (
        ClassName::Terrain,
        "Size",
        "Width (X), height range (Y) and length (Z) in units. Heights are stored as parts of the height range, so changing Y stretches the hills.",
    ),
    (
        ClassName::Terrain,
        "CastShadow",
        "Whether the terrain casts shadows.",
    ),
    (
        ClassName::Terrain,
        "CanCollide",
        "Whether parts and characters stand on the terrain.",
    ),
    (
        ClassName::Terrain,
        "DataFolder",
        "The project folder its heights and painted materials are saved in, such as \"assets/terrain/Terrain\". The editor picks it.",
    ),
    (
        ClassName::Terrain,
        "Water",
        "Floods the terrain's hollows up to WaterLevel with water that has waves, foam and reflections.",
    ),
    (
        ClassName::Terrain,
        "WaterLevel",
        "The world Y of the water's surface at rest. Ground below it is under water.",
    ),
    (
        ClassName::Terrain,
        "WaterColor",
        "The color deep water shows.",
    ),
    (
        ClassName::Terrain,
        "WaterClarity",
        "How many units of water light crosses before only about a third of what's under it still shows. Bigger is clearer.",
    ),
    (
        ClassName::Terrain,
        "WaveHeight",
        "How high the biggest wave rises above the water's surface at rest, in units. With more WaveVariation the waves share it more evenly, and they calm where the water is shallow.",
    ),
    (
        ClassName::Terrain,
        "WaveLength",
        "How long the biggest wave is from crest to crest, in units.",
    ),
    (
        ClassName::Terrain,
        "WaveSpeed",
        "How fast the waves roll, as a share of how fast real waves of their length would. 0 stills them.",
    ),
    (
        ClassName::Terrain,
        "WaveDirection",
        "Which way the waves roll, in degrees: 0 toward +X, 90 toward +Z.",
    ),
    (
        ClassName::Terrain,
        "WaveVariation",
        "How much the waves differ from place to place, 0 to 1: 0 makes every crest alike and straight; more gathers them into drifting patches of higher and calmer water with bent crests.",
    ),
    (
        ClassName::Terrain,
        "SwellHeight",
        "How high the long swell under the waves rises, in units (0 by default, none). Swell is what a storm far off sends: long, low, rounded waves from nearly one way that come in sets, a few big ones and then a lull. The waves ride on it, shallows calm it, and what floats with WavePhysics rides it too. About 0.5 to 2 for a coastal or open sea; none for a pond, a lake or a river.",
    ),
    (
        ClassName::Terrain,
        "SwellLength",
        "How long the swell's biggest wave is, crest to crest, in units (160 by default; 1 or more). Real swell is far longer than the wind's waves: 100 to 400 units.",
    ),
    (
        ClassName::Terrain,
        "SwellDirection",
        "Which way the swell rolls, in degrees: 0 toward +X, 90 toward +Z. It needn't be the wind's way (WaveDirection): swell comes from where the storm was.",
    ),
    (
        ClassName::Terrain,
        "WaterTurbidity",
        "0 to 1 (0 by default, none): how much silt, clay or algae the water holds. It scatters light, so the water clouds sooner (at 1 about a third of what's under it shows through a quarter of a unit) and takes TurbidityColor in place of WaterColor. About 0.2 for a muddy river.",
    ),
    (
        ClassName::Terrain,
        "TurbidityColor",
        "The color of what the water holds (silt, clay or algae), which WaterTurbidity shows.",
    ),
    (
        ClassName::Terrain,
        "DepthTint",
        "0 to 1 (0 by default): how much what's seen through the water takes the water's color as it gets deeper. The water soaks up the colors WaterColor has least of fastest, so peat water turns what's under it amber and then black, and the sea turns it cyan. 0 darkens all colors alike.",
    ),
    (
        ClassName::Terrain,
        "Disturbance",
        "0 to 1 (0 by default, none): how often small rings spread here and there on the surface, as insects land, bubbles rise and drops fall from plants. Most seen on calm water.",
    ),
    (
        ClassName::Terrain,
        "FluidDensity",
        "Its flood's and painted water's density, in the same units as parts' Density (1 by default, fresh water's; 0.01 to 100). A part less dense than it floats, a denser one sinks: Wood (0.35) floats high, Plastic (1.0) hovers, Metal (7.85) sinks. Salt water is about 1.03.",
    ),
    (
        ClassName::Terrain,
        "FluidDrag",
        "How hard the water drags on what moves through it (1 by default, water's own; 0 none, more for mud). Everything that floats settles in about a second at 1. The water's current counts: what's still in a current is carried along.",
    ),
    (
        ClassName::Terrain,
        "FluidAngularDrag",
        "Spin lost a second on top of FluidDrag, by the share of a part under (1 by default; 0 or more): rolling resistance for balls.",
    ),
    (
        ClassName::Terrain,
        "WaterCurrent",
        "How the water flows, in units a second (none by default): what's in it is carried along.",
    ),
    (
        ClassName::Terrain,
        "Buoyancy",
        "Whether the water holds up what's in it (true by default). False makes it water to look at and swim in only.",
    ),
    (
        ClassName::Terrain,
        "Swimmable",
        "Whether characters swim in it (true by default). False lets them wade through, however deep.",
    ),
    (
        ClassName::Terrain,
        "WavePhysics",
        "Whether what floats rides the drawn waves (false by default), the same on every device and the server; off, it floats on the surface at rest, which is cheaper and steadier, while the waves are still drawn.",
    ),
    (
        ClassName::TerrainLayer,
        "Color",
        "Tints the layer's color map, or is its color without one.",
    ),
    (
        ClassName::TerrainLayer,
        "ColorMap",
        "The layer's color texture, relative to the project folder. Empty means none.",
    ),
    (
        ClassName::TerrainLayer,
        "NormalMap",
        "The layer's normal map. Empty means none.",
    ),
    (
        ClassName::TerrainLayer,
        "RoughnessMap",
        "The layer's roughness map. Empty means none.",
    ),
    (
        ClassName::TerrainLayer,
        "MetalnessMap",
        "The layer's metalness map. Empty means none.",
    ),
    (
        ClassName::TerrainLayer,
        "AmbientOcclusionMap",
        "The layer's ambient occlusion map. Empty means none.",
    ),
    (
        ClassName::TerrainLayer,
        "HeightMap",
        "The layer's height map: light is high. Where layers meet, the higher one shows through.",
    ),
    (
        ClassName::TerrainLayer,
        "Metalness",
        "0 to 1: how metallic the layer is, without a metalness map.",
    ),
    (
        ClassName::TerrainLayer,
        "Roughness",
        "0 to 1: how rough the layer is, without a roughness map.",
    ),
    (
        ClassName::TerrainLayer,
        "NormalStrength",
        "Scales the normal map's bumps.",
    ),
    (
        ClassName::TerrainLayer,
        "NormalMapDirectX",
        "True for a DirectX-style normal map, whose green points down.",
    ),
    (
        ClassName::TerrainLayer,
        "RoughnessChannel",
        "Which channel of RoughnessMap holds the roughness.",
    ),
    (
        ClassName::TerrainLayer,
        "InvertRoughness",
        "Reads RoughnessMap as smoothness (1 minus the value).",
    ),
    (
        ClassName::TerrainLayer,
        "MetalnessChannel",
        "Which channel of MetalnessMap holds the metalness.",
    ),
    (
        ClassName::TerrainLayer,
        "AmbientOcclusionChannel",
        "Which channel of AmbientOcclusionMap holds the occlusion.",
    ),
    (
        ClassName::TerrainLayer,
        "TileSize",
        "Units one copy of the textures covers.",
    ),
    (
        ClassName::TerrainLayer,
        "TextureRotation",
        "Turns the textures seen from above, in degrees (Triplanar's sides stay upright).",
    ),
    (
        ClassName::TerrainLayer,
        "Triplanar",
        "Projects the textures from the sides too, so cliffs don't stretch them.",
    ),
    (
        ClassName::TerrainLayer,
        "AntiTiling",
        "0 to 1: mixes in a larger, turned copy of the textures so repeats show less.",
    ),
    (
        ClassName::TerrainLayer,
        "MacroVariation",
        "0 to 1: lets the layer's color, saturation and roughness drift in patches tens of units across, so a field isn't one flat tone.",
    ),
    (
        ClassName::TerrainLayer,
        "ShoreWetness",
        "How many units above the terrain's water (its flood and painted water) the layer stays wet, 0 by default. At 0 (with a white SubmergedColor) it is wet just at and under the water as the terrain's wettest layer is (a band of at most 0.15 units); a terrain with no layer set stays dry. Toward the water it darkens as it soaks, then turns shiny wet mud at the waterline; the edge is uneven and its hollows stay wet longest. It follows the ground and the water's level, the same from every camera.",
    ),
    (
        ClassName::TerrainLayer,
        "SubmergedColor",
        "A tint the layer takes under the terrain's water, more of it deeper (algae, silt). White (the default) leaves it as it is.",
    ),
    (
        ClassName::TerrainLayer,
        "HeightBlend",
        "0 to 1: how sharply layers meet where they have height maps.",
    ),
    (
        ClassName::SurfacePaint,
        "Enabled",
        "Whether its paint is drawn. False shows the part's own look again without losing the paint.",
    ),
    (
        ClassName::SurfacePaint,
        "Detail",
        "How fine the paint is: texels per unit (16 by default, 2 to 64). Changing it keeps what's painted, coarser or finer.",
    ),
    (
        ClassName::SurfacePaint,
        "Data",
        "The paint itself, saved as text: how much of each PaintLayer covers each spot of the part. Paint it with the Paint Surfaces brush or PaintAt rather than by hand.",
    ),
    (
        ClassName::PaintLayer,
        "Material",
        "The built-in material it paints with (Brick, Plaster, Slate...), unless MaterialVariant or ColorMap is set.",
    ),
    (
        ClassName::PaintLayer,
        "MaterialVariant",
        "A material file in the project, such as \"assets/materials/moss.material.json\", painted in place of Material. Empty for none.",
    ),
    (
        ClassName::PaintLayer,
        "Color",
        "Tints the layer's textures, or is its color without them.",
    ),
    (
        ClassName::PaintLayer,
        "ColorMap",
        "The layer's own color texture, relative to the project folder, used in place of Material. Empty means none.",
    ),
    (
        ClassName::PaintLayer,
        "NormalMap",
        "The layer's normal map. Empty means none.",
    ),
    (
        ClassName::PaintLayer,
        "RoughnessMap",
        "The layer's roughness map. Empty means none.",
    ),
    (
        ClassName::PaintLayer,
        "MetalnessMap",
        "The layer's metalness map. Empty means none.",
    ),
    (
        ClassName::PaintLayer,
        "AmbientOcclusionMap",
        "The layer's ambient occlusion map. Empty means none.",
    ),
    (
        ClassName::PaintLayer,
        "HeightMap",
        "The layer's height map: light is high. Where layers meet, the higher one shows through first.",
    ),
    (
        ClassName::PaintLayer,
        "Metalness",
        "0 to 1: how metallic the layer is, without a metalness map.",
    ),
    (
        ClassName::PaintLayer,
        "Roughness",
        "0 to 1: how rough the layer is, without a roughness map.",
    ),
    (
        ClassName::PaintLayer,
        "NormalStrength",
        "Scales the normal map's bumps.",
    ),
    (
        ClassName::PaintLayer,
        "NormalMapDirectX",
        "True for a DirectX-style normal map, whose green points down.",
    ),
    (
        ClassName::PaintLayer,
        "RoughnessChannel",
        "Which channel of RoughnessMap holds the roughness.",
    ),
    (
        ClassName::PaintLayer,
        "InvertRoughness",
        "Reads RoughnessMap as smoothness (1 minus the value).",
    ),
    (
        ClassName::PaintLayer,
        "MetalnessChannel",
        "Which channel of MetalnessMap holds the metalness.",
    ),
    (
        ClassName::PaintLayer,
        "AmbientOcclusionChannel",
        "Which channel of AmbientOcclusionMap holds the occlusion.",
    ),
    (
        ClassName::PaintLayer,
        "TileSize",
        "Units one copy of the textures covers (8 by default, as a part's brick).",
    ),
    (
        ClassName::PaintLayer,
        "TextureRotation",
        "Turns the textures on the part, in degrees.",
    ),
    (
        ClassName::PaintLayer,
        "AntiTiling",
        "0 to 1: mixes in a larger, turned copy of the textures so repeats show less.",
    ),
    (
        ClassName::PaintLayer,
        "HeightBlend",
        "0 to 1: how sharply it meets the layers under it where they have height maps.",
    ),
    (
        ClassName::TerrainLayer,
        "ParallaxDepth",
        "Units the HeightMap's darkest point sits below its lightest, drawn as real depth: stones stand out of the ground and hide what's behind them as the camera moves (0 to 0.5; 0 keeps the layer flat). Needs a HeightMap; fades out past about 40 units.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleStrength",
        "How deep the wind ripples drawn over the layer are, 0 to 1 (0, the default, draws none). Small crests across the way the wind blew, gentle on its side and steeper away from it, at three sizes, bent, forking and broken up; none on faces steeper than RippleMaxSlope or sheltered from the wind. They fade out smoothly as they get too small to see. Suits sand, snow and beaches; about 0.3 to 0.5 for dry sand.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleScale",
        "Units from one ripple crest to the next (0.02 to 50; 0.4, about 14 cm, by default). Finer ripples ride on them and broad swells under them.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleDirection",
        "The way the wind that made the ripples blew, in degrees around the up axis: 0 toward +X, 90 toward +Z (as the landscape generator's dune direction). The crests run across it. While the Workspace's GlobalWind blows and RippleFollowWind is on, the wind's own direction is used instead.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleFollowWind",
        "Whether the ripples turn to the way the Workspace's GlobalWind blows (on by default). Off, or in still air, RippleDirection sets their way.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleBreakup",
        "How irregular the ripples are, 0 to 1: at 0 they run in even rows; higher, their crests wander, fork and end, and they fade away in patches.",
    ),
    (
        ClassName::TerrainLayer,
        "RippleMaxSlope",
        "Degrees from flat past which the ground holds no ripples (they thin out over the last 10 degrees): sand on a slip face slides instead.",
    ),
    (
        ClassName::TerrainLayer,
        "AutoEnabled",
        "Whether the layer lays itself down by its height and slope rule.",
    ),
    (
        ClassName::TerrainLayer,
        "MinHeight",
        "The rule's lowest height, in units above the terrain's bottom.",
    ),
    (
        ClassName::TerrainLayer,
        "MaxHeight",
        "The rule's highest height, in units above the terrain's bottom.",
    ),
    (
        ClassName::TerrainLayer,
        "HeightFade",
        "Units over which the rule fades at its heights.",
    ),
    (
        ClassName::TerrainLayer,
        "MinSlope",
        "The rule's gentlest slope, in degrees from flat.",
    ),
    (
        ClassName::TerrainLayer,
        "MaxSlope",
        "The rule's steepest slope, in degrees from flat.",
    ),
    (
        ClassName::TerrainLayer,
        "SlopeFade",
        "Degrees over which the rule fades at its slopes.",
    ),
    (
        ClassName::TerrainLayer,
        "MinWaterDistance",
        "The rule's nearest to the terrain's water (its flood and painted water), in units across the ground: above 0 keeps the layer back from the shore. 0 by default.",
    ),
    (
        ClassName::TerrainLayer,
        "MaxWaterDistance",
        "The rule's furthest from the terrain's water, in units across the ground (0 in it): mud along a lake's bank, wet sand by a river. 10000, the default, covers anywhere, with or without water.",
    ),
    (
        ClassName::TerrainLayer,
        "WaterDistanceFade",
        "Units over which the rule fades at MinWaterDistance and MaxWaterDistance. 2 by default.",
    ),
    (
        ClassName::TerrainLayer,
        "RuleStrength",
        "0 to 1: how fully the layer covers where its rule holds.",
    ),
    (
        ClassName::TerrainLayer,
        "RuleNoise",
        "0 to 1: breaks the rule's edges up with noise.",
    ),
    (
        ClassName::TerrainLayer,
        "NoiseScale",
        "Units across the rule's noise patches.",
    ),
    (
        ClassName::ScatterRule,
        "Enabled",
        "If false, the rule places nothing. True by default.",
    ),
    (
        ClassName::ScatterRule,
        "Models",
        "What it places, separated by `;`: model files such as \"assets/models/pine.glb\", or the built-in plants and props as \"plant:Tree\", \"plant:Bush\", \"plant:Flower\", \"plant:Grass\" and \"prop:Crate\". Each spot picks one. In the editor, select the rule and click props or models in the Assets panel to add or take them out.",
    ),
    (
        ClassName::ScatterRule,
        "Seed",
        "Which random layout it makes: the same seed, terrain and settings give the same layout on every device. 1 by default.",
    ),
    (
        ClassName::ScatterRule,
        "Spacing",
        "About how far apart two of its spots are, in units (at least 1): the terrain is cut into squares this wide, each with one spot that's used or not. 8 by default.",
    ),
    (
        ClassName::ScatterRule,
        "Density",
        "How many it places per 100 square units where the ground suits it, at most one per Spacing square. 1 by default.",
    ),
    (
        ClassName::ScatterRule,
        "MinHeight",
        "Nothing lower than this, in units above the terrain's bottom. 0 by default.",
    ),
    (
        ClassName::ScatterRule,
        "MaxHeight",
        "Nothing higher than this, in units above the terrain's bottom (a tree line). 10000 by default.",
    ),
    (
        ClassName::ScatterRule,
        "HeightFade",
        "Units over which it thins out at MinHeight and MaxHeight. 4 by default.",
    ),
    (
        ClassName::ScatterRule,
        "MinSlope",
        "Nothing on ground flatter than this, in degrees. 0 by default.",
    ),
    (
        ClassName::ScatterRule,
        "MaxSlope",
        "Nothing on ground steeper than this, in degrees. 35 by default.",
    ),
    (
        ClassName::ScatterRule,
        "SlopeFade",
        "Degrees over which it thins out at MinSlope and MaxSlope. 5 by default.",
    ),
    (
        ClassName::ScatterRule,
        "Layer",
        "The name of a TerrainLayer of the same terrain: it places only where that layer covers at least LayerThreshold of the ground. Empty (the default) for any ground; a name the terrain doesn't have places nothing.",
    ),
    (
        ClassName::ScatterRule,
        "LayerThreshold",
        "0 to 1: how much of Layer the ground must have. 0.5 by default.",
    ),
    (
        ClassName::ScatterRule,
        "Clumping",
        "0 to 1: 0 spreads it evenly, 1 gathers it into clumps ClumpSize units across with gaps between. 0 by default.",
    ),
    (
        ClassName::ScatterRule,
        "ClumpSize",
        "Units across its clumps. 48 by default.",
    ),
    (
        ClassName::ScatterRule,
        "Randomness",
        "0 to 1: how far each spot strays from an even grid, as a share of Spacing. 0.8 by default keeps any two spots at least a fifth of Spacing apart; 1 leaves no rows to see where it fills most of its spots, as a forest does.",
    ),
    (
        ClassName::ScatterRule,
        "AvoidRadius",
        "Units it keeps from anything the ScatterRules before it (above it in the terrain) placed, such as bushes keeping clear of trees. 0 by default.",
    ),
    (
        ClassName::ScatterRule,
        "GatherRadius",
        "Units round anything the ScatterRules before it (above it in the terrain) placed that it keeps within, so pebbles and twigs gather at the foot of grass tufts. 0 (the default) places anywhere.",
    ),
    (
        ClassName::ScatterRule,
        "AvoidRule",
        "The name of one ScatterRule before it whose placings AvoidRadius keeps clear of, such as saplings keeping out from under the trees but not from the moss. Empty (the default) keeps clear of every rule before it.",
    ),
    (
        ClassName::ScatterRule,
        "GatherRule",
        "The name of one ScatterRule before it that GatherRadius keeps round, such as needles and cones under the trees of one rule. Empty (the default) gathers round every rule before it; a name no rule before it has gathers round nothing.",
    ),
    (
        ClassName::ScatterRule,
        "Underwater",
        "If true, it may place under the terrain's water too. False by default.",
    ),
    (
        ClassName::ScatterRule,
        "Floats",
        "If true, it places only on water (the terrain's or painted water) and lies on its surface, like duckweed or lily pads. False by default.",
    ),
    (
        ClassName::ScatterRule,
        "ShoreWidth",
        "Units from the edge of water (the terrain's or painted) that it keeps within, on the bank or in the water, thinning out towards the far side, so reeds and sedges gather round ponds. 0 (the default) places anywhere.",
    ),
    (
        ClassName::ScatterRule,
        "RotationRange",
        "Each is turned round its up by a random number of degrees between X and Y. (0, 360) by default.",
    ),
    (
        ClassName::ScatterRule,
        "ScaleRange",
        "Each is its own size times a random number between X and Y. (0.85, 1.15) by default.",
    ),
    (
        ClassName::ScatterRule,
        "CanCollide",
        "If true, parts and characters bump into what it places, as into painted foliage marked solid. False by default.",
    ),
    (
        ClassName::ScatterRule,
        "CastShadow",
        "If false, what it places casts no shadow, in the shadow maps or ray traced: for ground cover too small for its shadow to show (fine grass, weeds, leaf litter), which contact shadows still ground. Changing it makes its plants again. True by default.",
    ),
    (
        ClassName::ScatterRule,
        "AlignToSlope",
        "0 to 1: how far what it places leans with the ground's slope. 0 (the default) stands straight up, as trees grow; 1 stands square to the ground, as rocks and grass on a hillside do.",
    ),
    (
        ClassName::ScatterRule,
        "SinkDepth",
        "Units what it places sinks into the ground (at scale 1; a bigger one sinks more), so a trunk or rock on a slope doesn't show its base. 0 by default.",
    ),
    (
        ClassName::ScatterRule,
        "AvoidParts",
        "If true (the default), it places nothing under or into anchored, colliding parts standing on or near the ground (lower than 12 units above it), such as a house's walls and floor or a placed rock. Moving such a part remakes only the ground near it.",
    ),
    (
        ClassName::ScatterRule,
        "PartMargin",
        "Units past those parts' sides it keeps clear, with AvoidParts. 1 by default.",
    ),
    (
        ClassName::Biome,
        "Enabled",
        "If false, the biome covers nothing and the rules inside it place nothing. True by default.",
    ),
    (
        ClassName::Biome,
        "GroundLayer",
        "The name of the TerrainLayer that covers the biome's ground. Painting that layer in the Terrain Studio paints the biome too. Empty for none.",
    ),
    (
        ClassName::Biome,
        "AutoEnabled",
        "If true (the default), the biome covers ground by itself wherever its height, slope and moisture settings hold; if false, only where its GroundLayer is painted.",
    ),
    (
        ClassName::Biome,
        "MinHeight",
        "Units above the terrain's bottom where the biome starts. 0 by default.",
    ),
    (
        ClassName::Biome,
        "MaxHeight",
        "Units above the terrain's bottom where the biome ends. 10000 by default.",
    ),
    (
        ClassName::Biome,
        "HeightFade",
        "Units over which each height edge fades. 8 by default.",
    ),
    (
        ClassName::Biome,
        "MinSlope",
        "Degrees from flat where the biome starts. 0 by default.",
    ),
    (
        ClassName::Biome,
        "MaxSlope",
        "Degrees from flat where the biome ends. 90 by default.",
    ),
    (
        ClassName::Biome,
        "SlopeFade",
        "Degrees over which each slope edge fades. 5 by default.",
    ),
    (
        ClassName::Biome,
        "MinMoisture",
        "0 (dry) to 1 (wet): the driest ground the biome covers. Moisture is noise over the terrain, the same for every biome with the same MoistureScale. 0 by default.",
    ),
    (
        ClassName::Biome,
        "MaxMoisture",
        "0 to 1: the wettest ground the biome covers. 1 by default.",
    ),
    (
        ClassName::Biome,
        "MoistureFade",
        "How much of the moisture range each moisture edge fades over. 0.1 by default.",
    ),
    (
        ClassName::Biome,
        "MoistureScale",
        "Units across one dry or wet patch. 400 by default.",
    ),
    (
        ClassName::Biome,
        "EdgeNoise",
        "0 to 1: breaks the biome's edges up with noise. 0.3 by default.",
    ),
    (
        ClassName::Biome,
        "NoiseScale",
        "Units across the edge noise's patches. 48 by default.",
    ),
    (
        ClassName::Biome,
        "PatchLayer",
        "The name of a second TerrainLayer laid in patches through the biome's own ground, such as moss or bare soil through a forest's needles. The patches come and go with the biome's automatic cover, and painted biome ground stays its GroundLayer. Empty (the default) for none.",
    ),
    (
        ClassName::Biome,
        "PatchAmount",
        "0 to 1: how much of the biome's ground its PatchLayer covers. 0 (the default) lays none; 1 covers all of it.",
    ),
    (
        ClassName::Biome,
        "PatchScale",
        "Units across one patch of the PatchLayer. 10 by default.",
    ),
    (
        ClassName::TerrainPath,
        "Enabled",
        "If false, scatter rules don't keep off it and the editor's Apply and Route do nothing. True by default.",
    ),
    (
        ClassName::TerrainPath,
        "Width",
        "Units across the road or path. Apply flattens and paints this strip fully. 8 by default.",
    ),
    (
        ClassName::TerrainPath,
        "Falloff",
        "Units past each edge over which Apply's flattening and paint blend into the ground around. With a ShoulderLayer, the shoulder is this wide. 4 by default.",
    ),
    (
        ClassName::TerrainPath,
        "Flatten",
        "If true (the default), Apply levels the strip to the height of its Spline's curve.",
    ),
    (
        ClassName::TerrainPath,
        "Layer",
        "The name of the TerrainLayer Apply paints the strip with. Empty (the default) paints nothing. The editor adds a built-in path ground to the terrain when a path names it: `Path Gravel` (grey gravel, 5 to 20 mm stones, the Footpath preset's; such a path no wider than 8 units also lays loose bigger stones along its edges), `Packed Earth`, `Bark Mulch`, `Gravel` (a fine sandy gravel) or `Dirt`.",
    ),
    (
        ClassName::TerrainPath,
        "ShoulderLayer",
        "The name of the TerrainLayer Apply paints the road's shoulders with (gravel or dust, say): full at each edge and fading into the ground over Falloff, while the road's own Layer blends into it over the first quarter of that. Empty (the default) paints no shoulder, and Layer itself fades over Falloff.",
    ),
    (
        ClassName::TerrainPath,
        "EdgeNoise",
        "0 to 1: how much noise breaks up the outer edge of what Apply paints, so the road doesn't end in a clean line. The paint reaches Falloff times 1 - EdgeNoise to 1 + EdgeNoise units past the road's edge, from place to place. The flattening is never ragged. 0.5 by default; 0 is an even edge.",
    ),
    (
        ClassName::TerrainPath,
        "NoiseScale",
        "Units across the edge noise's patches: how long each bulge and bite of the ragged edge is. 10 by default.",
    ),
    (
        ClassName::TerrainPath,
        "ClearScatter",
        "If true (the default), the terrain's ScatterRules place nothing within Width / 2 + ClearMargin units of the curve, seen from above, and fewer over ClearFalloff past that. They keep off it as soon as it's there and wherever its points move, on every device. The editor's Apply also takes the painted foliage (the Scatter pane's) off the same strip.",
    ),
    (
        ClassName::TerrainPath,
        "ClearMargin",
        "Units past each edge that scatter rules keep clear, so trees don't stand on the verge. 1 by default.",
    ),
    (
        ClassName::TerrainPath,
        "ClearFalloff",
        "Units past the cleared strip over which scatter thins out: nearly none beside the strip, all of it this far away, so plants close in on the road gradually. 4 by default; 0 is a clean edge.",
    ),
    (
        ClassName::TerrainPath,
        "MaxGrade",
        "The steepest the editor's Route lets the road climb, in degrees. 8 by default.",
    ),
    (
        ClassName::TerrainPath,
        "Surface",
        "What it lays on the ground along the curve: `Enum.TerrainPathSurface.None` (the default) lays nothing, so only Apply's painted ground shows (a footpath or trail); `Asphalt`, `Concrete` and `Cobblestone` (stone setts) lay a paved surface Width units across, with its lines, curbs and sidewalks; `Planks` lays a boardwalk of separate boards across it. `Track` lays a railway: a crushed stone ballast bed Width units across at its foot, and on it `Tracks` tracks of standard gauge steel rails on ties (see `Ties`). Pieces Surface (the ballast), Rails, RailHeads, and Ties, RailPads and RailClips or WoodTies, WoodTiesDark, WoodTiesOld and TiePlates.",
    ),
    (
        ClassName::TerrainPath,
        "SurfaceMaterialVariant",
        "A material file the surface is drawn with, such as \"assets/materials/Asphalt.material.json\" (the editor's Road and Street presets write that one into the project). Empty draws it in the built-in look of its Surface.",
    ),
    (
        ClassName::TerrainPath,
        "Roundabout",
        "Whether it's the ring of a roundabout: every road meeting it gives way at a dashed line, even a bigger one, and paints that line even without a centre line. Off by default (on for a road drawn with the Roundabout mode of the Draw Road tool).",
    ),
    (
        ClassName::TerrainPath,
        "Manholes",
        "Whether a paved road with curbs has cast-iron manhole covers, flush with the road, in the middle of a lane about every 100 m, taking turns side to side and keeping clear of junctions and bridges. On by default.",
    ),
    (
        ClassName::TerrainPath,
        "StormDrains",
        "Whether a paved road with curbs has storm drains: a 1 m cast-iron curb box with a low opening in its face and an iron grate in the gutter in front of it, on each side at the low end of every stretch of curb between junctions, at dips, and at least every 90 m; none on a bridge or in a tunnel. On by default.",
    ),
    (
        ClassName::TerrainPath,
        "CenterLine",
        "The line painted down a paved road's middle: `Enum.TerrainPathLine.None` (the default), `Dashed`, `Solid` or `DoubleSolid`, in CenterLineColor.",
    ),
    (
        ClassName::TerrainPath,
        "CenterLineColor",
        "The center line's color. Road yellow by default; white for roads that drive on one side without a yellow line.",
    ),
    (
        ClassName::TerrainPath,
        "LanesEachWay",
        "Lanes each side of the center, 1 to 8. With more than one, white dashed lines part them. 1 by default.",
    ),
    (
        ClassName::TerrainPath,
        "LineMarkings",
        "Changes to its painted lines one by one, over the whole line or a stretch of it, over what CenterLine, LanesEachWay and EdgeLines paint. Changes are separated by `;`, each `Line [from-to]: [Style] [Color] [Wear N]`: Line is `Center`, `LaneR1`, `LaneL1`... (between lanes, counted out from the middle, right and left as the road runs from its Spline's first point) or `EdgeR`/`EdgeL`; from and to are places along the Spline (1.5 is half way from its second point to its third), `to` may be `end` (the road's end), and without them it is the whole line; Style is `None`, `Dashed` (passing allowed), `Solid`, `DoubleSolid` (no passing), `SolidDashed` (traffic on the right may pass) or `DashedSolid`; Color is `Yellow`, `White` or `#RRGGBB`; Wear 0 to 1 fades the paint and, from about 0.35, chips it. What a change leaves out stays as it was, and a later change wins where two overlap. For example `Center 1-2.5: DoubleSolid; EdgeL: None`. Empty by default.",
    ),
    (
        ClassName::TerrainPath,
        "EdgeLines",
        "If true, a solid white line runs along each edge of a paved road, half a unit in from it (or from its gutter). False by default.",
    ),
    (
        ClassName::TerrainPath,
        "Curbs",
        "If true, a concrete curb stands along each edge of a paved road with a gutter in front of it, and Apply raises the ground beyond it to the curb's top. False by default.",
    ),
    (
        ClassName::TerrainPath,
        "CurbHeight",
        "How tall the curbs stand above the road, in units. 0.45 (about 16 cm) by default.",
    ),
    (
        ClassName::TerrainPath,
        "SidewalkWidth",
        "Units of concrete sidewalk beyond each curb (or each edge without curbs), poured as slabs of broom-finished concrete scored across every 1.5 m (the editor writes its material file, assets/materials/SidewalkConcrete.material.json, into the project). 0, none, by default.",
    ),
    (
        ClassName::TerrainPath,
        "Verge",
        "Units of planting strip between each curb (or edge) and the sidewalk, only with a sidewalk: 2.6 to 5 units (0.9 to 1.8 m) is usual. It ends before a corner, where the sidewalk's concrete wraps round. 0, none, by default.",
    ),
    (
        ClassName::TerrainPath,
        "VergeSurface",
        "What the planting strip is: `Enum.TerrainPathVerge.Grass` (the default: the ground itself, which Apply lifts to the curb's top, with its own paint and grass and uneven bare soil along its edges), `Mulch` (dark bark mulch a little lower) or `Pavers` (brick pavers in running bond level with the curb; the editor writes their material file, assets/materials/BrickPavers.material.json, into the project).",
    ),
    (
        ClassName::TerrainPath,
        "TreeGrateSpacing",
        "Units between the street trees in the planting strip (0, none, by default; at least 4.5 m apart). They keep 7.5 m clear of a junction (its corners and curb ramps) and 3 m clear of a street light. In a paver strip each stands in a cast iron grate (1.2 m across, in a steel angle frame flush with the pavers, over a pit of mulch): a grate is laid only under a tree.",
    ),
    (
        ClassName::TerrainPath,
        "StreetTree",
        "The kind of street tree the planting strip holds (`TreeGrateSpacing`): `Enum.TerrainPathStreetTree.Maple` (the default), `Oak`, `Birch` or `Poplar`, each the engine's own tree grown young (8.5 m tall, its limbs starting 2.7 m up). The editor writes its recipe and model into the project's assets/trees (such as StreetMaple.axtree, open it in the Tree Studio to change them). Each tree is a StreetTree MeshPart that doesn't collide, over a trunk that does.",
    ),
    (
        ClassName::TerrainPath,
        "BoardwalkRailing",
        "What stands along each edge of a boardwalk (a `Surface` of `Planks`): `Enum.TerrainPathBoardwalkRailing.None` (the default: bare edges), `Posts` (140 mm timber posts 600 mm high over a board on edge that stops wheels) or `Railing` (a guard 1.07 m high: the posts, a flat cap rail on them, two rails between and the edge board). The posts stand every `RailingPostSpacing` units and it all collides. The Roads panel's Boardwalk starts with `Railing`.",
    ),
    (
        ClassName::TerrainPath,
        "RailingPostSpacing",
        "Units between the posts of a boardwalk's `BoardwalkRailing` (5 by default, 1.75 m; 2 to 60). Each stretch of boardwalk is shared out evenly, so it starts and ends on a post.",
    ),
    (
        ClassName::TerrainPath,
        "PlankGap",
        "Units between a boardwalk's boards (0.05 by default, about 18 mm; 0 to 0.3). Each board is 0.4 units (14 cm) along the walk.",
    ),
    (
        ClassName::TerrainPath,
        "PathEdging",
        "What holds a painted path's edges (one with no `Surface`, curbs or sidewalks, not `WheelTracks`): `Enum.TerrainPathEdging.None` (the default: the paint's own edge, ragged by `EdgeNoise`), `Steel` (a 5 mm weathering steel strip, its top 15 mm up), `Timber` (a 25 by 150 mm treated board on edge, 20 mm up) or `Concrete` (50 by 150 mm bullnosed precast edgings, 915 mm long, 25 mm up). With edging the path's layer stops just past it instead of fading over `Falloff`, and its edge isn't ragged. It's left out where the path meets another and up a flight of steps (`HillSteps`). The Footpath preset starts with Timber.",
    ),
    (
        ClassName::TerrainPath,
        "HillSteps",
        "Whether a path people walk (no wider than 8 units, without curbs or sidewalks, painted or `Concrete`, not `WheelTracks`) lays steps where it climbs steeper than 1 in 7 (off on a bare TerrainPath, so one saved before steps came keeps its slope; the Footpath, Trail and ConcretePath presets turn it on): even steps about 150 mm high, landscape timbers holding treads of its own gravel or earth on a painted path, cast concrete steps on a concrete one. They're walked on by an unseen slab along their front edges (`StepsRamp`), so a character goes up and down them in one smooth slope.",
    ),
    (
        ClassName::TerrainPath,
        "StripBenches",
        "Whether a paver planting strip 1.2 m or wider holds benches: a backed bench of wooden slats on cast iron ends, facing the sidewalk, in every third gap between its trees (or every 30 m with none), clear of junctions and street lights. On by default.",
    ),
    (
        ClassName::TerrainPath,
        "TreeGrateShape",
        "The shape of the tree grates in a paver planting strip: `Enum.TerrainPathTreeGrate.Square` (the default: square rings of bars) or `Round` (round rings of bars in a round frame, pavers filling round it).",
    ),
    (
        ClassName::TerrainPath,
        "CurbRamps",
        "Whether curb ramps are laid where two roads with curbs and sidewalks meet: at the middle of each corner the curb drops flush with the gutter and the sidewalk slopes down to it at about 1:12, its sides flared, with a yellow truncated dome pad at the bottom. A corner too short for one keeps its curb. On by default; both roads must have it on.",
    ),
    (
        ClassName::TerrainPath,
        "BikeLanes",
        "Bike lanes along each edge of a paved road: `Enum.TerrainPathBikeLane.None` (the default), `Painted` (a 1.5 m lane between the gutter or edge line and a solid white line) or `Buffered` (and a 600 mm buffer, hatched every 3 m, between two lines). Each has a bicycle symbol, lying along the lane facing the way riders go, and an arrow ahead of it, just past where it starts and every 50 m; for the last 15 m before a junction its lines are dotted and its buffer bare, so turning cars can merge across. All of it is flat worn paint (assets/materials/WornRoadPaint.material.json, which the editor writes into the project). The travel lanes share what's left, each at least 3 m; a road too narrow for that has none (the Roads panel widens it).",
    ),
    (
        ClassName::TerrainPath,
        "BikeLaneGreen",
        "Whether the bike lanes are painted green. Off by default.",
    ),
    (
        ClassName::TerrainPath,
        "BikeLaneJunctions",
        "Whether the bike lanes carry on through junctions as dotted lines (600 mm of paint, 1.8 m gaps), with dashes of green between them when `BikeLaneGreen` is on, where cars cross them. On by default.",
    ),
    (
        ClassName::TerrainPath,
        "BikeLaneSeparator",
        "What stands down the middle of a `Buffered` bike lane's buffer to keep cars out of the lane: `Enum.TerrainPathBikeSeparator.None` (the default: paint only), `FlexPosts` (white flexible posts 1.2 m tall with three reflective bands and a domed cap on rubber bases, every 6 m; they bend when hit), `Armadillos` (black rubber humps 600 mm long and 100 mm high with yellow reflective inserts on both sloped ends, every 2.4 m) or `CurbBlocks` (precast concrete blocks 1.8 m long and 150 mm high with a yellow reflector on the end traffic reaches first, 900 mm apart). They stop 15 m short of a junction, where the lane's lines turn dotted, so turning cars can cross. Armadillos and curb blocks collide.",
    ),
    (
        ClassName::TerrainPath,
        "Crosswalks",
        "Whether a crosswalk of continental bars (600 mm wide, 3 m long) is painted in front of the stop line where this road gives way to a bigger one, the stop line set 1.4 m back from it. Off by default (on for the Street preset).",
    ),
    (
        ClassName::TerrainPath,
        "StopLines",
        "Whether a solid white stop line is painted across its lanes coming in where it stops at a junction (a road with a centre line). True by default. An Intersection at a junction can turn them on or off there.",
    ),
    (
        ClassName::TerrainPath,
        "JunctionControl",
        "What it puts up where it gives way to a bigger road: `Enum.TerrainPathJunctionControl.None` (the default), `Yield` or `Stop` (a YIELD or STOP RoadSign at the near right corner of each of its ways in), `AllWayStop` (STOP signs with ALL WAY plaques on every way in, the bigger road's too) or `Signals` (a mast arm TrafficSignal at the far right corner of every way in, its arm over the lanes coming in; the bigger road's signals are green while this road's are red, 25 s green, 4 s yellow and a second of all red each way). A junction gets the more of what its two roads ask for. They're its results: RoadSigns named StopSign or YieldSign and TrafficSignals named JunctionSignal, made again with the road.",
    ),
    (
        ClassName::TerrainPath,
        "StreetName",
        "Its name on the street name signs hung on the signals' mast arms where it's crossed: what traffic crossing it reads. Empty by default, when its Spline's name is used once you've renamed it (a drawn road's own name, such as Street2, isn't shown).",
    ),
    (
        ClassName::TerrainPath,
        "Wear",
        "How worn it is, 0 to 1: the share of places along it that get a wear decal. On asphalt, cracks, patched potholes, tyre marks and oil stains; against curbs, gravel and leaves; down an unpaved path (not a gravel one), a worn dirt trail. 0, none, by default.",
    ),
    (
        ClassName::TerrainPath,
        "TireWear",
        "How much of its Wear on asphalt is from tyres, 0 to 1: worn wheel paths down its lanes and skid marks, at Wear times this. 1 for a busy road, 0 for none; 0.5 by default.",
    ),
    (
        ClassName::TerrainPath,
        "Dip",
        "Units Apply sinks the ground in the strip's middle, rising smoothly to its edges, as feet and wheels wear a trail. Applying again sinks it no further. 0 by default.",
    ),
    (
        ClassName::TerrainPath,
        "WheelTracks",
        "Whether Apply wears a dirt or gravel road (one that lays nothing, only its Layer's paint) into two ruts where the wheels run, 1.64 m apart and about 0.5 m wide, their edges ragged: they're painted with its Layer, sunk by Dip and 0.07 m more, and the strip between them hardly at all, so it keeps the field's own ground and grass but for bare patches here and there, with grass beside the ruts too. Its shoulder isn't painted. Applying again wears it no further. Off by default.",
    ),
    (
        ClassName::TerrainPath,
        "Camber",
        "Percent the road's surface falls from its crown (its middle, or each side of a median) down to each edge, so rain runs off, 0 to 8. Its edges stay where they are, so curbs, sidewalks and the ground beside it don't move. Where it comes into a bigger road it flattens over its last 10 units to meet that road's edge. A boardwalk has none. 2 by default.",
    ),
    (
        ClassName::TerrainPath,
        "FollowGround",
        "If true, the road follows the ground beside it (smoothed) instead of its Spline's points' heights: draw it from above and it lies on the hills. Apply shapes the ground under it to that line. False by default.",
    ),
    (
        ClassName::TerrainPath,
        "Barrier",
        "What runs along the road's edges: `Enum.TerrainPathBarrier.None` (the default), `Guardrail` (a steel W-beam, 310 mm tall with two crests, its top 787 mm up, on galvanized steel I-beam posts 1.905 m apart with steel blockouts), `ThrieBeam` (the same with a 508 mm beam of three crests, for heavier vehicles) or `ConcreteBarrier` (precast New Jersey concrete segments, 810 mm tall, pinned together, with forklift slots and a scupper through the foot, a reflector on top of each, and the runs' ends flaring away from the road), `FShape` (precast concrete F-shape segments 1070 mm tall for trucks, 6.1 m long, the toe's slope breaking to the upright face at 255 mm, pinned and slotted like the Jersey) or `ConstantSlope` (a 1070 mm concrete barrier cast in place, each face one plane 10.8° off upright, with a sawn joint every 6.1 m and a reflector on top), `Cable` (four 19 mm steel wire ropes from 530 to 890 mm up, strung on thin posts 3.2 m apart with a white band, coming down over 10.5 m to a concrete anchor at each end) or `WaterFilled` (moulded plastic segments 1.83 m long, 810 mm tall and 460 mm across the foot, orange and white by turns: a wide foot with two fork pockets, two round-cornered windows through a ribbed middle, a thick top rail notched in the middle with a fill cap, interlocking knuckles at the ends with a steel pin through them and a short chain between eye bolts over each joint; scuffed and grimy towards the foot; they don't flare). It stands just past the shoulder, or behind the curb and sidewalk, and stops where a side road joins; `BarrierEnds` says how a guardrail's runs end.",
    ),
    (
        ClassName::TerrainPath,
        "BarrierSides",
        "Which edges have the Barrier: `Enum.TerrainPathSides.Both` (the default), `Right` or `Left`, as seen going from the Spline's first point to its last. `Staggered` is the same as Both here.",
    ),
    (
        ClassName::TerrainPath,
        "MedianBarrier",
        "If true, a concrete barrier (the same precast Jersey segments, with yellow reflectors facing both ways) runs down the road's middle, stopping at junctions, and the centre line is painted each side of it. False by default.",
    ),
    (
        ClassName::TerrainPath,
        "MedianGlareScreen",
        "If true (and MedianBarrier is), a glare screen runs along the median barrier's top: dark green plastic paddles 30 inches tall and 9 inches wide, 2 ft apart, each turned 20 degrees to the road in a galvanized channel along each barrier segment, so the other way's headlights are hidden from a driver looking ahead. False by default. Pieces GlareScreenPaddles and GlareScreenChannels.",
    ),
    (
        ClassName::TerrainPath,
        "StreetLights",
        "The streetlights along the road: `Enum.TerrainPathLights.None` (the default), `Arm` (a cobra-head streetlight: a tapered galvanized pole 9.1 m tall on a bolted base plate and concrete footing, an upswept arm over the road and a cobra-head luminaire shining down), `Lantern` (a short black post with a glowing lantern) or `HighMast` (a 16-sided galvanized mast 30 m tall with a ring of six floodlights, one wide light shining down; stand them far apart). Each shines a real light, named StreetLight.",
    ),
    (
        ClassName::TerrainPath,
        "StreetLightBase",
        "What a cobra-head streetlight (`StreetLights` = `Arm`) stands on: `Enum.TerrainPathLightBases.Cover` (the default, a tapered square cover over the base plate and its anchor bolts) or `Plate` (the bare base plate, its four anchor bolts and nuts showing), on a round concrete foundation either way.",
    ),
    (
        ClassName::TerrainPath,
        "StreetLightSides",
        "Which edges have streetlights: `Enum.TerrainPathSides.Both` (the default, facing each other), `Right`, `Left` or `Staggered` (taking turns from one side to the other).",
    ),
    (
        ClassName::TerrainPath,
        "StreetLightSpacing",
        "Units between one streetlight and the next on the same side, 10 to 1000. 90 (about 31 m) by default.",
    ),
    (
        ClassName::TerrainPath,
        "StreetLightColor",
        "The color of the streetlights' lamps and the light they shine. A warm white by default.",
    ),
    (
        ClassName::TerrainPath,
        "StreetLightsSeparate",
        "If true, its streetlights stand as StreetFixtures inside it, each one to select, move or delete and shining its own light, instead of being drawn as part of the road. False in a road saved before there were separate streetlights, so it looks as it did; the Roads panel turns it on.",
    ),
    (
        ClassName::TerrainPath,
        "PlacedLights",
        "The spots it has stood a separate streetlight on, so one deleted from it stays gone. The road keeps it; it isn't set by hand. \"\" by default.",
    ),
    (
        ClassName::TerrainPath,
        "Delineators",
        "The posts marking the road's edges where no barrier stands, just past the shoulder or behind the curb: `Enum.TerrainPathDelineators.None` (the default), `WhitePosts` or `YellowPosts` (flexible posts 1.2 m tall on a black rubber base, with three bands of reflective sheeting near the top; they bend when hit, so they don't stop a car) or `SnowPoles` (orange fibreglass poles 1.8 m tall with a reflective band near the top, that show where the road is under snow). Pieces DelineatorPosts, DelineatorBands and DelineatorBases.",
    ),
    (
        ClassName::TerrainPath,
        "DelineatorSides",
        "Which edges have Delineators: `Enum.TerrainPathSides.Both` (the default), `Right` or `Left`, as seen going from the Spline's first point to its last. `Staggered` is the same as Both here. A side with a barrier has none.",
    ),
    (
        ClassName::TerrainPath,
        "DelineatorSpacing",
        "Units between one delineator and the next on the straight, 10 to 1000. 140 (about 50 m) by default. On a curve they stand closer, as highway rules space them (3√(R − 50) feet for a radius of R feet), so a bend shows ahead.",
    ),
    (
        ClassName::TerrainPath,
        "Gantries",
        "The overhead sign gantries over the road: `Enum.TerrainPathGantries.None` (the default), `SignBridge` (a galvanized box truss 1.5 m deep and 1.2 m front to back across the whole road, its bottom chord 6.4 m over the road, on a braced two-column frame each side on a concrete pedestal, behind any barrier) or `Cantilever` (the same truss on one frame on the right-hand side, reaching over that side's lanes to the middle). Streetlights and edge posts keep clear of them. Pieces GantryFrames, GantryBases, GantryBolts and GantryCatwalks.",
    ),
    (
        ClassName::TerrainPath,
        "GantrySpacing",
        "Units between one sign gantry and the next along the road, 60 to 5000, the first half a spacing in. 400 (140 m) by default. None stands at a junction or on a bridge.",
    ),
    (
        ClassName::TerrainPath,
        "GantryCatwalk",
        "On, each sign gantry has a catwalk along its front for servicing a message board: a 1 m steel floor 1 m under the truss, hung from its bottom chords, with a 1.07 m rail and a toe board. Off by default.",
    ),
    (
        ClassName::TerrainPath,
        "GantryLaneSignals",
        "On, each sign gantry has a lane control signal hung under its bottom chord over the middle of each lane it serves: a black box with a 760 mm (30 in) square face and a visor, its green LED arrow pointing down at the lane (open). Off by default. Pieces GantrySignalHeads, GantrySignalHangers and GantrySignalLights.",
    ),
    (
        ClassName::TerrainPath,
        "GantryMessageBoard",
        "On, each sign gantry carries an LED message board in front of its truss over each direction's lanes (a cantilever's over its right-hand lanes): a grey cabinet 4.5 to 8.8 m wide and 1.9 m tall, centred on the truss, its black face (in a grey frame) showing GantryMessage in amber 5 by 7 dot characters 350 mm tall. Off by default. Pieces GantryBoards, GantryBoardFaces, GantryBoardBrackets and GantryBoardLights.",
    ),
    (
        ClassName::TerrainPath,
        "GantryMessage",
        "What the message boards show (with GantryMessageBoard): up to three lines, a `/` between one and the next, in capitals; letters, digits and `- . , : ' ! ? & + %` show, anything else is left blank, and a line longer than the board is cut. Default \"ROAD WORK AHEAD/EXPECT DELAYS\"; empty leaves the boards dark.",
    ),
    (
        ClassName::TerrainPath,
        "GantryMessageBack",
        "What the message boards over the traffic coming back (left of the road's line) show, written as GantryMessage is. Empty by default: those boards show GantryMessage too.",
    ),
    (
        ClassName::TerrainPath,
        "GantryClosedLanes",
        "The lanes whose lane signals (with GantryLaneSignals) show a red X, closed, a comma between each: `R1` is the lane next to the middle on the right of the road's line (the traffic going along it), `R2` the next out, `L1` the lane next to the middle on its left. Every other lane's signal shows a green arrow, open. Empty by default (every lane open). A script can set it to open and close lanes as the game runs: `road.GantryClosedLanes = \"R2\"`. Pieces GantrySignalClosedLights.",
    ),
    (
        ClassName::TerrainPath,
        "Mileposts",
        "The mileposts along the road's right edge, as the MUTCD's reference location signs: `Enum.TerrainPathMileposts.None` (the default), `Miles` (one at each whole mile, 4,598 units apart) or `Tenths` (one every tenth of a mile, showing the tenth after a point). Each is a green plate with a white border reading MILE over the mile's stacked digits, 10 inches wide with 6 inch numerals (12 inches with 10 inch numerals on a road with a median), its foot 4 feet over the road's edge, on a galvanized U-channel post in a patch of gravel, behind any barrier. A two-way road has its plates back to back; a divided road has a post on each side across from one another. Each moves up to 50 feet to keep clear of a junction, a bridge or a gantry, or is left out. Pieces MilepostPosts, MilepostPlates, MilepostFaces (MilepostFacesLarge), MilepostBolts, MilepostGravel and MilepostGrass.",
    ),
    (
        ClassName::TerrainPath,
        "MilepostStart",
        "The mile the road's line starts at, 0 to 999: the first milepost shows the next whole mile (or tenth) after it, and each mile counts on along the line. 0 by default.",
    ),
    (
        ClassName::TerrainPath,
        "RoadsideFence",
        "The fence or wall along the road's sides out at its right of way (`TerrainPathRoadsideFence`): None (the default), WovenWire (a highway's field fence: 47 inches of woven wire under two strands of barbed wire on green steel T-posts, braced wooden posts at its ends), ChainLink (galvanized chain link on pipe posts), Ranch (three boards on wooden posts), SplitRail (rough split rails) or NoiseWall (14 ft of ribbed precast concrete panels between capped steel H-posts, stepping down slopes). It stands RoadsideFenceOffset units out past the road's outermost piece (its sidewalk, barrier, streetlights or poles), on the ground there, and stops short of each side road so its mouth stays open.",
    ),
    (
        ClassName::TerrainPath,
        "RoadsideFenceSides",
        "Which sides of the road its RoadsideFence stands on (`TerrainPathSides`): Both (the default), Right or Left, seen from the Spline's first point toward its last.",
    ),
    (
        ClassName::TerrainPath,
        "RoadsideFenceOffset",
        "Units from the road's outermost piece out to its RoadsideFence, 0 to 200. 12 by default (about 4 m).",
    ),
    (
        ClassName::TerrainPath,
        "RetainingWalls",
        "If true, a concrete wall holds the ground back wherever it stands more than about half a metre higher than the road beside it, as tall as the ground behind. False by default.",
    ),
    (
        ClassName::TerrainPath,
        "UtilityPoles",
        "Utility poles beside the road, strung with their lines: `Enum.TerrainPathUtilityPoles.None` (the default), `Wood` (12 m creosoted wooden poles with a timber crossarm and porcelain insulators) or `Concrete` (11 m spun concrete poles with a steel crossarm and polymer insulators). Each pole carries three primary lines, a neutral, three secondaries on a rack and two phone or cable lines, each sagging between poles; about one pole in four carries a transformer, and the poles at the ends of a row and where it turns are guyed to the ground.",
    ),
    (
        ClassName::TerrainPath,
        "UtilityPoleSides",
        "Which edge the utility poles stand on: `Enum.TerrainPathSides.Right` (the default), `Left` or `Both` (a row on each edge, the left's poles halfway between the right's). They stand behind the curb or sidewalk, or behind a barrier or the streetlights on that edge.",
    ),
    (
        ClassName::TerrainPath,
        "UtilityPoleSpacing",
        "Units between one utility pole and the next on the same edge, 40 to 400. 115 (about 40 m) by default.",
    ),
    (
        ClassName::TerrainPath,
        "UtilityPolesSeparate",
        "If true, its utility poles stand as StreetFixtures inside it, each one to select, move or delete, instead of being drawn as part of the road. False in a road saved before there were separate poles, so it looks as it did; the Roads panel turns it on.",
    ),
    (
        ClassName::TerrainPath,
        "UtilityPolesOtherSide",
        "If true, separate poles on one edge stand on the other edge from the one UtilityPoleSides picks. The side is picked the same way whichever way the road was drawn. False by default.",
    ),
    (
        ClassName::TerrainPath,
        "PlacedPoles",
        "The spots it has stood a separate pole on, so a pole deleted from it stays gone. The road keeps it; it isn't set by hand. \"\" by default.",
    ),
    (
        ClassName::TerrainPath,
        "Bridge",
        "What the road's bridges are, where its points' `Elevation` is `Enum.RoadElevation.Bridge` and it stands more than 3 units over the ground: `Enum.TerrainPathBridge.Girder` (the default: a concrete deck on prestressed concrete girders, on bents of round columns about 16 m apart), `SteelGirder` (steel plate girders, stiffened and braced, on hammerhead piers about 25 m apart), `Arch` (stone arches with stone walls up to the road: an old country bridge or a culvert), `Truss` (a steel truss each side of the deck), `Suspension` (two towers with cables the deck hangs from; a span under 14 m is a Girder), `Viaduct` (a concrete box deck on tall single columns) or `Pilings` (a timber trestle: pairs of round timber piles about 2.4 m apart under cap beams, with a rim board along each side and X bracing where tall, as a boardwalk stands on; a `Planks` path's `Girder` bridges are built this way too, and it stands on piles wherever it's more than 0.6 units over the ground). Girders rest on rubber bearing pads, and columns stand on stepped pedestals. Each but `Pilings` has a concrete abutment at both ends, and a parapet along each edge without a Barrier.",
    ),
    (
        ClassName::TerrainPath,
        "Tunnel",
        "What the road's tunnels are, where its points' `Elevation` is `Enum.RoadElevation.Tunnel` and it runs more than 18 units under the ground: `Enum.TerrainPathTunnel.Mountain` (the default: a round-topped concrete-lined bore with stone wing walls at its portals) or `Box` (a square concrete box, as under a road or a railway). Each has a walkway along each side (unless the road has sidewalks) and a portal at each end where Apply's cutting stops.",
    ),
    (
        ClassName::TerrainPath,
        "TunnelLights",
        "If true, a row of glowing lamps runs along each wall of the road's tunnels, with real lights named TunnelLight every 27 units. True by default.",
    ),
    (
        ClassName::TerrainPath,
        "Culverts",
        "What the road lays through its fill where the fill crosses a low point of the ground (a stream's bed), for water to pass under it: `Enum.TerrainPathCulvert.None` (the default) or `Box` (a precast concrete box culvert, sized to the fill's height, with a headwall, flared wing walls and a concrete apron at each end; Apply lowers the ground to each apron and opens the box's mouths). Only where the road stands off the ground on an embankment or a ramp's fill.",
    ),
    (
        ClassName::TerrainPath,
        "EmbankmentSides",
        "What covers the sloped sides where the road stands on raised earth (an `Enum.RoadElevation.Embankment`, or a ramp up to a bridge): `Enum.TerrainPathEmbankment.Earth` (the default: the ground as Apply shapes it), `Riprap` (rough stone, as a causeway over wetland or water has) or `Gabions` (stepped welded-wire baskets of stone, as a road over a stream or soft ground has).",
    ),
    (
        ClassName::TerrainPath,
        "RiprapDensity",
        "How much of a `Riprap` side's slope its loose stones cover, from 0.2 (a few stones scattered over the dark bedding) to 1 (the default: packed, no spot of the slope far from a stone). The row of bigger stones along the slope's foot is always laid, and the same stones stay as it changes.",
    ),
    (
        ClassName::TerrainPath,
        "BarrierEnds",
        "How each run of a `Guardrail` or `ThrieBeam` ends: `Enum.TerrainPathBarrierEnds.TurnedDown` (the default: it curves down into a heap of earth on the ground and flares away from the road), `ExtruderHead` (an energy-absorbing crash terminal: a tapered steel housing on the rail's end with a rimmed yellow and black striped impact face, a striped marker on the rail behind it, and a post with a ground strut and anchor cable under it) or `Rounded` (a rounded end shoe: a flat steel sheet as tall as the rail, bolted over its end and bent round in a half turn away from the road).",
    ),
    (
        ClassName::TerrainPath,
        "BarrierCushions",
        "What shields a `ConcreteBarrier` or `MedianBarrier` where its run begins in front of oncoming traffic: `Enum.TerrainPathCushions.None` (the default; the barrier's end flares away from the road), `SandBarrels` (an array of yellow sand-filled plastic barrels with black lids, 0.9 m across: rows of three, three, two and one before an edge barrier, two, two and one before a median's ends) or `CrashCushion` (a steel crash cushion 5.5 m long: telescoping thrie-beam side panels over steel diaphragms on a ground track, with a yellow nose striped yellow and black towards the traffic). On a road's edge only the end that traffic meets first has one; a median has one at both ends. Pieces SandBarrels and SandBarrelLids, or CrashCushionPanels, CrashCushionFrames, CrashCushionNoses and CrashCushionStripes.",
    ),
    (
        ClassName::TerrainPath,
        "Tracks",
        "With `Surface` set to `Track`: how many railway tracks lie side by side in its ballast bed, 1 to 4. 1 by default (2 for the Double Track kind).",
    ),
    (
        ClassName::TerrainPath,
        "TrackSpacing",
        "With `Surface` set to `Track` and two or more `Tracks`: units between the middles of two tracks side by side, from 10.3 (3.6 m, an old yard's) to 100. 11.7 by default (4.1 m, a main line's).",
    ),
    (
        ClassName::TerrainPath,
        "Ties",
        "With `Surface` set to `Track`: what the rails are laid on, across the track: `Enum.TerrainPathTies.Concrete` (the default: precast concrete ties 2.6 m long, 0.6 m apart, the rails clipped down on rubber pads) or `Wood` (creosoted wooden ties 2.59 m long, about 0.5 m apart, each a little askew, the rails on steel tie plates spiked down).",
    ),
    (
        ClassName::TerrainPath,
        "RailRust",
        "With `Surface` set to `Track`: 0 to 1, how rusty its rails are, their running faces too at 1, as on a line no train has used in years. 0 by default (0.8 for the Siding kind).",
    ),
    (
        ClassName::TerrainPath,
        "LineSpeed",
        "With `Surface` set to `Track`: the speed in km/h the railway is laid for. On its curves the outer rail is raised (cant) for trains at that speed, up to 150 mm, and none under 40 km/h; the Draw Road tool won't draw a curve tighter than such a line may take (a 455 m radius at 100 km/h, never under 100 m). 100 by default (120 for the Double Track kind, 60 for Branch Line, 20 for Siding).",
    ),
    (
        ClassName::TerrainPath,
        "BufferStops",
        "With `Surface` set to `Track`: whether each end of its track has a buffer stop, a rail-built frame with two buffers and a red lamp that a train can't run past, which collides. Not on a ring, or where a stretch of the track is cut away. True by default; false lets the track run on off the edge of a map.",
    ),
    (
        ClassName::TerrainPath,
        "Platforms",
        "With `Surface` set to `Track`: a station on it, its platforms on the `Right`, `Left` or `Both` sides of its tracks (seen from the line's start), or `None` (the default). A platform's edge is 1.65 m from its track's middle and 0.76 m over the rails' tops, it is 4 m deep with a light coping, dark paving and a yellow line 1 m back from the edge, ramps down at 1 in 8 at its ends, a fence along its back, lamps and benches, and a canopy over its middle when it is 40 m or longer. It collides.",
    ),
    (
        ClassName::TerrainPath,
        "PlatformLength",
        "With `Platforms` set: how long the platforms are in units, ramps and all, never longer than the line. 100 m (285.7 units) by default, at least 20 m.",
    ),
    (
        ClassName::TerrainPath,
        "PlatformAt",
        "With `Platforms` set: where along the line the middle of the station is, 0 at its first point to 1 at its last; 0.5 by default. The platforms stay on the line.",
    ),
    (
        ClassName::TerrainPath,
        "PlatformCanopy",
        "With `Platforms` set: the roof over the middle 40% of each platform 40 m or longer. `Modern` (the default): steel columns and arms under a profiled steel roof with a fascia, a gutter and light battens. `Traditional`: cast-iron columns and brackets under a slate roof with a valance of pointed boards and hanging lanterns. `None`: no canopy, and a glazed waiting shelter on each platform instead.",
    ),
    (
        ClassName::TerrainPath,
        "StationName",
        "With `Platforms` set: the name on the station's boards, white on dark blue, two to a platform. Empty by default, for no boards.",
    ),
    (
        ClassName::TerrainPath,
        "StationStyle",
        "With `Platforms` set: what kind of station (Enum.TerrainPathStationStyle). `Surface` (the default) is a main-line station as `Platforms` says. `Underground` and `Elevated` are a metro's: platforms 5 m deep and 1.04 m over the rails' tops, level with a metro car's floor, with a granite edge whose lights glow, a dark tactile strip and a hexagon tiled floor, and no ramps. `Underground` puts them under a coffered concrete vault lit from below along the platforms' backs, with escalators rising from one end and tunnels at both; `Elevated` gives them a canopy instead, for a railway raised on a viaduct (its `Bridge`).",
    ),
    (
        ClassName::GrassLayer,
        "Enabled",
        "If false, it isn't drawn. True by default.",
    ),
    (
        ClassName::GrassLayer,
        "BladeHeight",
        "How tall a tuft of grass stands, in units. Tussocks vary around it, and weeds, flower stalks and dead brush are sized from it. 1.4 by default.",
    ),
    (
        ClassName::GrassLayer,
        "BladeWidth",
        "How wide a blade is at its foot, in units. 0.045 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Density",
        "Tufts a square unit where it grows fully (a tuft is several blades). Fewer are drawn far away, each one wider, so it costs about the same seen from anywhere. 12 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Clumping",
        "0 to 1: how much it gathers into thick patches with bare or thin ground between, ClumpSize units across. 0 is even all over. 0.45 by default.",
    ),
    (
        ClassName::GrassLayer,
        "ClumpSize",
        "Units across its patches. 6 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Lean",
        "0 to 1: how far blades lean out from the middle of their tuft. 0.45 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Curvature",
        "0 to 1: how much blades bend over along their length. 0.5 by default.",
    ),
    (
        ClassName::GrassLayer,
        "WindResponse",
        "How far it gives in the World's GlobalWind: 1 is grass, 0 stands still. 1 by default.",
    ),
    (
        ClassName::GrassLayer,
        "RootColor",
        "The color of blades at their foot.",
    ),
    (
        ClassName::GrassLayer,
        "TipColor",
        "The color of blades at their tips.",
    ),
    (
        ClassName::GrassLayer,
        "DryColor",
        "The color of dry and dead blades, and of dead brush.",
    ),
    (
        ClassName::GrassLayer,
        "Saturation",
        "How strong its colors are: 1 as picked, 0 gray, up to 2 (dry blades and flowers change less). 0.85 by default, which tones grass down to sit with the rest of a scene.",
    ),
    (
        ClassName::GrassLayer,
        "Brightness",
        "How bright its colors are: 1 as picked, the default.",
    ),
    (
        ClassName::GrassLayer,
        "ColorVariation",
        "0 to 1: how much tufts' color differs from one to the next. 0.5 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Dryness",
        "0 to 1: how much of it has dried out, in patches. 0 is green all over, 1 straw. 0.15 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Translucency",
        "0 to 1: how much light comes through blades from behind. 0.35 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Weeds",
        "0 to 1: the share of tufts that are broad-leaved weeds (rosettes, docks and clover), gathered in loose patches. 0.08 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Flowers",
        "0 to 1: the share of tufts that are flowers on stalks, in drifts. 0.04 by default.",
    ),
    (
        ClassName::GrassLayer,
        "SeedHeads",
        "0 to 1: the share of tufts that are grasses gone to seed, with nodding heads. 0.04 by default.",
    ),
    (
        ClassName::GrassLayer,
        "DeadBrush",
        "0 to 1: the share of tufts that are dead twigs and stems, more where it's dry. 0.04 by default.",
    ),
    (
        ClassName::GrassLayer,
        "FlowerColor",
        "The color of some of its flowers; others are white or yellow.",
    ),
    (
        ClassName::GrassLayer,
        "MowingStripes",
        "Where the grass is mown short enough to be a lawn, whether the mower's passes show as stripes of lighter and darker green. Off by default.",
    ),
    (
        ClassName::GrassLayer,
        "StripeAngle",
        "Which way the mowing stripes run, in degrees from the world's X axis toward Z. 0 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Layer",
        "The name of the Terrain's TerrainLayer it grows on, thinning out where that layer is painted less than LayerThreshold. Empty (the default) grows on the whole terrain.",
    ),
    (
        ClassName::GrassLayer,
        "LayerThreshold",
        "0 to 1: how much of Layer the ground needs for it to grow fully; it thins out over the 0.2 below. 0.3 by default.",
    ),
    (
        ClassName::GrassLayer,
        "MaxSlope",
        "The steepest ground it grows on, in degrees. 40 by default.",
    ),
    (
        ClassName::GrassLayer,
        "SlopeFade",
        "Degrees past MaxSlope over which it thins out. 8 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Underwater",
        "If true, it grows under the Terrain's water too. False by default.",
    ),
    (
        ClassName::GrassLayer,
        "PaintSlot",
        "0 (the default) grows it over the whole Terrain by its rules. 1 to 8 grows it only where the Terrain Studio's Grass brush painted it, in that painted grass slot of the Terrain; the brush gives each grass type its own.",
    ),
    (
        ClassName::GrassLayer,
        "MaxDistance",
        "How far from the camera it's drawn, in units. 200 by default.",
    ),
    (
        ClassName::GrassLayer,
        "Seed",
        "Changes where each tuft stands. The same Seed gives the same grass. 1 by default.",
    ),
    (
        ClassName::Intersection,
        "Position",
        "The middle of the junction it changes, in units: the junction of the TerrainPath it's in nearest it, within a few road widths. The editor sets it when you click a junction and keeps it there when you move its roads.",
    ),
    (
        ClassName::Intersection,
        "Crosswalks",
        "Zebra crossings on every way into the junction: `Enum.IntersectionChoice.Automatic` (the default: each road as its own Crosswalks says), `On` or `Off`.",
    ),
    (
        ClassName::Intersection,
        "StopLines",
        "Stop lines where traffic stops at the junction: `Enum.IntersectionChoice.Automatic` (the default: each road as its own StopLines says, on roads with a centre line), `On` (also on roads without one) or `Off` (none, though traffic still stops there).",
    ),
    (
        ClassName::Intersection,
        "TurnArrows",
        "Arrows painted in each lane coming into the junction, saying where it can go (left, straight on, right, or two of them): `Enum.IntersectionChoice.Automatic` (the default: where two or more lanes come in), `On` (every lane, one lane in too) or `Off`.",
    ),
    (
        ClassName::Intersection,
        "Control",
        "What the junction is controlled by: `Enum.IntersectionControl.Automatic` (the default: the more of what its roads' JunctionControl asks for), `None` (the smaller roads give way, with nothing put up), `Yield` or `Stop` (a YIELD or STOP sign where each smaller road comes in), `AllWayStop` (every way in stops, with ALL WAY plaques) or `Signals` (a traffic signal over every way in).",
    ),
    (
        ClassName::Intersection,
        "CornerRadius",
        "How round its corners are: their radius in units, or 0 (the default) for each pair of roads' own. A corner too big to fit between its roads is made as big as fits.",
    ),
    (
        ClassName::Intersection,
        "MainRoad",
        "The TerrainPath that has the way through the junction: the others stop or give way to it. Empty (the default) for the biggest road, or every way stopping where the roads are alike.",
    ),
    (
        ClassName::StreetFixture,
        "Piece",
        "The street kit piece it is, by its name in the kit: the poles \"WoodUtilityPole\", \"WoodUtilityPoleTransformer\", \"ConcreteUtilityPole\" and \"ConcreteUtilityPoleTransformer\", and the utility boxes \"PadMountTransformer\", \"TelecomPedestal\", \"SpliceBox\" and \"FiberHandhole\", and \"FireHydrant\", \"HydrantMarker\", \"ValveLid\", \"CurbPaintFireLane\" and \"CurbPaintNoParking\", and the bus stop's \"BusShelter\", \"BusStopSign\", \"ArrivalSign\", \"BusStopPad\" and \"LitterBin\", and the parking lot's \"WheelStop\", \"CartCorral\", \"PayStation\", \"EvCharger\", \"LotLight\", \"SpeedHump\", \"SpeedTable\", \"ClearanceBar\" and \"PipeGuard\", and the railroad crossing's \"RailCrossing\", \"CrossingSignal\", \"CrossingSignalGateDown\" and \"RelayBungalow\". A name the kit doesn't have makes nothing and says so in Output.",
    ),
    (
        ClassName::StreetFixture,
        "Position",
        "The middle of its box, in units. A new one is a wooden pole's box with the pole's foot at the origin.",
    ),
    (
        ClassName::StreetFixture,
        "Orientation",
        "How it's turned, in degrees round X, Y and Z, as a part's. A pole's crossarm runs along its X and its lines along its Z.",
    ),
    (
        ClassName::StreetFixture,
        "Size",
        "Its box, in units, which its model is stretched to fill. A new one is the piece's real size (a wooden pole is 6.971 by 31.266 by 1.179 units).",
    ),
    (
        ClassName::StreetFixture,
        "LinesTo",
        "Another StreetFixture its lines run to: each line from one of its points (Primary1, Neutral, Secondary1, Telecom1…) to the point of the same name on that pole, sagging as real lines do. They're strung again whenever either pole moves, turns or changes. nil strings nothing.",
    ),
    (
        ClassName::StreetFixture,
        "CanCollide",
        "Whether characters and parts bump into its solid pieces (a pole's shaft). Its lines never collide. true by default.",
    ),
    (
        ClassName::StreetFixture,
        "JoinsRun",
        "If false, the road it stands in strings no lines to or from it, so it is left out of the road's run of poles. true by default.",
    ),
    (
        ClassName::StreetFixture,
        "RoadSpot",
        "Where the road it stands in stood it, when it did. The road keeps it; it isn't set by hand. Once a fixture is moved or changed it no longer matches, so it stays where it is when the road changes.",
    ),
    (
        ClassName::StreetFixture,
        "LightColor",
        "The color its lights shine and its lamps glow, for a piece that shines one (a streetlight, a parking lot light). Black, the default, keeps the piece's own color; a road sets its separate streetlights' to its StreetLightColor.",
    ),
    (
        ClassName::BuildingGenerator,
        "Seed",
        "Changes which bays get windows. The same Seed and settings give the same building. 1 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "Position",
        "Standing free: the middle of its foundation, in units. Ignored inside a Spline.",
    ),
    (
        ClassName::BuildingGenerator,
        "Orientation",
        "Standing free: only its turn round Y (degrees) counts, so the building stays upright; its front (with the door) faces -Z turned by it. Ignored inside a Spline.",
    ),
    (
        ClassName::BuildingGenerator,
        "Size",
        "The foundation: width (X), thickness (Y) and depth (Z) in units. Inside a Spline only the thickness counts, under the lowest point. 24, 1, 16 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "Floors",
        "How many storeys, 1 to 50. 2 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "FloorHeight",
        "Units from one floor to the next. 10 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "RoofStyle",
        "`Enum.BuildingRoofStyle.Gable` (the default) puts a pitched roof over a rectangular footprint, its ridge along the longer side; `Flat`, or any footprint that isn't a rectangle, a flat one.",
    ),
    (
        ClassName::BuildingGenerator,
        "RoofHeight",
        "Units from the eaves to a gable roof's ridge. 6 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "BayWidth",
        "About how many units of wall each window, door or plain bay takes: each side is cut into a whole number of equal bays. 8 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "WindowChance",
        "The share of bays (0 to 1) that get a window rather than plain wall, picked by Seed. 0.7 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "WallThickness",
        "Units. 1 by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "WallModel",
        "A model file stretched over each plain wall bay (its front, -Z, facing out). Empty (the default) uses a built-in part.",
    ),
    (
        ClassName::BuildingGenerator,
        "WindowModel",
        "A model file stretched over each window bay. Empty (the default) builds the window from parts with a glass pane.",
    ),
    (
        ClassName::BuildingGenerator,
        "DoorModel",
        "A model file stretched over the door bay. Empty (the default) leaves an open doorway in parts.",
    ),
    (
        ClassName::BuildingGenerator,
        "CornerModel",
        "A model file stretched over each corner, one a floor. Empty (the default) uses a built-in post.",
    ),
    (
        ClassName::BuildingGenerator,
        "WallMaterial",
        "The walls' Material. Brick by default.",
    ),
    (
        ClassName::BuildingGenerator,
        "WallColor",
        "The walls' color.",
    ),
    (
        ClassName::BuildingGenerator,
        "TrimColor",
        "The floors, corners, sills and lintels' color.",
    ),
    (
        ClassName::BuildingGenerator,
        "RoofColor",
        "The roof's color.",
    ),
    (
        ClassName::BuildingGenerator,
        "CanCollide",
        "If true (the default), its parts are solid.",
    ),
    (
        ClassName::RoadSign,
        "Position",
        "The middle of its box, in units: the sign stands on the box's bottom (its foot), so with Size.Y 8.3 it's 4.15 above the ground.",
    ),
    (
        ClassName::RoadSign,
        "Orientation",
        "Its turn (degrees, as any part's); its face looks along its front (-Z turned by it). Keep it upright to stand it on a post.",
    ),
    (
        ClassName::RoadSign,
        "Size",
        "X: how big its plates are, 2.18 (the default) being each sign's conventional road size from the sign book (3.27 is half again as big, for an expressway). Y: how high its top stands above its foot, 8.3 by default (7 feet to the bottom of a 30 inch sign). Z isn't used.",
    ),
    (
        ClassName::RoadSign,
        "Sign",
        "Which sign it is (Enum.RoadSignKind): regulatory (Stop, Yield, SpeedLimit, DoNotEnter, OneWay, turn bans, NoParking, RoadClosed, or Regulatory with your own words), warning (Turn, Curve, Chevron, StopAhead, SignalAhead, PedestrianCrossing, SchoolCrossing, RailroadAhead, or Warning), work zone in orange (RoadWorkAhead, Workers, RoadClosedAhead, OneLaneRoadAhead, BePreparedToStop, Detour, or WorkZone), guide (StreetName, Interstate, USRoute, StateRoute, or Guide) and the railroad Crossbuck. Stop by default.",
    ),
    (
        ClassName::RoadSign,
        "Text",
        "What a sign that shows something of yours says: the speed (SpeedLimit), the street (StreetName), the route number (Interstate, USRoute, StateRoute) or the lines of a Regulatory, Warning, WorkZone or Guide sign, split with | or a new line. Empty: the sign's usual wording (25 for a speed limit, Main St for a street).",
    ),
    (
        ClassName::RoadSign,
        "CrossStreet",
        "On a StreetName sign: the street on the upper blade, turned a quarter round. Empty: one blade only.",
    ),
    (
        ClassName::RoadSign,
        "Direction",
        "Which way its arrow, curve, chevron or walking figure points (Enum.RoadSignDirection Right or Left). Right by default.",
    ),
    (
        ClassName::RoadSign,
        "Plaque",
        "A small plate under the sign (Enum.RoadSignPlaque): AllWay (red, under a stop sign), Ahead, or Text (PlaqueText in the sign's own colours). None by default.",
    ),
    (
        ClassName::RoadSign,
        "PlaqueText",
        "What a Text plaque says, split into lines with | or a new line. Empty: 500 FT.",
    ),
    (
        ClassName::RoadSign,
        "Post",
        "What holds it up (Enum.RoadSignPost): UChannel (a punched galvanized channel), SquareTube (a perforated tube in a breakaway sleeve), RoundPipe (the plates in band clamps), Wood (a 4x4) or None (just the plates, to hang on something else). UChannel by default.",
    ),
    (
        ClassName::RoadSign,
        "Fluorescent",
        "Pedestrian and school signs in fluorescent yellow-green, as signs are made today (true, the default), or in yellow, the older pedestrian sign with its walker on a crosswalk's lines.",
    ),
    (
        ClassName::RoadSign,
        "Reflectivity",
        "How brightly its sheeting shines back at headlights, from 0 (painted) to 1 (the default, sheeting as on real signs); daylight looks the same either way.",
    ),
    (
        ClassName::RoadSign,
        "CanCollide",
        "Whether bodies bump into its post and plates. True by default.",
    ),
    (
        ClassName::FloorPlan,
        "Position",
        "Where the plan's ground is, in units: the top of its room floors, and the foot of its walls. Its walls, openings and rooms are placed from here.",
    ),
    (
        ClassName::TrafficSignal,
        "Position",
        "Its pole's foot on the ground, in units (a span wire's first pole; a pedestal's foot). The pole stands on the curb at the right of the traffic its heads face.",
    ),
    (
        ClassName::TrafficSignal,
        "Orientation",
        "Its turn (degrees, as any part's): its heads look along its front (-Z turned by it), toward the traffic they serve, and a mast arm or span wire reaches along its +X, over the road. Keep it upright.",
    ),
    (
        ClassName::TrafficSignal,
        "Mount",
        "What holds its heads (Enum.TrafficSignalMount): MastArm (a tapered galvanized pole with an arm Reach units over the road, the heads hung under it), Pedestal (one head on an aluminium post, 10 feet up) or SpanWire (the heads hung from a wire sagging between two wooden poles Reach units apart). MastArm by default.",
    ),
    (
        ClassName::TrafficSignal,
        "Reach",
        "How far its mast arm reaches over the road, or its span wire runs to its second pole, in units. 26 (30 feet) by default.",
    ),
    (
        ClassName::TrafficSignal,
        "Heads",
        "How many three-lamp heads hang over the road, one a lane (12 feet apart), from the arm's end inward or round the span's middle. 2 by default.",
    ),
    (
        ClassName::TrafficSignal,
        "TurnHead",
        "A head for the left turn lane, at the arm's end (Enum.TrafficSignalTurnHead): None, Arrows (red, yellow and green arrows, which go with the other heads: for a road whose oncoming traffic stops meanwhile) or FlashingYellowArrow (four arrows: while the others are green its yellow arrow flashes, turn when it's clear). None by default.",
    ),
    (
        ClassName::TrafficSignal,
        "PoleHead",
        "If true (the default), a head on the pole's side too, its bottom 9 feet up, for whoever stops beside it. A pedestal always has its one head.",
    ),
    (
        ClassName::TrafficSignal,
        "Clearance",
        "From the road to the bottom of the heads over it, in units. 14.4 (16.5 feet) by default; the arm or wire is as high as that takes.",
    ),
    (
        ClassName::TrafficSignal,
        "Backplates",
        "If true (the default), each head has a black backplate with a retroreflective yellow border round it, so it stands out against the sky.",
    ),
    (
        ClassName::TrafficSignal,
        "HousingColor",
        "The colour of its heads' housings and visors: black by default; federal yellow and dark green are common too.",
    ),
    (
        ClassName::TrafficSignal,
        "PreemptionDetector",
        "If true, an emergency vehicle preemption detector under the arm near the pole, looking up the road. False by default.",
    ),
    (
        ClassName::TrafficSignal,
        "StreetName",
        "On a mast arm, a green street name sign (18 in high, white words 10 in tall, 4 to 12 ft long) hung level under the arm by the pole, saying this; the heads move out along the arm past it. Empty (no sign) by default. Signals a road puts up at its junctions name the street they cross.",
    ),
    (
        ClassName::TrafficSignal,
        "Mode",
        "What it does (Enum.TrafficSignalMode): Cycle (green for GreenTime, yellow for YellowTime, red for RedTime, round and round), FlashingYellow or FlashingRed (once a second), Dark (off), or Manual (it shows Light, for a script to change). Cycle by default.",
    ),
    (
        ClassName::TrafficSignal,
        "Light",
        "What it shows (Enum.TrafficSignalLight): Green, Yellow, Red, GreenArrow (its turn heads' green arrow, the others red) or YellowArrow (their yellow arrow, the others red). In Manual, set it to change what it shows; in Cycle, the game keeps it saying what it shows, so a script can read it or listen for its change (in the editor it's left as you set it).",
    ),
    (
        ClassName::TrafficSignal,
        "GreenTime",
        "Seconds green each cycle. 25 by default.",
    ),
    (
        ClassName::TrafficSignal,
        "YellowTime",
        "Seconds yellow each cycle. 4 by default.",
    ),
    (
        ClassName::TrafficSignal,
        "RedTime",
        "Seconds red each cycle. 31 by default: green and yellow and two seconds, so the cross street goes in between with a second of all red each way.",
    ),
    (
        ClassName::TrafficSignal,
        "Offset",
        "Seconds into the cycle its green begins. Signals keep time by the clock (the time of day), so every signal and every player agree: signals with the same times and Offset change together, and a cross street's is GreenTime + YellowTime + 1 (30 by default). 0 by default.",
    ),
    (
        ClassName::TrafficSignal,
        "Reflectivity",
        "How brightly its backplates' yellow borders shine back at headlights, from 0 to 1 (new sheeting). 1 by default.",
    ),
    (
        ClassName::TrafficSignal,
        "CanCollide",
        "If true (the default), its pole, arm and heads are solid; its lamps never are.",
    ),
    (
        ClassName::PedestrianSignal,
        "Position",
        "Its post's foot on the ground, in units, or the middle of the pole it's clamped to (Mount Pole) on the ground.",
    ),
    (
        ClassName::PedestrianSignal,
        "Orientation",
        "Its turn (degrees, as any part's): its head looks along its front (-Z turned by it), across the street to whoever waits on the far side; its push button faces its +X, the arrow along the crosswalk. Keep it upright.",
    ),
    (
        ClassName::PedestrianSignal,
        "Mount",
        "What holds it (Enum.PedestrianSignalMount): Post (its own 4.5 inch aluminium post, the head on top, its bottom 8 feet up) or Pole (clamped to a pole standing at its Position, such as a TrafficSignal's). Post by default.",
    ),
    (
        ClassName::PedestrianSignal,
        "Signal",
        "The TrafficSignal for traffic going the same way: it shows WALK when that one turns green. With none it shows the raised hand.",
    ),
    (
        ClassName::PedestrianSignal,
        "Countdown",
        "If true (the default), the head counts down the seconds left while the hand flashes, beside the symbols; false puts the hand and the person side by side.",
    ),
    (
        ClassName::PedestrianSignal,
        "Button",
        "If true (the default), a push button with its sign 42 inches up, with a ProximityPrompt named Prompt in its part (PushButton) for players: listen to its Triggered.",
    ),
    (
        ClassName::PedestrianSignal,
        "ButtonArrow",
        "The way the push button sign's arrow points along the crosswalk (Enum.RoadSignDirection Right or Left). Right by default.",
    ),
    (
        ClassName::PedestrianSignal,
        "WalkTime",
        "Seconds of WALK at the start of the green; then the hand flashes, counting down, until the yellow. 7 by default.",
    ),
    (
        ClassName::PedestrianSignal,
        "Mode",
        "What it does (Enum.PedestrianSignalMode): Follow (as its Signal), Manual (it shows Light, for a script to change) or Dark. Follow by default; it's dark too while its Signal flashes or is dark.",
    ),
    (
        ClassName::PedestrianSignal,
        "Light",
        "What it shows (Enum.PedestrianSignalLight): Walk, FlashingDontWalk or DontWalk. In Manual, set it to change what it shows; in Follow, the game keeps it saying what it shows (in the editor it's left as you set it).",
    ),
    (
        ClassName::PedestrianSignal,
        "HousingColor",
        "The colour of its head's housing and hood: black by default.",
    ),
    (
        ClassName::PedestrianSignal,
        "CanCollide",
        "If true (the default), its post and head are solid; its lamps and push button never are.",
    ),
    (
        ClassName::Train,
        "Position",
        "Where it was put, in units: it stands on the railway's track nearest here (on a double track, the nearer track), with its middle level with this point, and sets off from here in a game.",
    ),
    (
        ClassName::Train,
        "Speed",
        "Its top speed in km/h, 5 to 300; on a railway whose LineSpeed is lower, that. 100 by default.",
    ),
    (
        ClassName::Train,
        "StopTime",
        "Seconds it waits at each station, and at each end of the line before it turns back. 30 by default.",
    ),
    (
        ClassName::Train,
        "Direction",
        "Which way it sets off (Enum.TrainDirection): Forward toward the railway's last point, Backward toward its first. Its first car's cab always faces the last point.",
    ),
    (
        ClassName::Train,
        "Stock",
        "What its cars are (Enum.TrainStock): Regional (the default), a diesel unit with two doors a side, or Metro, a 22.6 m metro car with three wide doors a side that slide into its walls.",
    ),
    (
        ClassName::Train,
        "Railway",
        "The TerrainPath it runs on. Nil (the default) takes the railway nearest its Position.",
    ),
    (
        ClassName::Train,
        "Cars",
        "How many cars, 1 to 8: a cab at each end, the cars between without. 2 by default.",
    ),
    (
        ClassName::Train,
        "StartDelay",
        "Seconds it waits, standing where it was put, before it sets off. 0 by default.",
    ),
    (
        ClassName::Train,
        "CanCollide",
        "Whether its cars block characters and parts.",
    ),
    (
        ClassName::Train,
        "Departed",
        "When it set off, in seconds of the clock every device shares (the seconds since 1970): set by the game as it starts, so every device puts it in the same place. 0 while editing. Set it to 0 in a game to send it off again from where it was put.",
    ),
    (
        ClassName::Station,
        "Position",
        "Where it was put, in units: its platforms' middle is level with the point on the railway's line nearest here, beside its tracks.",
    ),
    (
        ClassName::Station,
        "StationName",
        "The name its name boards show, and a line's stops and announcements read. Empty by default: no boards.",
    ),
    (
        ClassName::Station,
        "Platforms",
        "Which sides of the tracks its platforms stand on (Enum.StationPlatforms), seen from where the railway starts: Both (the default), Right or Left.",
    ),
    (
        ClassName::Station,
        "PlatformLength",
        "How long its platforms are, in units (a unit is 0.35 m): 400 (140 m, six metro cars) by default. Shorter where the railway's ends or another station leave less room.",
    ),
    (
        ClassName::Station,
        "PlatformCanopy",
        "A canopy over its platforms' middle (Enum.TerrainPathPlatformCanopy): None (the default), Modern steel, or Traditional cast iron and slate.",
    ),
    (
        ClassName::Station,
        "Railway",
        "The TerrainPath with a Track surface it stands beside. Nil (the default) takes the railway nearest its Position.",
    ),
    (
        ClassName::Station,
        "CanCollide",
        "If true (the default), its platforms and walls are solid.",
    ),
    (
        ClassName::Ferry,
        "Position",
        "Where it floats, in units: its middle, its waterline on the water under here (within 40 units below), or level with here when there's no water.",
    ),
    (
        ClassName::Ferry,
        "Orientation",
        "Its turn in degrees: its length runs along its front (-Z), so turned as a FerrySlip is, it lies end on to the slip's ramp.",
    ),
    (
        ClassName::Ferry,
        "Destination",
        "The FerrySlip it sails to in a game, and back from, for good: from the slip it lies at (or from where it was put), out along that slip's ramp and in along this one's, its other end first, never turning round. Nil (the default) stands where it is. People and loose parts on it, such as a parked car, go with it.",
    ),
    (
        ClassName::Ferry,
        "Speed",
        "Its top speed in km/h; it speeds up and slows down gently. 22 by default (about 12 knots).",
    ),
    (
        ClassName::Ferry,
        "StopTime",
        "Seconds it stands at each slip, at least 17: its ramp there comes down over the first 8 and goes up over the last 8. 60 by default.",
    ),
    (
        ClassName::Ferry,
        "StartDelay",
        "Seconds it stands at its first slip, its ramp down, before it first sets off. 0 by default.",
    ),
    (
        ClassName::Ferry,
        "Departed",
        "When it set off, in seconds of the clock every device shares (the seconds since 1970): set by the game as it starts, so every device puts it in the same place. 0 while editing. Set it to 0 in a game to send it off again from its first slip.",
    ),
    (
        ClassName::FerrySlip,
        "Position",
        "The middle of its ramp's hinge on the quay's top, in units.",
    ),
    (
        ClassName::FerrySlip,
        "Orientation",
        "Its turn in degrees: its ramp reaches out along its front (-Z), over the water; its approach runs back behind it.",
    ),
    (
        ClassName::Airliner,
        "Position",
        "Where it stands, in units: the ground under its middle, where its wheels stand.",
    ),
    (
        ClassName::Airliner,
        "Orientation",
        "Its turn in degrees: its nose faces its front (-Z), and its doors are on its left.",
    ),
    (
        ClassName::Airliner,
        "Stairs",
        "Whether a set of boarding stairs stands at its front door on the left, its platform level with the door's sill. On by default.",
    ),
    (
        ClassName::TransitLine,
        "LineName",
        "The name its signs show and its announcements read, such as \"Copper Line\". Copper Line by default.",
    ),
    (
        ClassName::TransitLine,
        "LineColor",
        "Its colour on its badge, signs, maps and route.",
    ),
    (
        ClassName::TransitLine,
        "Mode",
        "What runs it (Enum.TransitMode): Metro (metro cars, doors both sides, room to stand), Train (regional train cars) or Bus. Metro by default.",
    ),
    (
        ClassName::TransitLine,
        "Badge",
        "The letter or number on its round badge, up to 3 characters. C by default.",
    ),
    (
        ClassName::TransitLine,
        "Every",
        "Minutes between one train or bus and the next at each stop, 1 to 120. 6 by default.",
    ),
    (
        ClassName::TransitLine,
        "Ends",
        "What its trains do at the last stop (Enum.TransitLineEnds): TurnBack runs back to the first stop, Loop goes on round to the first (its railways must join up in a ring). TurnBack by default.",
    ),
    (
        ClassName::TransitLine,
        "Cars",
        "Cars in each train, 1 to 8. 6 by default.",
    ),
    (
        ClassName::TransitLine,
        "Speed",
        "Its trains' top speed in km/h, 5 to 300; on a railway whose LineSpeed is lower, that. 90 by default.",
    ),
    (
        ClassName::TransitLine,
        "StopTime",
        "Seconds its doors stay open at each stop, 0 to 600. 20 by default.",
    ),
    (
        ClassName::TransitStop,
        "StopName",
        "The name its line's signs show and its announcements read. Empty (the default) takes the name of the station it's at, else Stop and its number.",
    ),
    (
        ClassName::TransitStop,
        "Position",
        "Where it was put, in units: its line stops at the station platform nearest here, within 25 m of the track.",
    ),
    (
        ClassName::TransitStop,
        "Station",
        "The station it's at: a Station, or a railway (a TerrainPath with a Track surface), where it takes that railway's station nearest its Position. Nil (the default) takes the station nearest its Position, within 25 m of the track.",
    ),
    (
        ClassName::TransitStop,
        "Across",
        "On a bus line, the stop across the road where buses going the other way call: its other side (each names the other, and it takes this one's name). Nil (the default): buses both ways call here. The Lines panel makes both when you click beside a road.",
    ),
    (
        ClassName::TransitStop,
        "Shelter",
        "On a bus line, whether the stop has a glass shelter with a bench, behind the pavement facing the road. The stop's sign (its pole and flag with its name and the lines calling there) stands either way, where a bus's front door stops. True by default.",
    ),
    (
        ClassName::SignalCabinet,
        "Position",
        "The ground under its middle, in units, or under the middle of the pole it's strapped to (Kind PoleMounted).",
    ),
    (
        ClassName::SignalCabinet,
        "Orientation",
        "Its turn (degrees, as any part's): its door looks along its front (-Z turned by it). Keep it upright.",
    ),
    (
        ClassName::SignalCabinet,
        "Kind",
        "Which cabinet (Enum.SignalCabinetKind): BaseMounted (44 by 56 by 26 inches on a concrete pad), Tall (24 by 66 by 30, on a pad) or PoleMounted (24 by 40 by 16, 30 inches up on two band clamps round a 12 inch pole behind it). BaseMounted by default.",
    ),
    (
        ClassName::SignalCabinet,
        "BatteryBackup",
        "If true, the battery backup cabinet that keeps the signals running in a power cut stands on its left (its +X). False by default.",
    ),
    (
        ClassName::SignalCabinet,
        "ServiceMeter",
        "If true, the power company's meter pedestal stands on its own pad on its right (its -X). False by default.",
    ),
    (
        ClassName::SignalCabinet,
        "Painted",
        "If true, it's painted in PaintColor; false (the default) leaves it bare aluminium.",
    ),
    (
        ClassName::SignalCabinet,
        "PaintColor",
        "Its paint when Painted: a dark green by default.",
    ),
    (
        ClassName::SignalCabinet,
        "CanCollide",
        "If true (the default), it and its pad are solid.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Position",
        "The ground under its middle, in units.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Orientation",
        "Its turn (degrees, as any part's): its front, the side traffic sees, looks along its -Z. Keep it upright. A rumble strip runs along its X, across the lane.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Device",
        "Which device (Enum.WorkZoneDeviceKind): Cone (28 inches, two white bands), SmallCone (18 inches, plain), ChannelizerCone (42 inches, two white stripes, a handle), TubularMarker (a 42 inch tube on a rubber base), Drum (36 inches on a rubber ring), TypeIIBarricade (two striped rails on a steel A-frame), TypeIIIBarricade (three rails on posts, with a ROAD CLOSED sign), FoldingBarricade (a plastic A-frame), HazardBeacon (a 12 inch amber lamp on a post with a solar panel), RumbleStrip (an 11 foot rubber strip), ArrowBoard (a 96 by 48 inch panel of amber lamps on a trailer, showing ArrowMode), RollUpSign (a 48 inch fabric sign, its face Sign, on a spring stand), MessageBoard (three lines of eight 18 inch amber LED characters on a trailer, showing Message) or SpeedTrailer (a small white trailer with a white panel, SPEED over ShownSpeed in LED digits). Cone by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "WarningLight",
        "Warning lights on a drum or barricade (Enum.WorkZoneLight): None, Flashing (about once a second, every one together) or Steady. A HazardBeacon always has its lamp: it flashes unless this is Steady. None by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "PassSide",
        "The side traffic passes it on, seen from its front (Enum.RoadSignDirection Right or Left): a barricade's orange stripes slope down toward it. Right by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "RoadClosed",
        "If true (the default), a TypeIIIBarricade carries the ROAD CLOSED sign (R11-2) on its rails.",
    ),
    (
        ClassName::WorkZoneDevice,
        "ArrowMode",
        "What an ArrowBoard shows, its arrows pointing toward PassSide (Enum.WorkZoneArrowMode): FlashingArrow, SequentialArrow (its shaft lit a third at a time, then its head), SequentialChevron (three chevrons one after another), DoubleArrow (traffic passes either side) or Caution (the four corner lamps). Each shows 37.5 times a minute, every board together. FlashingArrow by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Sign",
        "A RollUpSign's face (Enum.RoadSignKind), in its usual words, its arrow or figure toward PassSide. RoadWorkAhead by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Message",
        "What a MessageBoard says: up to three lines of up to eight characters (letters, digits and - . , / ! ? : < > & '), split at |, each centred. ROAD|WORK|AHEAD by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "SecondMessage",
        "A second message a MessageBoard shows in turn with Message, each for 2.5 seconds, every board together. Empty (the default): Message stays.",
    ),
    (
        ClassName::WorkZoneDevice,
        "SpeedLimit",
        "A SpeedTrailer's limit, miles an hour (5 to 85): over it the speed flashes, and its SPEED LIMIT sign (LimitSign) shows it. 25 by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "LimitSign",
        "If true, a SpeedTrailer carries the SPEED LIMIT sign over its panel. False by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "ShownSpeed",
        "The speed a SpeedTrailer's display shows, miles an hour (0 to 99): set it from a script with a passing car's speed. Over SpeedLimit it flashes; 0 (the default) shows nothing.",
    ),
    (
        ClassName::WorkZoneDevice,
        "Reflectivity",
        "How brightly its white bands, rails and sign shine back at headlights, 0 to 1. 1 by default.",
    ),
    (
        ClassName::WorkZoneDevice,
        "CanCollide",
        "If true (the default), it's solid; its lamps never are.",
    ),
    (
        ClassName::FloorPlan,
        "Orientation",
        "Only its turn round Y (degrees) counts, so the plan stays level: the plan's X and Y turn with it.",
    ),
    (
        ClassName::FloorPlan,
        "WallHeight",
        "How tall its walls are, in units, unless a wall sets its own Height. 10 by default.",
    ),
    (
        ClassName::FloorPlan,
        "WallThickness",
        "How thick its walls are, in units, unless a wall sets its own Thickness. 1 by default.",
    ),
    (
        ClassName::FloorPlan,
        "WallMaterial",
        "What its walls are made of.",
    ),
    (
        ClassName::FloorPlan,
        "WallMaterialVariant",
        "A material file (a `.material.json`, as a part's MaterialVariant) its walls are drawn with instead of WallMaterial, tinted by WallColor. Empty for none. Dropping a material on a wall in the editor sets it.",
    ),
    (ClassName::FloorPlan, "WallColor", "Its walls' color."),
    (
        ClassName::FloorPlan,
        "TrimColor",
        "The color of its door and window frames, baseboards and crowns.",
    ),
    (
        ClassName::FloorPlan,
        "TrimSheet",
        "A trim layout (`.trim.json`, as the Hub's Trim Sheet Maker saves beside its texture) to draw its trims with: baseboards, crowns, door and window frames and window ledges each take their role's strip (baseboard, crown, casing, sill) of the sheet, running along them. Roles the sheet lacks keep TrimColor. Empty (the default) for none.",
    ),
    (
        ClassName::FloorPlan,
        "TrimMaterialVariant",
        "A material file (as a part's MaterialVariant) its door and window frames, casings, sills, baseboards and crowns are drawn with, as pictured, its grain running along each piece, instead of TrimColor's paint. A TrimSheet still wins where it has the role. The Floor Plan panel's Trim row sets it from the material picker. Empty (the default) for none.",
    ),
    (
        ClassName::FloorPlan,
        "SoffitVents",
        "Vents in the boxed soffits under its roofs' eaves (`PlanSoffitVents`), porch roofs' too: None (the default), Strip (a slotted aluminium strip down the middle of each soffit, stopping short of its ends) or Grilles (a louvred grille about 40 cm long every 8 units). Only under eaves boxed in (a PlanRoof's Eaves Boxed).",
    ),
    (
        ClassName::FloorPlan,
        "FloorThickness",
        "How thick its rooms' floors and ceilings are, in units. 0 lays no floors or ceilings. 1 by default.",
    ),
    (
        ClassName::FloorPlan,
        "CanCollide",
        "If true (the default), its walls, frames and floors are solid.",
    ),
    (
        ClassName::FloorPlan,
        "Cladding",
        "If true, its outside walls get a layer of CladdingMaterial on their outside faces: CladdingThickness of the wall's thickness (the wall stays WallThickness thick), cut round doors and windows and closed round the outside corners. Off by default.",
    ),
    (
        ClassName::FloorPlan,
        "CladdingMaterial",
        "The cladding's material (Brick by default).",
    ),
    (
        ClassName::FloorPlan,
        "CladdingMaterialVariant",
        "A material file the cladding is drawn with instead of CladdingMaterial, tinted by CladdingColor. Empty for none.",
    ),
    (
        ClassName::FloorPlan,
        "CladdingColor",
        "The cladding's color.",
    ),
    (
        ClassName::FloorPlan,
        "CladdingThickness",
        "Units of the outside walls' thickness the cladding takes (0.3 by default; at most half the wall).",
    ),
    (
        ClassName::FloorPlan,
        "PlinthHeight",
        "How high up the outside walls a plinth (a base course of PlinthMaterial, standing a little proud) runs under the cladding, in units from the floor. 0 (the default) for none.",
    ),
    (
        ClassName::FloorPlan,
        "PlinthMaterial",
        "The plinth's material (Granite by default).",
    ),
    (ClassName::FloorPlan, "PlinthColor", "The plinth's color."),
    (
        ClassName::FloorPlan,
        "Foundation",
        "If true, a stem wall as thick as each outside wall runs down FoundationDepth below the floors onto a wider footing, mitered round the corners, so the house stands on it on a slope or set above the ground. Only the ground floor has one. False by default.",
    ),
    (
        ClassName::FloorPlan,
        "FoundationDepth",
        "How far below the floors' undersides the foundation reaches, in units (4 by default), at least: over terrain it reaches further down when the ground is lower (see FoundationBelowGround).",
    ),
    (
        ClassName::FloorPlan,
        "FoundationBelowGround",
        "How far below the lowest terrain under the house the foundation's footing goes, in units (2 by default), so on a slope no corner stands over a gap. Over no terrain, FoundationDepth alone counts.",
    ),
    (
        ClassName::FloorPlan,
        "FoundationMaterial",
        "What the foundation is made of (Concrete by default).",
    ),
    (
        ClassName::FloorPlan,
        "FoundationColor",
        "The foundation's color.",
    ),
    (
        ClassName::FloorPlan,
        "Breakable",
        "If true, in Play its glass shatters, its doors' leaves come off their hinges and its railings break when something hits them hard enough (false by default). What breaks stays broken on every player's screen until Play stops. An old Weathering over the plan weakens its wooden doors and railings.",
    ),
    (
        ClassName::FloorPlan,
        "OutsideFinish",
        "The finish on the outside faces of its outside walls (`PlanWallFinish`): Brick, LapSiding, BoardAndBatten, Fieldstone, Stucco, WoodShingles, Concrete, MetalCladding (the outside sheet), Ashlar, Ledgestone, ConcreteBlock, PaintedBrick, LimewashedBrick, Adobe, HalfTimber, Shiplap, TongueAndGroove, FishScaleShingles, Logs (more outside ones), Drywall, FloralWallpaper, GeometricWallpaper, Wainscoting, OldBrick, WoodPaneling, SubwayTile or VenetianPlaster (the inside sheet), laid into the wall at its real size and cut round doors and windows. Default and Plain leave the wall as it is (with its Cladding if that's on). A PlanWall's own OutsideFinish wins over it. The editor writes the finish's material file and maps into the project (assets/materials/finishes) the first time it's used.",
    ),
    (
        ClassName::FloorPlan,
        "OutsideFinishColor",
        "The color the outside finish is tinted; white (the default) shows it as pictured. Lap siding and drywall are white, so this paints them.",
    ),
    (
        ClassName::FloorPlan,
        "InsideFinish",
        "The finish on the inside faces of its walls (every face round a space the walls close, both sides of a wall between rooms): one of the PlanWallFinish items, as OutsideFinish. A PlanRoom's WallFinish and a PlanWall's InsideFinish win over it; Default and Plain leave the wall's own material and the rooms' paint.",
    ),
    (
        ClassName::FloorPlan,
        "InsideFinishColor",
        "The color the inside finish is tinted; white (the default) shows it as pictured.",
    ),
    (
        ClassName::PlanWall,
        "Start",
        "One end of the wall on its FloorPlan, in units: X across, Y deep. Walls whose ends are at the same place share a corner.",
    ),
    (
        ClassName::PlanWall,
        "End",
        "The other end of the wall on its FloorPlan, in units.",
    ),
    (
        ClassName::PlanWall,
        "Height",
        "How tall it is, in units. 0 (the default) takes its FloorPlan's WallHeight.",
    ),
    (
        ClassName::PlanWall,
        "Thickness",
        "How thick it is, in units. 0 (the default) takes its FloorPlan's WallThickness.",
    ),
    (
        ClassName::PlanWall,
        "Rise",
        "How much higher its top is at End than at Start, in units: a sloping top, negative to slope down. Openings stay under it. 0 (the default) is level. The editor's up arrow on a corner sets it for every wall there.",
    ),
    (
        ClassName::PlanWall,
        "OutsideFinish",
        "Its own outside finish (`PlanWallFinish`), over the plan's OutsideFinish; Default (the default) takes the plan's, Plain leaves this wall bare. Only a wall on the outside of the building has an outside face.",
    ),
    (
        ClassName::PlanWall,
        "OutsideFinishColor",
        "The color its own outside finish is tinted; white shows it as pictured.",
    ),
    (
        ClassName::PlanWall,
        "InsideFinish",
        "Its own inside finish (`PlanWallFinish`) on every face it has round a space, over its rooms' WallFinish and the plan's InsideFinish; Default (the default) takes theirs, Plain leaves it bare.",
    ),
    (
        ClassName::PlanWall,
        "InsideFinishColor",
        "The color its own inside finish is tinted; white shows it as pictured.",
    ),
    (
        ClassName::PlanOpening,
        "Wall",
        "The PlanWall it's cut into, in the same FloorPlan. With none, it cuts nothing.",
    ),
    (
        ClassName::PlanOpening,
        "Kind",
        "Door, Window (with a frame, sill and glass) or Opening (a plain hole).",
    ),
    (
        ClassName::PlanOpening,
        "Offset",
        "How far along its wall its middle is, in units from the wall's Start. Kept inside the wall.",
    ),
    (
        ClassName::PlanOpening,
        "Width",
        "How wide its hole is, in units.",
    ),
    (
        ClassName::PlanOpening,
        "Height",
        "How tall its hole is, in units, up to the top of its wall.",
    ),
    (
        ClassName::PlanOpening,
        "Sill",
        "How far above the floor its hole starts, in units. A door's is 0.",
    ),
    (
        ClassName::PlanOpening,
        "Leaves",
        "A door's leaves: 0 for an open doorway, 1, or 2 for a pair hung from both sides. A casement window has a pair of sashes when it's 2.",
    ),
    (
        ClassName::PlanOpening,
        "Glazed",
        "Whether a door's leaves have glass in them, split into PanesAcross by PanesUp panes, instead of solid wood with panels.",
    ),
    (
        ClassName::PlanOpening,
        "DoorStyle",
        "How a door's leaves are made when they aren't Glazed: Shaker (flat panels in a plain frame, the default), Slab (one flush slab), TwoPanel, FourPanel or SixPanel (raised panels with bevelled edges), Craftsman (panes of glass over a dentil shelf and tall flat panels), Plank (boards ledged and braced inside) or Dutch (split across over its handle, glass in its top half and a shelf on its bottom half).",
    ),
    (
        ClassName::PlanOpening,
        "PanesAcross",
        "How many panes of glass a window (or a glazed door leaf) is split into across, with bars between them.",
    ),
    (
        ClassName::PlanOpening,
        "PanesUp",
        "How many panes of glass a window (or a glazed door leaf) is split into up, with bars between them.",
    ),
    (
        ClassName::PlanOpening,
        "Grille",
        "How a window's or a door's glass is divided: Grid (PanesAcross by PanesUp panes with wooden bars, the default), Prairie (a narrow margin of panes round one large pane), Diamond (wooden bars crossing in diamonds), Leaded (small clear diamonds held in lead) or Stained (coloured glass held in lead, in its StainedPattern). Diamond and Leaded take PanesAcross and PanesUp as the diamonds across and up when either is over 1.",
    ),
    (
        ClassName::PlanOpening,
        "StainedPattern",
        "A Stained grille's pattern: Border (ruby and blue strips with amber corners round pale glass), Lozenge (an amber diamond ringed in ruby among pale diamonds, blue at the edges) or Sunrise (a gold half sun at its foot, its rays fanning out to a blue sky).",
    ),
    (
        ClassName::PlanOpening,
        "Hinge",
        "Which side a single door leaf or casement sash hangs on, seen from outside (the side it opens away from): Left or Right.",
    ),
    (
        ClassName::PlanOpening,
        "Open",
        "Degrees a hinged door's leaves stand open, swung into the room, while it's shut (ajar): from 0 to 120. IsOpen swings them to SwingAngle. A casement or awning window's sashes stand open this far, swung out (up to 90).",
    ),
    (
        ClassName::PlanOpening,
        "Operation",
        "How a door opens (`PlanDoorOperation`): Hinged (the default) swings its leaves into the room; Sliding slides them along the wall's inside face, a pair's right leaf over its left like a patio door; RollUp rolls one curtain up into a box over the head; Sectional (the Garage Door preset's) lifts hinged steel sections up tracks beside the doorway, round a curve over its head and back level under the ceiling, as most garage doors do (GarageStyle, GarageWindows).",
    ),
    (
        ClassName::PlanOpening,
        "GarageStyle",
        "A Sectional door's panels (`PlanGarageStyle`): ShortPanel (a row of short raised panels across each section, the default), LongPanel (long raised panels, about twice as wide) or Flush (flat sections with a fine groove along each).",
    ),
    (
        ClassName::PlanOpening,
        "GarageWindows",
        "Whether a Sectional door's top section is a row of windows, one to each of its panels (a short panel's place on a Flush door). Off by default.",
    ),
    (
        ClassName::PlanOpening,
        "IsOpen",
        "Whether a door, or a window that opens (any WindowType but Fixed), is open. In Play it moves there over about a second on every device; set it from a server Script to open or close it for everyone. Players' prompts toggle it unless it IsLocked.",
    ),
    (
        ClassName::PlanOpening,
        "SwingAngle",
        "Degrees a hinged door's leaves swing to when IsOpen, into the room: from 0 to 120 (90 by default). A casement window's sashes swing out this far (up to 90), an awning window's up to 45.",
    ),
    (
        ClassName::PlanOpening,
        "IsLocked",
        "A locked door's prompt says Locked and doesn't open or close it (a player trying fires Denied). Scripts can still set IsOpen.",
    ),
    (
        ClassName::PlanOpening,
        "KeyItem",
        "The name of the item (or Tool) that unlocks a locked door: its prompt then says Unlock, and a player holding one unlocks and opens the door with it. \"\" for none.",
    ),
    (
        ClassName::PlanOpening,
        "Interactive",
        "Whether players get a prompt in Play to open and close the door or window (true by default). Turn it off for ones only scripts move. The prompt's look comes from the game's PromptStyle.",
    ),
    (
        ClassName::PlanOpening,
        "Opens",
        "How an Interactive door or window opens for players: \"WhenUsed\" (the default) with its prompt, or \"WhenNear\" by itself as a player's character comes within 8 units of it, closing a second after the last one leaves. A WhenNear one has no prompt; a locked one opens only for a player near it holding its KeyItem.",
    ),
    (
        ClassName::PlanOpening,
        "Flip",
        "Swaps its inside and outside: which way a door opens and which side a window's ledge is on. The inside is otherwise the side its wall closes a room on.",
    ),
    (
        ClassName::PlanOpening,
        "LeafColor",
        "The color of a door's leaves.",
    ),
    (
        ClassName::PlanOpening,
        "HandleModel",
        "A model file in the project used as a door leaf's handle, one on each face at the lock side, its spindle at its origin, in place of the built-in lever. A file with `Right` and `Left` objects (seen from the front, the side its lever points to) is turned so each face's lever points to the hinges; any other file is used whole. Empty (the default) for the built-in lever.",
    ),
    (
        ClassName::PlanOpening,
        "DeadboltModel",
        "A model file in the project put 0.45 units over each leaf's handle, at its spindle: its `Outside` object on the outside face and its `Inside` object on the inside face, or the whole file on both. Empty (the default) for none.",
    ),
    (
        ClassName::PlanOpening,
        "KickplateModel",
        "A model file in the project stretched across the foot of each leaf's outside face, 0.12 units in from its edges and 0.03 above its foot, as tall as the model (at most a quarter of the leaf). Its `Kickplate` object is used if it has one. Empty (the default) for none.",
    ),
    (
        ClassName::PlanOpening,
        "PorchLight",
        "A light beside a door in an outside wall (`PlanPorchLight`), its top just under the door's top, that really shines (free PointLights or SpotLights named PorchLight, made with the door): None (the default), Lantern (a coach lantern hung off the wall on a plate and arm, 42 cm tall, on the side the door opens from, a clear bulb with a glowing filament inside its glass), Lanterns (one either side), Cylinder (a 28 cm up-and-down cylinder washing the wall with two soft beams) or Cylinders. The lights are warm white and cast shadows, so they don't shine into the house, and are on from dusk to dawn (while Lighting's sun stands under about 5°) and off by day. A light that would run off the wall or into another opening is left out.",
    ),
    (
        ClassName::PlanOpening,
        "Doorbell",
        "A doorbell beside a door's casing on the side it opens from, 1.22 m (48 in) up (`PlanDoorbell`): None (the default), Button (a narrow plate with a lit push button) or Video (a video doorbell, its camera over its button).",
    ),
    (
        ClassName::PlanOpening,
        "HouseNumber",
        "The house number put up beside a door, on the side away from its doorbell, in figures 12.7 cm (5 in) tall cut from flat metal and standing off the wall, painted FixtureColor. Its figures are drawn and anything else leaves a gap; up to 8 characters. Empty (the default) for none.",
    ),
    (
        ClassName::PlanOpening,
        "Mailbox",
        "A wall mailbox beside a door, under its house number: a box 38 cm wide with a steeply sloping lid on a hinge along the wall and two newspaper hooks, painted FixtureColor. False by default.",
    ),
    (
        ClassName::PlanOpening,
        "FixtureColor",
        "The paint of a door's porch lights, house number and mailbox. Near black by default.",
    ),
    (
        ClassName::PlanOpening,
        "Stoop",
        "If true, a door in an outside wall whose floor stands over the ground outside steps down onto a landing at its foot, 3.5 cm under its threshold, 1.05 m deep and 31 cm wider than its casing on each side, with steps of equal height (19 cm at most, 28 cm treads) down its front to the ground, all of it reaching down into the ground. It's the plinth's material, else the foundation's, else concrete. A door onto a porch's floor, within 5 cm of the ground or more than 1.75 m over it has none. False by default; doors placed with the Floor Plan tools have one.",
    ),
    (
        ClassName::PlanOpening,
        "WindowType",
        "How a window opens (`PlanWindowType`): Fixed (the default, glass in the frame), Casement (sashes hinged at their sides swinging out: one on its Hinge side, or a pair when Leaves is 2), Awning (one sash hinged at its top), DoubleHung (two sashes one over the other) or Sliding (two side by side). The panes split each sash's glass. Open stands a casement's or awning's sashes open, up to 90 degrees. Every kind but Fixed opens and closes in Play (IsOpen): casements and awnings swing out to SwingAngle, a double-hung window slides its lower sash up and a sliding one slides its inside sash across. Arched-top, Circle and Free windows keep fixed glass.",
    ),
    (
        ClassName::PlanOpening,
        "Glass",
        "The glass in a window or a glazed door (`PlanGlass`): Clear (the default), Tinted (dark) or Frosted (milky: light through, no view).",
    ),
    (
        ClassName::PlanOpening,
        "Stool",
        "If true (the default), a window more than 1 unit off the floor has a stool (its inside sill) standing out past the frame, with an apron under it.",
    ),
    (
        ClassName::PlanOpening,
        "Dressing",
        "What hangs inside a window (`PlanWindowDressing`), 5 to 8 cm behind the glass with a pale lining toward the street: None (the default), Curtains (one each side in soft folds, full height, a quarter to a third of the window each, sometimes nearly closed, on a thin rod), Blinds (a roller blind a quarter to three quarters of the way down) or Mixed (each window curtains, a thin sheer, a blind, curtains and a blind, or nothing). The cloth lets some light through. How far each window's are drawn and its cloth's shade differ a little from window to window, the same each time the house is made; far off each is one flat piece, not drawn past 120 m. Windows placed with the Floor Plan tools in an outside wall are Mixed.",
    ),
    (
        ClassName::PlanOpening,
        "DressingColor",
        "The cloth of a window's curtains or blind, each window a shade off it. A white linen by default.",
    ),
    (
        ClassName::PlanOpening,
        "Shutters",
        "A model file in the project hung on each side of a window, outside, as tall as the window and half as wide, 0.04 units off its edge and just off the wall's face: the model's `Left` and `Right` objects (as seen from the front) if it has them, else the whole file on both sides. It faces out along its -Z with its back on +Z and Y up. A shutter that would run off its wall is left off. Empty (the default) for none.",
    ),
    (
        ClassName::PlanOpening,
        "ShutterColor",
        "The shutters' paint: multiplies the color of their model's `Paint` material, keeping its grain.",
    ),
    (
        ClassName::PlanOpening,
        "Canopy",
        "What hangs over it outside (`PlanCanopy`): None (the default), Fabric (sloping canvas on a thin steel frame, sagging a little between its rafters, with a hemmed valance hanging from its front bar and arms from the wall up to that bar), Striped (the same in stripes of CanopyColor and CanopyStripeColor), Metal (a standing-seam sheet held up by two tie rods from the wall), Hood (a painted wooden door hood on two curved brackets, its metal cap in CanopyColor) or Chains (a flat metal canopy hung from the wall on two chains). It is as wide as the opening with a little more each side, its top just over the frame or casing (under the wall's top), its back against the wall's outside face over any cladding.",
    ),
    (
        ClassName::PlanOpening,
        "CanopyDepth",
        "How far its Canopy reaches out from the wall, in units. 0 (the default) takes the style's own: a fabric awning 2.2 over a window and 2.8 over a door, Metal 2.6, Hood 2.0, Chains 3.0.",
    ),
    (
        ClassName::PlanOpening,
        "CanopySides",
        "If true, a Fabric or Striped awning's ends are closed with cloth from under its slope down to a line from its valance's foot back to its arms' feet on the wall; false (the default) leaves them open, showing the frame's arms.",
    ),
    (
        ClassName::PlanOpening,
        "CanopyValance",
        "How a Fabric or Striped awning's valance (the cloth hanging from its front bar) ends (`PlanValance`): Scalloped (the default; round scallops, one to each stripe of a striped awning) or Straight, each with a hem along its foot.",
    ),
    (
        ClassName::PlanOpening,
        "CanopyColor",
        "The Canopy's cloth, sheet or slab colour (a hood's metal cap).",
    ),
    (
        ClassName::PlanOpening,
        "CanopyStripeColor",
        "A Striped awning's other stripes.",
    ),
    (
        ClassName::PlanOpening,
        "Top",
        "The shape of its top (`PlanOpeningTop`): Flat (the default), Segmental (a shallow arch), Round (a half round over its sides), Pointed (a Gothic arch) or Circle (the whole opening a circle, an oval when it isn't square; a door takes it as Round). An arched window's or door's glass in the arch is fixed; the window under it opens as its WindowType says. A circle window is fixed glass. Free cuts the outline `ShapePoints` draws (a door keeps its box); a free-shaped window is fixed glass.",
    ),
    (
        ClassName::PlanOpening,
        "TopRise",
        "Units an arched Top rises over the opening's straight sides, up to its Height (a door's to half its Height, a Segmental arch's to half its Width). 0 (the default) is the shape's own: a sixth of the Width for Segmental, half for Round, three quarters for Pointed.",
    ),
    (
        ClassName::PlanOpening,
        "ShapePoints",
        "A Free Top's outline: points round it, split by commas, each `x y bend`. `x` is 0 to 1 across the opening from its Start side, `y` 0 to 1 up it from its sill, and `bend` how far the edge to the next point bows out (its middle off the straight line, over its length; negative bows in, 0.5 is about a half round). Three to 24 points; an outline that crosses itself cuts the opening's box. Example: `\"0 0 0, 1 0 0, 1 0.7 0.5, 0 0.7 0\"` is a half round over straight sides.",
    ),
    (
        ClassName::PlanOpening,
        "HeadStyle",
        "What crowns it on the outside of its wall (`PlanOpeningHead`). Auto (the default) goes by the wall's outside: a Soldier course on brick, a stone Lintel on stone, nothing on anything else. Soldier is a course of bricks standing on end over it; FlatArch a gauged flat arch, its bricks fanning out from under its middle; Lintel a cast stone block; Keystone a stone lintel with a keystone standing proud at its middle; Crown a cap of trim over it (a frieze under a cornice); Pediment a crown with a low triangle over it; Cap a small one (a flat head board as wide as a door's casing under a small cornice), as over a Colonial door. Brick heads take the wall's own brick and stand flush with it; stone ones stand a little proud. An arched Top takes no head yet. A file saved before heads keeps None.",
    ),
    (
        ClassName::PlanOpening,
        "Transom",
        "How many fixed lights across a door's transom has, in a row over its leaves (0, the default, for none). The transom takes the top 0.75 of the door's Height: its bar, the lights and its head, the leaves shortening under it. Only a hinged or sliding door with a flat Top and leaves of at least 5 under it takes one.",
    ),
    (
        ClassName::PlanOpening,
        "Casing",
        "How a door's casing is shaped on both faces of its wall (`PlanCasing`): Moulded (the default) or Flat, wider plain boards with eased edges, as round a Colonial or farmhouse door.",
    ),
    (
        ClassName::PlanOpening,
        "SillStyle",
        "What a window stands on outside (`PlanOpeningSill`). Auto (the default) goes by the wall's outside: a Brick sill on brick (bricks on edge, sloping out), a Stone sill on stone, the wooden Ledge on anything else. Stone is a cast stone sill sloping out with ends that run into the wall past the window's sides. None leaves the frame on the wall. A file saved before sills keeps Ledge.",
    ),
    (
        ClassName::PlanOpening,
        "LeafMaterialVariant",
        "A material file (as a part's MaterialVariant) a door's leaves are drawn with, as pictured, its grain running up the leaf, instead of LeafColor's paint. The Floor Plan panel's Door row sets it from the material picker. Empty (the default) for none.",
    ),
    (
        ClassName::PlanStair,
        "Start",
        "The middle of its bottom step, on the plan (X across, Y deep, in units); for a spiral, the middle of its post.",
    ),
    (
        ClassName::PlanStair,
        "End",
        "Where its first flight ends, on the plan: the top of straight stairs, the landing of L and U stairs, and a point on a spiral's edge (its treads reach out this far).",
    ),
    (
        ClassName::PlanStair,
        "Shape",
        "Straight, L (a quarter turn at a landing half way up), U (a half turn, the second flight running back beside the first) or Spiral (`PlanStairShape`).",
    ),
    (
        ClassName::PlanStair,
        "Turn",
        "Which way L and U stairs turn, and a spiral winds, seen walking up them: Left or Right (`PlanStairTurn`).",
    ),
    (
        ClassName::PlanStair,
        "Width",
        "How wide its flights and landing are, in units. A spiral's size comes from End.",
    ),
    (
        ClassName::PlanStair,
        "Base",
        "How high on the plan its foot stands, in units: 0 (the default) is the floor. Stairs climbing to the floor above climb that much less. Straight stairs carrying on from another start at its top.",
    ),
    (
        ClassName::PlanStair,
        "Rise",
        "How high it climbs, in units; 0 (the default) climbs to the floor of the level above: its plan's WallHeight and FloorThickness. Straight stairs whose Start is another's End carry on from it with a landing between; the flights with Rise 0 share what's left of the climb by their length.",
    ),
    (
        ClassName::PlanStair,
        "StepHeight",
        "The tallest a step may be, in units; Rise is split into as few equal risers as that allows.",
    ),
    (
        ClassName::PlanStair,
        "Railing",
        "Which sides have a railing, seen walking up: None (the default), Left, Right or Both (`PlanStairRailing`). A handrail RailingHeight above the steps' front edges, two balusters a step, posts at the ends and round a landing's open edges; a spiral's is round its outside.",
    ),
    (
        ClassName::PlanStair,
        "RailingHeight",
        "Units its handrail is above the steps' front edges and over a landing (3).",
    ),
    (
        ClassName::PlanStair,
        "RailingStyle",
        "How its railings are built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.",
    ),
    (
        ClassName::PlanStair,
        "Solid",
        "Filled in down to the floor (the default); off, open stairs: each step a tread on a stringer each side, and landings slabs on posts. Spirals are always open.",
    ),
    (
        ClassName::PlanStair,
        "Nosing",
        "How far each tread reaches out over the riser below it, in units (0.1; 0 to 0.5). Solid steps get a lip there; open treads are that much deeper.",
    ),
    (
        ClassName::PlanStair,
        "OpenRisers",
        "Open stairs (Solid off) have nothing between their treads (the default); off, a riser board closes each step.",
    ),
    (
        ClassName::PlanStair,
        "LandingDepth",
        "How deep the landing at its top is along the way up, in units, where another flight carries on from it. 0 (the default) is as deep as the wider flight is wide.",
    ),
    (
        ClassName::PlanStair,
        "WellRailing",
        "If true (the default), the level above gets a railing round its stairwell, but not where the stairs come up. Spirals have none.",
    ),
    (
        ClassName::PlanStair,
        "WallHandrail",
        "If true (the default), each side of a flight with no railing but a wall beside it gets a handrail on the wall, on brackets, reaching on past the steps where they meet a floor, its ends returning into the wall.",
    ),
    (
        ClassName::PlanStair,
        "SmoothCollision",
        "If true (the default), characters walk up and down its flights on an unseen ramp, one smooth slope instead of a bump at each step. A flight steeper than 44 degrees is climbed step by step.",
    ),
    (
        ClassName::PlanStair,
        "Style",
        "How its treads, risers and sides are built (`PlanStairStyle`): Basic (the default, the plain look of stairs from before styles), Residential (hardwood treads, painted risers and skirt boards on cut stringers), Industrial (grating treads between steel channel stringers), Concrete (cast steps with a nosing lip), Stone (stone treads and risers on a concrete core clad in the same stone), Modern (thick treads on brackets off one steel spine) or Deck (boards on sawtooth stringers). Setting it from the Floor Plan panel also sets its materials, colors, Nosing and railing look; setting it from a script changes only how it's built.",
    ),
    (
        ClassName::PlanStair,
        "Underside",
        "What's under its flights and landings (`PlanUnderside`): Solid (the default) fills them in down to the floor, Supports stands them on posts and beams that suit its Style, Open leaves nothing under them (a finished underside), and Custom leaves room for your own PlanColumns and PlanBeams: a column under it with no Height of its own reaches up to its underside. Stairs from before undersides with Solid off are Supports.",
    ),
    (
        ClassName::PlanStair,
        "RiserColor",
        "Its risers' color (the riser boards, or a stone stair's riser faces), for styles that have them.",
    ),
    (
        ClassName::PlanStair,
        "RiserMaterialVariant",
        "A material file its risers are drawn with, tinted by RiserColor. Empty for paint.",
    ),
    (
        ClassName::PlanStair,
        "SideColor",
        "Its sides' color: the stringers, skirt boards, spine or core, and the supports under it.",
    ),
    (
        ClassName::PlanStair,
        "SideMaterialVariant",
        "A material file its sides are drawn with, tinted by SideColor. Empty for paint.",
    ),
    (
        ClassName::PlanRamp,
        "Start",
        "The middle of its foot, on the plan (X across, Y deep, in units).",
    ),
    (
        ClassName::PlanRamp,
        "End",
        "The middle of its top, on the plan.",
    ),
    (
        ClassName::PlanRamp,
        "Width",
        "How wide it is, in units (4).",
    ),
    (
        ClassName::PlanRamp,
        "Base",
        "How high on the plan its foot stands, in units: 0 is the floor.",
    ),
    (
        ClassName::PlanRamp,
        "Rise",
        "How high it climbs, in units (2). If its line is too short to climb that at its Slope with the landings it needs, it climbs only what fits.",
    ),
    (
        ClassName::PlanRamp,
        "Slope",
        "The steepest it may be: 1 unit up for this many along (12, the usual limit for a wheelchair ramp).",
    ),
    (
        ClassName::PlanRamp,
        "MostRise",
        "The most it climbs before a flat rest landing, in units (2.2).",
    ),
    (
        ClassName::PlanRamp,
        "LandingLength",
        "How long each rest landing is, in units (4.4).",
    ),
    (
        ClassName::PlanRamp,
        "Railing",
        "Which sides have a railing, seen going up: None, Left, Right or Both (the default).",
    ),
    (
        ClassName::PlanRamp,
        "RailingHeight",
        "How high its handrail is above the ramp, in units (2.6).",
    ),
    (
        ClassName::PlanRamp,
        "RailingStyle",
        "How its railings are built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.",
    ),
    (ClassName::PlanRamp, "Material", "What it's made of."),
    (
        ClassName::PlanRamp,
        "MaterialVariant",
        "A material file it's drawn with instead of Material, tinted by Color. Empty for none.",
    ),
    (ClassName::PlanRamp, "Color", "Its color."),
    (
        ClassName::PlanRamp,
        "Underside",
        "What's under it (`PlanUnderside`): Solid (the default) fills it in down to the ground, Supports stands it on concrete posts and beams, Open leaves nothing under it, and Custom leaves room for your own PlanColumns and PlanBeams.",
    ),
    (
        ClassName::PlanColumn,
        "Point",
        "The middle of its foot, on the plan (X across, Y deep, in units).",
    ),
    (
        ClassName::PlanColumn,
        "Base",
        "How high on the plan its foot stands: 0 (the default) is the floor.",
    ),
    (
        ClassName::PlanColumn,
        "Height",
        "How tall it is. 0 (the default) reaches up to the lowest beam, stairs or ramp over it, else as high as the plan's walls.",
    ),
    (
        ClassName::PlanColumn,
        "Width",
        "How wide its shaft is across, in units (1 by default); its base and cap are a third wider.",
    ),
    (
        ClassName::PlanColumn,
        "Shape",
        "Its shaft across: Round (the default, turned, narrowing a little towards its top) or Square.",
    ),
    (
        ClassName::PlanColumn,
        "Trim",
        "If true (the default), it has a wider base at its foot and a cap at its top, when it's tall enough for them.",
    ),
    (ClassName::PlanColumn, "Material", "What it's made of."),
    (
        ClassName::PlanColumn,
        "MaterialVariant",
        "A material file it's drawn with instead of Material. Empty for none.",
    ),
    (ClassName::PlanColumn, "Color", "Its color."),
    (
        ClassName::PlanBeam,
        "Start",
        "One end, on the plan (X across, Y deep, in units).",
    ),
    (ClassName::PlanBeam, "End", "Its other end, on the plan."),
    (
        ClassName::PlanBeam,
        "Top",
        "How high its top is on the plan. 0 (the default) is the walls' tops.",
    ),
    (
        ClassName::PlanBeam,
        "Depth",
        "How tall it is, top to bottom, in units (1 by default).",
    ),
    (
        ClassName::PlanBeam,
        "Width",
        "How wide it is across, in units (0.6 by default).",
    ),
    (ClassName::PlanBeam, "Material", "What it's made of."),
    (
        ClassName::PlanBeam,
        "MaterialVariant",
        "A material file it's drawn with instead of Material. Empty for none.",
    ),
    (ClassName::PlanBeam, "Color", "Its color."),
    (
        ClassName::PlanSkylight,
        "Point",
        "Its middle, seen from above, on the plan (X across, Y deep, in units): the slope of the plan's gable or hip roof over it is the one it sits in.",
    ),
    (
        ClassName::PlanSkylight,
        "Width",
        "How wide it is along its slope's eave, in units (3 by default).",
    ),
    (
        ClassName::PlanSkylight,
        "Length",
        "How long it is up its slope, along the slope itself, in units (4 by default).",
    ),
    (
        ClassName::PlanSkylight,
        "Glass",
        "Its glass: Clear (the default), Tinted or Frosted.",
    ),
    (ClassName::PlanSkylight, "Color", "Its curb's color."),
    (
        ClassName::PlanChimney,
        "Point",
        "Its middle, seen from above, on the plan (X across, Y deep, in units). Outside the building it stands against the outside of the nearest wall, from the ground up; inside, it comes up through the roof.",
    ),
    (
        ClassName::PlanChimney,
        "Width",
        "How wide it is across its face, along the wall, in units (2.6, about 0.9 m, by default). An outside chimney's base is wider, for a fireplace.",
    ),
    (
        ClassName::PlanChimney,
        "Depth",
        "How deep it is from front to back, in units (1.8, about 0.6 m, by default).",
    ),
    (
        ClassName::PlanChimney,
        "ExtraHeight",
        "Units its top stands above the least it may: 3 ft over where it comes through the roof and 2 ft over any roof within 10 ft of it (0 by default).",
    ),
    (
        ClassName::PlanChimney,
        "Material",
        "What it's built of: Brick by default (Slate, Cobblestone or Concrete for stone or stucco).",
    ),
    (
        ClassName::PlanChimney,
        "MaterialVariant",
        "A material file it's drawn with instead of Material. Empty for none.",
    ),
    (ClassName::PlanChimney, "Color", "Its color."),
    (
        ClassName::PlanChimney,
        "Corbel",
        "Brick courses stepping out under its crown (on by default).",
    ),
    (
        ClassName::PlanChimney,
        "Pots",
        "How many clay chimney pots stand on its crown, 0 to 4 (2 by default). With none, the top of its flue tile shows.",
    ),
    (
        ClassName::PlanChimney,
        "Cap",
        "A metal rain cap over each flue (off by default).",
    ),
    (
        ClassName::PlanChimney,
        "Model",
        "A model drawn as the part above the roof in place of its own stack (its flashing is still made). Empty for none.",
    ),
    (
        ClassName::PlanFixture,
        "Wall",
        "The PlanWall it's on, on the outside (on the side away from the room it closes), past the wall's cladding.",
    ),
    (
        ClassName::PlanFixture,
        "Kind",
        "What it is (`PlanFixtureKind`): ElectricMeter (the default: a round glass meter on its grey socket box, with its conduit down into the ground), HoseTap (a brass frost-free tap with a red wheel), DryerVent (a louvred hood with three flaps), AirConditioner (an outdoor unit on a concrete pad 30 cm out from the wall, its pipes running along the ground to the wall and in, with a disconnect box on the wall beside it), WallLantern (a black coach lantern, a bulb shining inside its glass) or WallSconce (an up-and-down cylinder, washing the wall above and below it with two beams).",
    ),
    (
        ClassName::PlanFixture,
        "Offset",
        "Units along its wall from the wall's Start to its middle.",
    ),
    (
        ClassName::PlanFixture,
        "Height",
        "Units its middle stands over the ground under it; an AirConditioner's is where its pipes go into the wall. 0 (the default) for its kind's own: a meter 1.5 m up, a tap and a vent 45 cm, an air conditioner's pipes 60 cm, a lantern or sconce 1.75 m. On a level above, over its floor.",
    ),
    (
        ClassName::PlanFixture,
        "Color",
        "Its painted body: a meter's box, a vent's hood, an air conditioner's casing (light grey by default). A tap stays brass.",
    ),
    (
        ClassName::PlanFixture,
        "Flip",
        "On the wall's other side (off by default).",
    ),
    (
        ClassName::PlanFixture,
        "Switch",
        "When its light is on (`PlanLightSwitch`): DuskToDawn (the default: from when the sun is about 5° over the horizon in the evening until it is again in the morning, as Lighting's sun says), On or Off. Off, it shines nothing and its glass stops glowing. A lamp's only (WallLantern, WallSconce).",
    ),
    (
        ClassName::PlanFixture,
        "Brightness",
        "Its light, times its kind's usual bulb (1, the default): in Lighting's Artistic units its Brightness, in Physical its lumens, 450 lm for a lantern, two 400 lm beams for a sconce. 0 shines nothing.",
    ),
    (
        ClassName::PlanFixture,
        "Temperature",
        "Its light's colour temperature in kelvin, and its glass's glow: 2700 (the default) is a warm white household bulb, 4000 a neutral white.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Point",
        "Where it is on the plan, inside a room.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Kind",
        "What it is (`PlanCeilingLightKind`): Flush (the default: a drum 33 cm across against the ceiling, a frosted diffuser in two metal bands) or Pendant (a wide metal bowl shade 38 cm across, white inside, a brass band under its rounded collar, an Edison bulb inside, on a brass rod).",
    ),
    (
        ClassName::PlanCeilingLight,
        "Drop",
        "Units a Pendant's rod hangs from the ceiling to its shade's top (2.5, about 90 cm, by default). It stops 30 cm over the floor.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Height",
        "Units its ceiling stands over the floor. 0 (the default) for the plan's own: its room's ceiling's underside, or with none its walls' top.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Color",
        "Its metal: a flush light's bands and base, a pendant's collar, bowl and canopy (near black by default). A pendant's band and rod stay brass.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Switch",
        "When its light is on (`PlanLightSwitch`): DuskToDawn (the default: from when the sun is about 5° over the horizon in the evening until it is again in the morning, as Lighting's sun says), On or Off. Off, it shines nothing and its glass stops glowing.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Brightness",
        "Its light, times its kind's usual bulb (1, the default): in Lighting's Artistic units its Brightness, in Physical its lumens, 1,600 lm for a flush light, 1,000 lm for a pendant. 0 shines nothing.",
    ),
    (
        ClassName::PlanCeilingLight,
        "Temperature",
        "Its light's colour temperature in kelvin, and its glass's glow: 2700 (the default) is a warm white household bulb, 4000 a neutral white.",
    ),
    (
        ClassName::PlanBay,
        "Wall",
        "The PlanWall it stands out from, on the outside (on the side away from the room it closes; Flip: the other side). The wall is opened between its faces' insides, so the room runs into it.",
    ),
    (
        ClassName::PlanBay,
        "Shape",
        "How its faces stand (`PlanBayShape`): Angled (the default: a front and two sides turned SideAngle from the wall), Box (square sides) or Bow (Lights faces round a shallow curve, with short returns square to the wall so its end windows start at the wall).",
    ),
    (
        ClassName::PlanBay,
        "Offset",
        "Units along its wall from the wall's Start to its middle (kept on the wall).",
    ),
    (
        ClassName::PlanBay,
        "Width",
        "Units across where it leaves the wall, outside its faces (8 by default), at most the wall's length.",
    ),
    (
        ClassName::PlanBay,
        "Depth",
        "Units out from the wall's face to its front (2 by default).",
    ),
    (
        ClassName::PlanBay,
        "SideAngle",
        "An angled bay's sides' turn from the wall, in degrees (45 by default).",
    ),
    (
        ClassName::PlanBay,
        "Lights",
        "A bow's windows round its curve, 3 to 9 (5 by default).",
    ),
    (
        ClassName::PlanBay,
        "Base",
        "What it stands on (`PlanBayBase`): Ground (the default: its walls down to the ground and the room's floor carried into it), Brackets (hung off the wall at its sill, with a seat inside and brackets under it) or None (hung, a panelled base with nothing under it).",
    ),
    (
        ClassName::PlanBay,
        "Panels",
        "What its face under the sill shows (`PlanBayPanels`): Auto (the default: plain on a brick or stone wall, a moulding frame on each face elsewhere), None (plain), Moulding (a frame on each face with the wall's finish inside), or Painted (painted wood panels: a board in the trim's colour inside each frame).",
    ),
    (
        ClassName::PlanBay,
        "Roof",
        "Its roof (`PlanBayRoof`): Hip (the default: sloping up to the wall, flattened to fit under the house's eaves), Bell (a hip whose foot flares out flatter, as copper bells are), Flat, or None (its walls up to the house's soffit, closed with a flat head board).",
    ),
    (
        ClassName::PlanBay,
        "RoofPitch",
        "Degrees its roof rises (30 by default); it comes down where that wouldn't fit under the eaves.",
    ),
    (
        ClassName::PlanBay,
        "MatchHouseRoof",
        "Roofed as the house's first PlanRoof is (on by default); off, in its own RoofCovering.",
    ),
    (
        ClassName::PlanBay,
        "RoofCovering",
        "Its own roofing (`PlanRoofCovering`) when MatchHouseRoof is off. Metal ones get their standing seams; a bell's hips are rolled seams.",
    ),
    (
        ClassName::PlanBay,
        "Knee",
        "A hung bay's face under its windows' sill, in units (1.2 by default).",
    ),
    (
        ClassName::PlanBay,
        "Sill",
        "Units its windows' sill stands over the floor (2.5 by default).",
    ),
    (
        ClassName::PlanBay,
        "WindowHeight",
        "Units tall its windows are (5 by default), kept under the eaves.",
    ),
    (
        ClassName::PlanBay,
        "MatchHouseWindows",
        "Its windows made as the house's nearest window is (on by default): its kind, panes, glass, grille and sash colour. Off, WindowType.",
    ),
    (
        ClassName::PlanBay,
        "WindowType",
        "Its windows' kind (`PlanWindowType`) when MatchHouseWindows is off (DoubleHung by default). A face wider than a sash is made is split into two or three units, except for Fixed.",
    ),
    (
        ClassName::PlanBay,
        "Flip",
        "Out from the wall's other side (off by default).",
    ),
    (
        ClassName::PlanBalcony,
        "Wall",
        "The PlanWall it stands out from, on the outside (on the side away from the room the wall closes; Flip: the other side).",
    ),
    (
        ClassName::PlanBalcony,
        "Kind",
        "What it is (`PlanBalconyKind`): Slab (the default: a thin concrete slab out from the floor, 12 cm thick, its top a step below the floor inside, with a drip groove under its edge), Brackets (a deck of boards on a steel frame hung off the wall on brackets under it, see Brackets) or Juliet (no floor: a rail fixed into the reveal of the door behind it, or a little out from the wall where there's no opening).",
    ),
    (
        ClassName::PlanBalcony,
        "Brackets",
        "A Brackets balcony's brackets (`PlanBalconyBrackets`): Welded (the default: triangles of square steel tube, an arm, a leg on a wall plate and a strut) or Scroll (wrought iron: an arm and a leg joined by a curved brace from the leg's foot out under the arm, curled up into it near the tip, and a little volute inside). Painted MetalColor.",
    ),
    (
        ClassName::PlanBalcony,
        "Offset",
        "Units along its wall from the wall's Start to its middle (kept on the wall).",
    ),
    (
        ClassName::PlanBalcony,
        "Width",
        "Units along the wall (8 by default), at most the wall's length less its ends.",
    ),
    (
        ClassName::PlanBalcony,
        "Depth",
        "Units out from the wall's face (4 by default, 1.4 m); a Juliet rail stands 0.4 out whatever it is.",
    ),
    (
        ClassName::PlanBalcony,
        "RailingStyle",
        "Its railing's style (`PlanRailingStyle`, Metal by default): any of the railing kit's, Porch, Turned and Modern in its Material.",
    ),
    (
        ClassName::PlanBalcony,
        "RailingHeight",
        "Its railing's top over its floor (3 by default, 1.05 m).",
    ),
    (
        ClassName::PlanBalcony,
        "Material",
        "Its slab's or deck's material (Concrete by default), and a wood railing's.",
    ),
    (
        ClassName::PlanBalcony,
        "MaterialVariant",
        "A material file drawn instead of Material, or \"\" for none.",
    ),
    (
        ClassName::PlanBalcony,
        "Color",
        "Its slab's or deck's colour, and a wood railing's.",
    ),
    (
        ClassName::PlanBalcony,
        "MetalColor",
        "Its metal railing's and brackets' paint (near black by default).",
    ),
    (
        ClassName::PlanBalcony,
        "Flip",
        "Stands out on the wall's other side.",
    ),
    (
        ClassName::PlanGutter,
        "Point",
        "Where it is on the plan (X across, Y deep, in units): the stretch of eaves nearest it, within 6, gets a gutter. Gutters on stretches side by side are one gutter.",
    ),
    (
        ClassName::PlanDownspout,
        "Point",
        "Where it is on the plan (X across, Y deep, in units): the downspout comes down from the gutter nearest it, within 6, at the point on that gutter nearest it (at least a little in from an open gutter's ends).",
    ),
    (
        ClassName::PlanDownspout,
        "Head",
        "What it has at the top of its run down the wall (`PlanDownspoutHead`): AsRoof (the default) takes its roof's DownspoutHead and DownspoutHeadModel; None leaves it without a head, Plain gives it the built-in one. HeadModel, when set, wins over both.",
    ),
    (
        ClassName::PlanDownspout,
        "HeadModel",
        "A head model of its own (a project or asset library file), over Head and its roof's head; \"\" (the default) for none. Set up as a wall piece: Y up, its front (-Z) facing out of the wall and its back face against it, drawn at its own size.",
    ),
    (
        ClassName::PlanPorch,
        "Start",
        "One end, along the outside of a wall, on the plan. It reaches out from the wall's face on the side away from the house; an end at a corner reaches round to the corner's outside.",
    ),
    (
        ClassName::PlanPorch,
        "End",
        "Its other end, along the same wall, on the plan.",
    ),
    (
        ClassName::PlanPorch,
        "Depth",
        "How far it reaches out from the wall's face to its posts' outside, in units (6 by default).",
    ),
    (
        ClassName::PlanPorch,
        "Deck",
        "A deck at the floor (its top level with the rooms' floors), its boards running out from the wall.",
    ),
    (
        ClassName::PlanPorch,
        "DeckMaterial",
        "What the deck and steps are made of (WoodPlanks by default).",
    ),
    (
        ClassName::PlanPorch,
        "DeckMaterialVariant",
        "A material file the deck is drawn with instead of DeckMaterial. Empty for none.",
    ),
    (
        ClassName::PlanPorch,
        "DeckColor",
        "The deck's and steps' color.",
    ),
    (
        ClassName::PlanPorch,
        "Skirt",
        "Closes in under the deck's three open edges, down into the ground, in the plinth's or foundation's material. Off, the deck stands on a pier under each post.",
    ),
    (
        ClassName::PlanPorch,
        "Steps",
        "Steps down from the middle of its front to the ground, each no taller than 0.6, where the deck stands higher than that over the ground there.",
    ),
    (
        ClassName::PlanPorch,
        "PostSpacing",
        "The most units between its posts' middles (8 by default). With steps, the bays are an odd number so the steps meet the middle one.",
    ),
    (
        ClassName::PlanPorch,
        "PostWidth",
        "How wide its posts and beam are, in units.",
    ),
    (
        ClassName::PlanPorch,
        "PostShape",
        "Its posts' shape: Square (the default) or Round, each with a base and a cap.",
    ),
    (
        ClassName::PlanPorch,
        "PostMaterial",
        "What its posts and beam are made of (painted Wood by default).",
    ),
    (
        ClassName::PlanPorch,
        "PostMaterialVariant",
        "A material file its posts and beam are drawn with instead of PostMaterial. Empty for none.",
    ),
    (
        ClassName::PlanPorch,
        "PostColor",
        "Its posts' and beam's color.",
    ),
    (
        ClassName::PlanPorch,
        "Roof",
        "A shed roof from under the main roof's eaves out over its beam, in the main roof's material, with flashing up the wall, boards up its sides and the main roof's fascia, gutter and soffit along its eave. Its downspouts come down past the deck's ends; the main roof's downspouts over it stop on it.",
    ),
    (
        ClassName::PlanPorch,
        "RoofPitch",
        "Degrees its roof falls from the wall (14 by default), flatter where that would bring its beam lower than 6.5 over the deck.",
    ),
    (
        ClassName::PlanPorch,
        "Raised",
        "With Deck on: the deck stands at the rooms' floor, with its skirt or piers and steps. Off, the floor is a patio laid on the ground (a little above it), with no skirt, piers or steps.",
    ),
    (
        ClassName::PlanPorch,
        "Posts",
        "Posts at most PostSpacing apart carrying a beam along its front. Off, it has none, and a roof hangs off the wall like an awning.",
    ),
    (
        ClassName::PlanPorch,
        "Railings",
        "A railing round a raised deck's open edges (off by default), open where its steps go down.",
    ),
    (
        ClassName::PlanPorch,
        "RailingStyle",
        "How its railing is built (`PlanRailingStyle`, Porch by default), as a PlanStair's `RailingStyle`. Its posts, when it has them, stay its own.",
    ),
    (
        ClassName::PlanPorch,
        "RoofShape",
        "Its roof's shape when Roof is on: Shed (one slope from the wall, the default), Flat (nearly level), Gable (a ridge out from the wall with a gable over the front) or Hip (sloping on all three open sides).",
    ),
    (
        ClassName::PlanPorch,
        "MatchHouseRoof",
        "Its roof is covered in the main roof's covering (on by default). Off, it uses RoofCovering instead.",
    ),
    (
        ClassName::PlanPorch,
        "RoofCovering",
        "Its roof's own covering, when MatchHouseRoof is off (a PlanRoofCovering, Plain by default).",
    ),
    (
        ClassName::PlanUnderlay,
        "File",
        "The drawing to trace over, a project file such as \"assets/drawings/ground-floor.dxf\" (a DXF floor plan). Empty for none.",
    ),
    (
        ClassName::PlanUnderlay,
        "Offset",
        "Where the drawing's origin is on the plan (X across, Y deep, in units).",
    ),
    (
        ClassName::PlanUnderlay,
        "Rotation",
        "Degrees the drawing is turned about its origin, counter-clockwise seen from above.",
    ),
    (
        ClassName::PlanUnderlay,
        "Scale",
        "Units per drawing unit: a drawing in millimeters is 0.002857 (1000 mm is 2.857 units).",
    ),
    (
        ClassName::PlanUnderlay,
        "Opacity",
        "How strongly its lines show, from 0 (hidden) to 1 (0.6 by default).",
    ),
    (
        ClassName::PlanUnderlay,
        "HiddenLayers",
        "The drawing's layers left out, their names split at \";\" (furniture, dimensions...).",
    ),
    (
        ClassName::PlanUnderlay,
        "Snap",
        "Wall corners snap to its lines' ends and along its lines (on by default).",
    ),
    (ClassName::PlanRailing, "Start", "One end, on the plan."),
    (ClassName::PlanRailing, "End", "The other end, on the plan."),
    (
        ClassName::PlanRailing,
        "Base",
        "How high on the plan it stands, in units: 0 is the floor.",
    ),
    (
        ClassName::PlanRailing,
        "Rise",
        "How much higher its End stands than its Start, in units: a sloping railing, its balusters upright. 0 (the default) is level.",
    ),
    (
        ClassName::PlanRailing,
        "Height",
        "Units its handrail is above what it stands on (3).",
    ),
    (
        ClassName::PlanRailing,
        "Spacing",
        "The most units between balusters' middles (0.39: with 38 mm balusters, gaps under 100 mm). They stand evenly between the posts; styles other than Porch keep every gap under 100 mm whatever this is.",
    ),
    (
        ClassName::PlanRailing,
        "Style",
        "How it's built (`PlanRailingStyle`): Porch (the default: a wood cap rail, bottom rail and square balusters), Turned (a Victorian moulded rail, turned balusters, turned newel posts with a ball on top), Modern (a flat wood cap with slim black pickets), Metal (black aluminium tube posts, rails and pickets), Cable (stainless cables at most 76 mm apart, posts at most 4 ft apart), Glass (a glass pane in each bay of aluminium posts and rails) or Pipe (an industrial guard: round pipe rails with a mid rail and a toe board). Metal parts take its Material and Color when its Material is Metal.",
    ),
    (ClassName::PlanRailing, "Material", "What it's made of."),
    (
        ClassName::PlanRailing,
        "MaterialVariant",
        "A material file it's drawn with instead of Material, tinted by Color. Empty for none.",
    ),
    (
        ClassName::PlanRailing,
        "Color",
        "The color of its posts, balusters and handrail.",
    ),
    (ClassName::PlanFence, "Start", "One end, on the plan."),
    (ClassName::PlanFence, "End", "The other end, on the plan."),
    (
        ClassName::PlanFence,
        "Style",
        "How it's built (`PlanFenceStyle`): Picket (the default: pointed 1x4 pickets 2 1/2 inches apart on two rails, posts with flat caps, posts at most 8 ft apart), Privacy (dog-eared 1x6 boards tight together on three rails, the posts behind them), Ranch (three 1x6 boards on the posts' faces), SplitRail (rough split rails 10 ft long through split posts), Metal (ornamental aluminium: square pickets with spear tops through three rails, posts at most 6 ft apart; black unless its Material is Metal), ChainLink (galvanized 2 inch woven wire diamonds on round pipe posts at most 10 ft apart, under a pipe top rail; galvanized unless its Material is Metal, when its Color is the vinyl coating's), or a garden wall: BrickWall (one brick thick in the Red brick wall finish, piers at most 10 ft apart, a tile creasing and brick on edge coping, stone caps, a stone ball on each gate pier, a boarded gate), StoneWall (18 inches of mortared Fieldstone, cope stones on edge, stone piers at its ends, turns and gates, a five-bar gate) or StuccoWall (rendered block in the Stucco finish, pilasters at most 10 ft apart, a precast cap, an ornamental metal gate). WovenWire is a field fence, as a highway's right of way is fenced: 47 inches of galvanized woven wire under two strands of barbed wire on green studded T-posts at most 12 ft apart, braced wooden posts at its ends, and a galvanized tube farm gate. NoiseWall is a highway's sound wall: 14 ft of ribbed precast concrete panels slid between capped steel H-posts 16 ft apart, each bay level and stepping down slopes; it has no gates, so an opening is left open. A wall is laid in its finish tinted by Color, unless Material or MaterialVariant names another.",
    ),
    (
        ClassName::PlanFence,
        "Height",
        "Units from the ground to the top of its pickets, boards or top rail (3.05: 3 1/2 ft). Its posts stand on the ground under them and reach a little into it.",
    ),
    (
        ClassName::PlanFence,
        "Slope",
        "On sloping ground (`PlanFenceSlope`): Follow (the default: racked, its rails parallel to the ground from post to post) or Step (each bay level on the higher ground at its ends, stepping down the slope).",
    ),
    (
        ClassName::PlanFence,
        "Gate",
        "A gate in it (`PlanFenceGate`): None (the default), Walk (one leaf 40 inches wide) or Drive (two leaves, 12 ft across), between heavier gate posts, on strap hinges with a latch.",
    ),
    (
        ClassName::PlanFence,
        "GateAt",
        "Where the gate's middle is along it: 0 at its Start, 1 at its End (0.5, the middle). A gate keeps clear of its end posts.",
    ),
    (ClassName::PlanFence, "Material", "What it's made of."),
    (
        ClassName::PlanFence,
        "MaterialVariant",
        "A material file it's drawn with instead of Material, tinted by Color. Empty for none.",
    ),
    (
        ClassName::PlanFence,
        "Color",
        "The color of its posts, rails and pickets or boards (white paint by default).",
    ),
    (
        ClassName::PlanStair,
        "Material",
        "What its steps are made of.",
    ),
    (
        ClassName::PlanStair,
        "MaterialVariant",
        "A material file it's drawn with instead of Material, tinted by Color. Empty for none.",
    ),
    (ClassName::PlanStair, "Color", "The color of its steps."),
    (
        ClassName::PlanRoof,
        "Shape",
        "Flat (one slab), Shed (one slope rising from the longest wall), Gable (slopes meeting at a ridge, the short ends walled up to it), Hip (every wall sloping in), Gambrel (a barn's gable, its slopes steep below and shallow above), Mansard (a hip roof with steep sides under a shallow top), Saltbox (a gable with its ridge a third of the way back, its long shallow back over the longest wall), DutchGable (a hip roof with a small gable on top at each short end), ClippedGable (a gable whose ends' tops are cut back by small hips) or Pyramid (every wall sloping in to one point over the middle), over any outline (`PlanRoofShape`).",
    ),
    (
        ClassName::PlanRoof,
        "Pitch",
        "How steeply its slopes rise, in degrees (0 to 75): a gambrel's or mansard's upper slopes. A pyramid's slopes over the walls farthest from its middle; the nearer ones are steeper.",
    ),
    (
        ClassName::PlanRoof,
        "Height",
        "How high its peak (or a shed's high side) stands over the walls' tops, in units. 0 (the default) lets Pitch set it; above 0 it sets the slopes' pitch (a gambrel's or mansard's upper slopes) so the peak reaches it.",
    ),
    (
        ClassName::PlanRoof,
        "LowerPitch",
        "How steeply a gambrel's or mansard's lower slopes rise, in degrees. 0 (the default) is the shape's own: 58 for a gambrel, 70 for a mansard.",
    ),
    (
        ClassName::PlanRoof,
        "BreakHeight",
        "In units over the walls' tops: where a gambrel's or mansard's slopes bend, where a Dutch gable's small gables start or where a clipped gable's hips start. 0 (the default) is a share of the roof's height.",
    ),
    (
        ClassName::PlanRoof,
        "Parapet",
        "How high a flat roof's parapet wall stands over its deck, in units (1.5 by default). The deck sits inside the walls, the parapet rises round it in the walls' outside look under a metal coping, and a scupper at one corner drains into a downspout. 0 lays a slab out over the walls by the Overhang, with a fascia round its edge.",
    ),
    (
        ClassName::PlanRoof,
        "Overhang",
        "How far its eaves reach out past the walls, in units.",
    ),
    (
        ClassName::PlanRoof,
        "Thickness",
        "How thick its slopes are, in units.",
    ),
    (
        ClassName::PlanRoof,
        "Fascia",
        "If true (the default), a fascia board runs along its eaves over the slopes' cut edge, mitered round the corners (round a flat roof's edge too), and a rake board up each gable's edge, in the plan's TrimColor. Eaves need an Overhang.",
    ),
    (
        ClassName::PlanRoof,
        "Gutters",
        "If true (the default), a half-round gutter hangs on the fascia along a gable or hip roof's eaves, with a downspout down the wall to the ground at each end of a run (by each outside corner of a hip roof). Each downspout reaches the ground under it (the terrain there, over terrain) and a square elbow at its foot turns it out from the wall.",
    ),
    (
        ClassName::PlanRoof,
        "SplashBlocks",
        "If true (the default), a concrete splash block lies on the ground under each downspout's outlet, tilted with the ground.",
    ),
    (
        ClassName::PlanRoof,
        "Eaves",
        "What's under a gable or hip roof's eaves (`PlanRoofEaves`): Boxed (the default) is a level soffit board from the fascia back to the wall, Open shows a rafter's tail every 2 units, Plain leaves the slope's underside. Eaves need an Overhang.",
    ),
    (
        ClassName::PlanRoof,
        "RidgeCaps",
        "If true (the default), a cap runs along each ridge and hip of a gable or hip roof, in the roof's own material.",
    ),
    (
        ClassName::PlanRoof,
        "ValleyFlashing",
        "If true (the default), a strip of metal flashing lies down each valley, where two slopes meet in an inside corner.",
    ),
    (
        ClassName::PlanRoof,
        "Material",
        "What it's covered with; walled-up gable ends are the walls' material.",
    ),
    (
        ClassName::PlanRoof,
        "MaterialVariant",
        "A material file it's drawn with instead of Material, tinted by Color. Empty for none.",
    ),
    (
        ClassName::PlanRoof,
        "Base",
        "The height it stands on above the plan's ground, in units. 0 is the top of the lowest wall round what it covers, so a wing with lower walls gets a lower roof.",
    ),
    (ClassName::PlanRoof, "Color", "Its color."),
    (
        ClassName::PlanRoof,
        "Brackets",
        "A model file in the project set along a gable or hip roof's eaves as brackets or corbels, its back on the wall's face and its top under the soffit (or the slope), reaching out to just inside the fascia. The model faces out along its -Z with its back on +Z and Y up, as a PlanOpening's Model does. Empty (the default) for none. Eaves need an Overhang.",
    ),
    (
        ClassName::PlanRoof,
        "BracketSpacing",
        "The most units between two brackets' middles along an eave (4 by default). There's one near each end of every eave, and the rest are spread evenly between.",
    ),
    (
        ClassName::PlanRoof,
        "BracketHeight",
        "Each bracket's height in units. 0 (the default) keeps the model's own proportions as it's scaled to reach out under the eaves; anything else stretches it to that height.",
    ),
    (
        ClassName::PlanRoof,
        "GableAccent",
        "A model file in the project hung at the peak of each gable, in the bargeboards' plane under the rake boards where they meet over the ridge. Its `Accent` object (the arms, under the peak, falling at 45° in the file) is stretched to the roof's Pitch; its `Finial` object (the post above the peak) keeps its proportions. A model without those objects is all accent. It faces out along its -Z with its back on +Z and Y up. Empty (the default) for none.",
    ),
    (
        ClassName::PlanRoof,
        "GableAccentWidth",
        "How wide the gable accent is, in units. 0 (the default) makes it 0.3 of its gable's width, from 2 to 8 units.",
    ),
    (
        ClassName::PlanRoof,
        "Covering",
        "What covers its slopes (`PlanRoofCovering`): Plain (the default) is a smooth slab in its Material and MaterialVariant; AsphaltShingles, ClayTiles, ConcreteTiles, Slate, SyntheticSlate, StandingSeam, Corrugated, CedarShakes or Copper lay that roofing over it in courses level with each eave, tinted by Color, with ridge and hip caps of the same material; Gravel ballasts a flat roof.",
    ),
    (
        ClassName::PlanRoof,
        "BellyBand",
        "If true (the default), a trim board in the plan's TrimColor runs across the foot of each gable end (and a shed roof's filled-up walls), under a small drip cap, covering the joint between the gable's finish and the wall's. Only over a wall with an outside finish or Cladding.",
    ),
    (
        ClassName::PlanRoof,
        "Outline",
        "A roof drawn by hand (the floor plan panel's Draw Roof tool): the outline it covers, as plan points `x z` split by commas (\"0 0, 30 0, 30 20, 0 20\"), along the walls' middles where it stands on walls; its eaves reach past it by its Overhang. It needn't follow rooms or walls: it can cover part of a house, reach past it or stand on posts, at the height of the lowest wall under its edges (or its own Base). Empty (the default) covers the outside of the plan's walls, or the rooms whose Roof names it. An outline with fewer than three corners, more than 64 or crossing itself is left empty.",
    ),
    (
        ClassName::PlanRoof,
        "GableEnds",
        "Which edges of a gable, gambrel, saltbox, clipped gable or Dutch gable roof are gable ends, chosen by hand (the Scene view's end switches and ridge ring set it): a plan point `x z` on each end edge, split by commas (\"15 0, 15 20\" turns a 30 by 20 roof's ridge across). The other edges slope, so a gable roof with one end chosen is hipped at the other, and \"none\" slopes every edge, a hip roof. An edge is an end only if both its corners stick out and neither neighbour is already one. Empty (the default) puts them on the short ends, worked out.",
    ),
    (
        ClassName::PlanRoof,
        "GableVent",
        "A louvred attic vent in each of its gable ends (`PlanGableVent`), in the plan's TrimColor, with dark slats behind its frame: None (the default), Triangle (under the peak, its sides at the roof's pitch), Round, HalfRound (its flat side down) or Rectangle. Each is sized to its gable and kept clear of the rake boards and the walls' top; a gable too small for it has none.",
    ),
    (
        ClassName::PlanRoof,
        "VentPipes",
        "How many plumbing vent pipes (0, the default, to 4) come up through it: round pipes 8 cm across standing a foot clear of the roof, each in a flashing boot, spread along its back slope (the one facing away from the plan's first door) two thirds of the way up, clear of chimneys and skylights.",
    ),
    (
        ClassName::PlanRoof,
        "GutterLayout",
        "How its gutters and downspouts are laid out (`PlanRoofGutterLayout`), with Gutters on. Automatic (the default) hangs a gutter only on a run of eaves with a stretch at least 18 units long, so a small roof such as a bay's or a short porch's has none, and gives each gutter a downspout for every 34 units of it, at its ends first (one at the far end of a short run) and round a hip roof at its outside corners spread evenly. AtEveryEnd, what houses saved before this setting keep, hangs a gutter on every eave with a downspout at both ends of each run and at every outside corner of a hip roof. ByHand hangs gutters only by the plan's PlanGutters and downspouts by its PlanDownspouts.",
    ),
    (
        ClassName::PlanRoof,
        "Trim",
        "The materials and colours chosen for its trim, split by semicolons, each `Part: Material r g b` with a material file's path after it where one is drawn (\"Trim: Plastic 1 1 1; Gutters: Metal 0.2 0.2 0.2\"). `Trim` is the whole roof's (fascia, rakes, soffit, gutters and flashing); `Fascia`, `Rakes`, `Soffit`, `Gutters`, `Flashing` and `RidgeCaps` set a part apart. Empty (the default) keeps the plan's TrimColor paint.",
    ),
    (
        ClassName::PlanRoof,
        "DownspoutHead",
        "What its downspouts have at the top of their run down the wall (`PlanRoofDownspoutHead`): None (the default) runs the pipe straight on from the gutter's outlet, Plain gives each a built-in sheet-metal hopper head, open on top with a band round its rim, the pipe going on down from its foot. A flat roof's parapet scupper always spills into a head, Plain unless one is set. A PlanDownspout's own Head and HeadModel win over it.",
    ),
    (
        ClassName::PlanRoof,
        "DownspoutHeadModel",
        "A head model for every downspout in place of DownspoutHead (a project or asset library file); \"\" (the default) for none. Set up as a wall piece: Y up, its front (-Z) facing out of the wall and its back face against it, drawn at its own size, the pipe going into its top and on down from the middle of its bottom.",
    ),
    (
        ClassName::PlanRoof,
        "DownspoutStrapModel",
        "A model drawn for each strap holding its downspouts to the wall, in place of a plain band; \"\" (the default) for none. Set up as a wall piece round the pipe (Y up, front -Z, back on +Z against the wall), drawn at its own size.",
    ),
    (
        ClassName::Sketch,
        "Position",
        "Where its plane's origin is, in world units.",
    ),
    (
        ClassName::Sketch,
        "Orientation",
        "How its plane is turned, in degrees round X, Y and Z: at (0, 0, 0) it lies flat, its X along the world's X and its Y along the world's Z (as a FloorPlan's), and Extrudes rise up the world's Y.",
    ),
    (
        ClassName::SketchProfile,
        "Shape",
        "Rectangle, Circle, Polygon, Slot or Path (`SketchShape`). A Path's corners are the SketchPoints inside it, in order, closed back to the first.",
    ),
    (
        ClassName::SketchProfile,
        "Center",
        "The middle of a Rectangle, Circle, Polygon or Slot, in the sketch's units.",
    ),
    (
        ClassName::SketchProfile,
        "Size",
        "A Rectangle's width and depth, or a Slot's length (end to end) and width.",
    ),
    (
        ClassName::SketchProfile,
        "Radius",
        "A Circle's radius, or how far a Polygon's corners are from its middle.",
    ),
    (
        ClassName::SketchProfile,
        "Sides",
        "How many sides a Polygon has (3 to 64).",
    ),
    (
        ClassName::SketchProfile,
        "CornerRadius",
        "How round a Rectangle's corners are, in units (0 for sharp).",
    ),
    (
        ClassName::SketchProfile,
        "Rotation",
        "How far a Rectangle, Polygon or Slot is turned on the sketch, in degrees.",
    ),
    (
        ClassName::SketchPoint,
        "Position",
        "Where the corner is, in the sketch's units.",
    ),
    (
        ClassName::SketchPoint,
        "TangentMode",
        "Linear (a sharp corner, straight lines to its neighbors), Auto (a smooth curve through it) or Free (a Bezier curve shaped by InTangent and OutTangent) (`SplineTangentMode`).",
    ),
    (
        ClassName::SketchPoint,
        "InTangent",
        "With TangentMode Free: the handle the curve arrives along, from Position.",
    ),
    (
        ClassName::SketchPoint,
        "OutTangent",
        "With TangentMode Free: the handle the curve leaves along, from Position.",
    ),
    (
        ClassName::Extrude,
        "Distance",
        "How far the solid rises off the sketch, in units; below it when negative.",
    ),
    (
        ClassName::Extrude,
        "Direction",
        "OneSide (from StartOffset up Distance) or Symmetric (half Distance to each side of the sketch) (`ExtrudeDirection`).",
    ),
    (
        ClassName::Extrude,
        "StartOffset",
        "How far off the sketch a OneSide solid starts.",
    ),
    (
        ClassName::Extrude,
        "Taper",
        "Degrees its sides lean in as it rises (out when negative), like a draft angle.",
    ),
    (ClassName::Extrude, "Material", "What the solid is made of."),
    (ClassName::Extrude, "Color", "The solid's color."),
    (
        ClassName::Extrude,
        "MaterialVariant",
        "A custom material for the solid, by name, in place of Material's own look.",
    ),
    (
        ClassName::Extrude,
        "TileSize",
        "How many units one repeat of its material's texture covers.",
    ),
    (
        ClassName::Extrude,
        "CanCollide",
        "Whether things bump into the solid (through its holes too).",
    ),
    (
        ClassName::Extrude,
        "CastShadow",
        "Whether the solid casts a shadow.",
    ),
    (
        ClassName::Extrude,
        "Operation",
        "NewBody makes a solid of the shapes; Cut cuts them out of every sketch solid they reach (and of parts, with the editor's Cut Parts) (`ExtrudeOperation`).",
    ),
    (
        ClassName::SketchHole,
        "Position",
        "Where the hole is on its sketch's plane.",
    ),
    (
        ClassName::Guide,
        "Point",
        "A point the guide line goes through, or the guide point itself, in the world.",
    ),
    (
        ClassName::Guide,
        "Direction",
        "Which way the guide line runs, any length; zero makes it a guide point.",
    ),
    (ClassName::SketchHole, "Diameter", "How wide the hole is."),
    (
        ClassName::SketchHole,
        "Depth",
        "How far down it goes from the sketch, into the solids under its plane.",
    ),
    (
        ClassName::SketchHole,
        "HoleType",
        "Simple, Counterbore (a wider, flat-bottomed head) or Countersink (a cone-shaped head) (`SketchHoleType`).",
    ),
    (
        ClassName::SketchHole,
        "HeadDiameter",
        "How wide a Counterbore's or Countersink's head is at the face.",
    ),
    (
        ClassName::SketchHole,
        "HeadDepth",
        "How deep a Counterbore's head goes.",
    ),
    (
        ClassName::Sweep,
        "Path",
        "The Spline it follows. A Closed spline makes a ring with no ends.",
    ),
    (
        ClassName::Sweep,
        "Joins",
        "Mitre (sharp corners) or Round (corners bent round JoinRadius) (`SweepJoins`).",
    ),
    (
        ClassName::Sweep,
        "JoinRadius",
        "With Joins Round: how far round each corner bends, in units (less where the stretches are too short).",
    ),
    (
        ClassName::Sweep,
        "Flip",
        "Puts the shapes on the path's left instead of its right.",
    ),
    (ClassName::Sweep, "Material", "What the solid is made of."),
    (ClassName::Sweep, "Color", "The solid's color."),
    (
        ClassName::Sweep,
        "MaterialVariant",
        "A custom material for the solid, by name, in place of Material's own look.",
    ),
    (
        ClassName::Sweep,
        "TileSize",
        "How many units one repeat of its material's texture covers.",
    ),
    (
        ClassName::Sweep,
        "CanCollide",
        "Whether things bump into the solid.",
    ),
    (
        ClassName::Sweep,
        "CastShadow",
        "Whether the solid casts a shadow.",
    ),
    (
        ClassName::Revolve,
        "Axis",
        "X or Y: the sketch's axis, through its origin, that it turns round (`RevolveAxis`).",
    ),
    (
        ClassName::Revolve,
        "Angle",
        "Degrees it turns: 360 all the way round; less leaves flat ends (negative turns the other way).",
    ),
    (ClassName::Revolve, "Material", "What the solid is made of."),
    (ClassName::Revolve, "Color", "The solid's color."),
    (
        ClassName::Revolve,
        "MaterialVariant",
        "A custom material for the solid, by name, in place of Material's own look.",
    ),
    (
        ClassName::Revolve,
        "TileSize",
        "How many units one repeat of its material's texture covers.",
    ),
    (
        ClassName::Revolve,
        "CanCollide",
        "Whether things bump into the solid.",
    ),
    (
        ClassName::Revolve,
        "CastShadow",
        "Whether the solid casts a shadow.",
    ),
    (
        ClassName::Loft,
        "To",
        "The Sketch whose biggest shape the solid goes to, from its own sketch's biggest shape.",
    ),
    (ClassName::Loft, "Material", "What the solid is made of."),
    (ClassName::Loft, "Color", "The solid's color."),
    (
        ClassName::Loft,
        "MaterialVariant",
        "A custom material for the solid, by name, in place of Material's own look.",
    ),
    (
        ClassName::Loft,
        "TileSize",
        "How many units one repeat of its material's texture covers.",
    ),
    (
        ClassName::Loft,
        "CanCollide",
        "Whether things bump into the solid.",
    ),
    (
        ClassName::Loft,
        "CastShadow",
        "Whether the solid casts a shadow.",
    ),
    (
        ClassName::Extrude,
        "Edges",
        "Sharp, Fillet (rounded) or Chamfer (cut off flat): how the edges round its caps are finished (`ExtrudeEdges`). An open end of a hollow one stays sharp.",
    ),
    (
        ClassName::Extrude,
        "EdgeSize",
        "How far in a Fillet or Chamfer reaches, in units.",
    ),
    (
        ClassName::Extrude,
        "EdgesOn",
        "Both, Top or Bottom: which caps' edges Edges finishes (`ExtrudeEdgeEnds`).",
    ),
    (
        ClassName::Extrude,
        "ShellThickness",
        "Hollows the solid out to walls this thick, in units (a shell); 0 leaves it solid.",
    ),
    (
        ClassName::Extrude,
        "Shapes",
        "The names of the sketch's shapes it's made from, one a line (a shape inside one goes with it as a hole); \"\" uses every shape.",
    ),
    (
        ClassName::Sweep,
        "Shapes",
        "The names of the sketch's shapes it carries along its Path, one a line; \"\" uses every shape.",
    ),
    (
        ClassName::Revolve,
        "Shapes",
        "The names of the sketch's shapes it turns, one a line; \"\" uses every shape.",
    ),
    (
        ClassName::Extrude,
        "ShellOpen",
        "Top, Bottom or Both: which ends of a hollow solid are open (`ShellOpen`).",
    ),
    (
        ClassName::Extrude,
        "Pattern",
        "None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).",
    ),
    (
        ClassName::Extrude,
        "PatternCount",
        "How many copies, the original included (a Grid's count across the sketch's X).",
    ),
    (
        ClassName::Extrude,
        "PatternRows",
        "A Grid's rows, along the sketch's Y.",
    ),
    (
        ClassName::Extrude,
        "PatternSpacing",
        "A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.",
    ),
    (
        ClassName::Extrude,
        "PatternCenter",
        "The point on the sketch a Circle's copies turn round.",
    ),
    (
        ClassName::Extrude,
        "PatternAngle",
        "Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.",
    ),
    (
        ClassName::Sweep,
        "Pattern",
        "None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).",
    ),
    (
        ClassName::Sweep,
        "PatternCount",
        "How many copies, the original included (a Grid's count across the sketch's X).",
    ),
    (
        ClassName::Sweep,
        "PatternRows",
        "A Grid's rows, along the sketch's Y.",
    ),
    (
        ClassName::Sweep,
        "PatternSpacing",
        "A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.",
    ),
    (
        ClassName::Sweep,
        "PatternCenter",
        "The point on the sketch a Circle's copies turn round.",
    ),
    (
        ClassName::Sweep,
        "PatternAngle",
        "Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.",
    ),
    (
        ClassName::Revolve,
        "Pattern",
        "None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).",
    ),
    (
        ClassName::Revolve,
        "PatternCount",
        "How many copies, the original included (a Grid's count across the sketch's X).",
    ),
    (
        ClassName::Revolve,
        "PatternRows",
        "A Grid's rows, along the sketch's Y.",
    ),
    (
        ClassName::Revolve,
        "PatternSpacing",
        "A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.",
    ),
    (
        ClassName::Revolve,
        "PatternCenter",
        "The point on the sketch a Circle's copies turn round.",
    ),
    (
        ClassName::Revolve,
        "PatternAngle",
        "Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.",
    ),
    (
        ClassName::Loft,
        "Pattern",
        "None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).",
    ),
    (
        ClassName::Loft,
        "PatternCount",
        "How many copies, the original included (a Grid's count across the sketch's X).",
    ),
    (
        ClassName::Loft,
        "PatternRows",
        "A Grid's rows, along the sketch's Y.",
    ),
    (
        ClassName::Loft,
        "PatternSpacing",
        "A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.",
    ),
    (
        ClassName::Loft,
        "PatternCenter",
        "The point on the sketch a Circle's copies turn round.",
    ),
    (
        ClassName::Loft,
        "PatternAngle",
        "Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.",
    ),
    (
        ClassName::SketchHole,
        "Pattern",
        "None, Row, Grid or Circle: copies set out on the sketch, made as one solid (`SketchPattern`).",
    ),
    (
        ClassName::SketchHole,
        "PatternCount",
        "How many copies, the original included (a Grid's count across the sketch's X).",
    ),
    (
        ClassName::SketchHole,
        "PatternRows",
        "A Grid's rows, along the sketch's Y.",
    ),
    (
        ClassName::SketchHole,
        "PatternSpacing",
        "A Row's step from each copy to the next, or a Grid's spacing, along the sketch's X and Y, in units.",
    ),
    (
        ClassName::SketchHole,
        "PatternCenter",
        "The point on the sketch a Circle's copies turn round.",
    ),
    (
        ClassName::SketchHole,
        "PatternAngle",
        "Degrees a Circle's copies go round: 360 shares a whole turn out evenly; less puts a copy at each end.",
    ),
    (
        ClassName::Extrude,
        "Enabled",
        "Off, it's as if it weren't there: its solid, or what it cuts goes until it's turned on again, and its settings are kept.",
    ),
    (
        ClassName::Sweep,
        "Enabled",
        "Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.",
    ),
    (
        ClassName::Revolve,
        "Enabled",
        "Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.",
    ),
    (
        ClassName::Loft,
        "Enabled",
        "Off, it's as if it weren't there: its solid goes until it's turned on again, and its settings are kept.",
    ),
    (
        ClassName::SketchHole,
        "Enabled",
        "Off, it's as if it weren't there: its hole goes until it's turned on again, and its settings are kept.",
    ),
    (
        ClassName::SketchPoint,
        "Lock",
        "None, Horizontal or Vertical: keeps the stretch from this point to the next along the sketch's X or Y (`SketchLock`). The other points move to fit.",
    ),
    (
        ClassName::SketchPoint,
        "Length",
        "Keeps the stretch from this point to the next this many units long; 0 for any length.",
    ),
    (
        ClassName::SketchPoint,
        "Fixed",
        "Never moves this point to keep the path's constraints: the others move instead.",
    ),
    (
        ClassName::Sketch,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::SketchProfile,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::SketchPoint,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::Extrude,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::SketchHole,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::Sweep,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::Revolve,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::Loft,
        "Formulas",
        "Settings worked out from parameters (number attributes of this or any ancestor, the nearest first), one a line: `Distance = Height * 2`, `Size.X = Width - 1`. Lines starting `--` are notes.",
    ),
    (
        ClassName::SketchPoint,
        "CornerRadius",
        "Rounds the corner at the point by an arc of this radius, in units (a sketch fillet); 0 keeps it sharp.",
    ),
    (
        ClassName::SketchHole,
        "CountersinkAngle",
        "A Countersink's cone, in degrees across (90 is common for screws).",
    ),
    (
        ClassName::PlanOpening,
        "Model",
        "A model file stretched over the opening (as wide and tall as it, as deep as the wall and frame, its front facing out) instead of the built-in frame, leaves and glass. Empty (the default) builds them from parts.",
    ),
    (
        ClassName::PlanRoom,
        "Point",
        "A point inside the room on its FloorPlan, in units: the room is the smallest space the walls close round it. Where no walls close round it, it makes nothing.",
    ),
    (
        ClassName::PlanRoom,
        "Floor",
        "If true (the default), it lays a floor over the room, under the plan's ground.",
    ),
    (
        ClassName::PlanRoom,
        "FloorMaterial",
        "What its floor is made of.",
    ),
    (
        ClassName::PlanRoom,
        "FloorMaterialVariant",
        "A material file its floor is drawn with instead of FloorMaterial, tinted by FloorColor. Empty for none. Dropping a material on the floor in the editor sets it.",
    ),
    (
        ClassName::PlanRoom,
        "Roof",
        "The PlanRoof of its own over it, such as a lower wing's, or nil for the plan's main roof. A roof that rooms name covers just those rooms (joined where they meet); the main roof, which no room names, leaves them out.",
    ),
    (
        ClassName::PlanRoom,
        "WallFinish",
        "The finish on its side of the walls round it (`PlanWallFinish`), so each side of a wall between two rooms can differ; Default (the default) takes the plan's InsideFinish, Plain leaves the walls bare. A wall's own InsideFinish wins over it. A finish covers the room's wall paint.",
    ),
    (
        ClassName::PlanRoom,
        "WallFinishColor",
        "The color its wall finish is tinted; white (the default) shows it as pictured.",
    ),
    (
        ClassName::PlanRoom,
        "HasRoof",
        "If false, no roof covers it: a courtyard, a walled yard or a garden open to the sky inside the plan's walls. Its walls still stand; set Floor false too for bare ground.",
    ),
    (ClassName::PlanRoom, "FloorColor", "Its floor's color."),
    (
        ClassName::PlanRoom,
        "LabelOffset",
        "Where its name and area sit in the Floor Plan panel's drawing, from the room's middle: (0, 0) is the middle. Dragging the label in the drawing sets it.",
    ),
    (
        ClassName::PlanRoom,
        "Ceiling",
        "If true, it lays a ceiling under the top of its walls.",
    ),
    (ClassName::PlanRoom, "CeilingColor", "Its ceiling's color."),
    (
        ClassName::PlanRoom,
        "PaintWalls",
        "Paints the walls' faces round it in WallPaint, so each side of a wall can be its own color; the outside stays the plan's WallColor. The paint is drawn on the walls themselves, under any Surface Paint brushed onto them.",
    ),
    (
        ClassName::PlanRoom,
        "WallPaint",
        "The color of its walls' paint, while PaintWalls is on.",
    ),
    (
        ClassName::PlanRoom,
        "Baseboard",
        "A trim 0.6 tall along the walls' feet round it, stopping at doors, in the plan's TrimColor.",
    ),
    (
        ClassName::PlanRoom,
        "Crown",
        "A moulding 0.4 tall along the walls' tops round it (under the ceiling), in the plan's TrimColor.",
    ),
    (
        ClassName::ThirdPersonController,
        "Movement",
        "\"Walk\", \"Run\" or \"Crouch\", or any other name for a custom mode: the controller stops moving the character, and scripts and blocks move it. Set \"\" to clear a custom mode; the controller puts back the built-in mode it had. Set and read from a script or the set-property and property blocks.",
    ),
    (
        ClassName::ThirdPersonController,
        "MovementPreset",
        "A named set of movement settings. Setting a new name writes that preset's values into WalkSpeed, RunSpeed, JumpHeight, MaxSlopeAngle, MaxStepHeight, TurnSpeed, PushForce, Acceleration, Deceleration, AirControl, CoyoteTime, JumpBuffer, MaxJumps, JumpCutoff, TerminalVelocity, GroundFriction, CollisionMode, ClimbSpeed, WallClimb, MantleHeight, LedgeGrab, ShimmySpeed, PullUpSpeed, WallJump, SlopeSlide, RunSlide, SlideFriction, HardLandingHeight, LandingRoll, SwimSpeed, SprintSpeed, SprintBuildTime and GravityScale: \"Classic\" (the default: how characters always moved), \"Natural\" (moves like a person: a brisk walk, a jog that builds to a sprint, eased starts and stops, a low jump that stays in the air about half a second, ledge climbing and hangs that go along hand over hand and pull up onto the top, a slide when Crouch is pressed at a run, and a hard landing from higher than 6 units, rolled out of at a run; new projects' default character starts on it), \"Realistic\" (weighty, low jumps, slides on ice and steep slopes, climbs ledges, pushes crates, sweeps for walls), \"Arcade\" (fast and snappy, high jumps, pushes crates), \"Platformer\" (double jump, short hops, coyote time, wall jumps, ledge grabs) or \"Shooter\" (quick starts, low jumps, mantles over cover). Tune any value afterwards: setting the same name again keeps it. \"Custom\" writes nothing.",
    ),
    (
        ClassName::ThirdPersonController,
        "WalkSpeed",
        "How fast Movement \"Walk\" moves, in units a second, on flat ground.",
    ),
    (
        ClassName::ThirdPersonController,
        "RunSpeed",
        "How fast Movement \"Run\" moves, in units a second, on flat ground.",
    ),
    (
        ClassName::ThirdPersonController,
        "SprintSpeed",
        "Units a second a run builds up to while Run stays held on the ground, over SprintBuildTime seconds; the sprint holds through a jump and starts again once Run is let go or the character stops. 0, or no more than RunSpeed, never sprints.",
    ),
    (
        ClassName::ThirdPersonController,
        "SprintBuildTime",
        "Seconds of holding Run on the ground for a run to build from RunSpeed to SprintSpeed, eased in and out. 0 sprints at once.",
    ),
    (
        ClassName::ThirdPersonController,
        "JumpHeight",
        "How high a jump rises, in units. Space jumps during Play.",
    ),
    (
        ClassName::ThirdPersonController,
        "Jump",
        "Set true to jump once if the character is on the ground. The controller sets it back to false on its next step, so a jump in the air does nothing.",
    ),
    (
        ClassName::ThirdPersonController,
        "LookAround",
        "If true, a skinned character looks around while it plays, on each device: into a turn before its body gets there, at people near it and in front of it (picking someone every few seconds, sometimes no one), and, for the player's own character, where the camera looks while that's ahead of it. Its spine, neck and head share the turn, within 75 degrees to the side and 35 up or down, and a FaceControls with GazeMode Animation looks there with its eyes. It needs an Animator and a humanoid skeleton with a head.",
    ),
    (
        ClassName::ThirdPersonController,
        "LookTarget",
        "What the character looks at above everything else: a Part, an Attachment, or a Model (its head). It works even with LookAround off; set it to nil to stop. Its head turns to it more quickly than to what it looks at by itself.",
    ),
    (
        ClassName::ThirdPersonController,
        "HandPlacement",
        "If true, a skinned character puts its hands on what's beside it, on each device: flat on a wall it's close beside or facing, a little below the shoulder, and resting on a top at waist height (a rail, a counter, a table). Hands ease on and off, slide with the body, and leave things alone while running, in the air or holding a Tool. It needs an Animator, a humanoid skeleton with fingers, and a host that gives foot placement its rays.",
    ),
    (
        ClassName::ThirdPersonController,
        "FootPlacement",
        "If true, a skinned character plants each foot on what's under it on slopes and stairs, and lowers its hips to match, on each device. It needs an Animator and a skeleton with `LeftFoot` and `RightFoot` bones.",
    ),
    (
        ClassName::ThirdPersonController,
        "BodyLean",
        "0 to 1: how much a skinned character's body leans the way it moves, on each device: into turns, forward as it sets off and back as it pulls up, forward walking uphill and a little back downhill. The head keeps the eyes about level. 0 (the default) doesn't lean. It needs an Animator and a humanoid skeleton with a spine.",
    ),
    (
        ClassName::ThirdPersonController,
        "MaxSlopeAngle",
        "The steepest slope the character walks up, in degrees from flat. A steeper slope stops it.",
    ),
    (
        ClassName::ThirdPersonController,
        "MaxStepHeight",
        "The tallest ledge the character steps onto without jumping, in units. A taller one stops it.",
    ),
    (
        ClassName::ThirdPersonController,
        "Crouch",
        "Set true to crouch and false to stand. Holding C crouches too. The character stays crouched while something overhead is in the way of standing.",
    ),
    (
        ClassName::ThirdPersonController,
        "CrouchHeight",
        "How tall the character is while crouched, in units. Its parts squash toward its feet, and the camera drops as far as its top.",
    ),
    (
        ClassName::ThirdPersonController,
        "CrouchSpeedScale",
        "0 to 1: how much of WalkSpeed or RunSpeed the character keeps while crouched.",
    ),
    (
        ClassName::ThirdPersonController,
        "SnowSpeedScale",
        "0 to 1: how much of the Weather's SnowSlowdown the character feels wading through deep snow (1 by default; 0 isn't slowed).",
    ),
    (
        ClassName::ThirdPersonController,
        "SwimDepth",
        "0 to 1: how deep swimmable water must be for the character to swim, as a share of its height above its feet (0.7, its chest). Swimming, it floats with the surface this high up its body.",
    ),
    (
        ClassName::ThirdPersonController,
        "SwimSpeed",
        "How fast the character swims across, in units a second. The water's WaterCurrent carries it too.",
    ),
    (
        ClassName::ThirdPersonController,
        "SwimVerticalSpeed",
        "How fast the character swims up (holding Jump) or down (holding Crouch), in units a second. Jump at the surface leaps out of the water, as from the ground.",
    ),
    (
        ClassName::ThirdPersonController,
        "PushForce",
        "How hard the character pushes the loose (unanchored) parts it walks into, in force units: each step a part gains PushForce × the step's seconds ÷ its assembly's mass in speed, never more than the character walks into it. 0 (the default) doesn't push, so loose parts stop the character like walls. Around 1500 slides a 1 × 1 × 1 Plastic crate ahead at WalkSpeed; a part far heavier than the push holds still.",
    ),
    (
        ClassName::ThirdPersonController,
        "Acceleration",
        "How fast the character speeds up toward the way it's asked to go, in units a second squared. 0 (the default) reaches its speed at once, as characters always have. 100 reaches WalkSpeed 16 in about a sixth of a second.",
    ),
    (
        ClassName::ThirdPersonController,
        "Deceleration",
        "How fast the character slows down when nothing asks it to move, in units a second squared. 0 (the default) stops at once. Below Acceleration it slides to a stop.",
    ),
    (
        ClassName::ThirdPersonController,
        "AirControl",
        "0 to 1: how much steering the character has in the air, as a share of what Acceleration and Deceleration give it on the ground. 1 (the default) steers in the air as on the ground; 0 keeps the speed it left the ground with.",
    ),
    (
        ClassName::ThirdPersonController,
        "CoyoteTime",
        "Seconds after walking off an edge that a jump still works, as if from the ground. 0 (the default) jumps only from the ground. 0.1 is forgiving without being noticed.",
    ),
    (
        ClassName::ThirdPersonController,
        "JumpBuffer",
        "Seconds a Jump pressed in the air is kept: landing within that time jumps at once. 0 (the default) keeps none (holding Jump through the landing still jumps again).",
    ),
    (
        ClassName::ThirdPersonController,
        "MaxJumps",
        "How many jumps the character makes before it lands again, the first one included; each in the air needs Jump pressed again. 1 (the default) is one jump; 2 is a double jump.",
    ),
    (
        ClassName::ThirdPersonController,
        "JumpCutoff",
        "0 to 1: how much of its rising speed a jump loses when Jump is let go before the top, so a tap hops lower than a hold. 0 (the default) always jumps JumpHeight; a script's jump is never cut.",
    ),
    (
        ClassName::ThirdPersonController,
        "TerminalVelocity",
        "The fastest the character falls, in units a second. 0 (the default) has no limit.",
    ),
    (
        ClassName::ThirdPersonController,
        "GravityScale",
        "How strongly the Workspace's Gravity pulls the character, as a share: 1 (the default) is all of it. JumpHeight stays how high a jump reaches, so below 1 a jump rises and falls more slowly over a longer arc, and falls are slower too. The Natural preset sets 0.25, about 1.75 times real gravity, so a half-metre hop is half a second in the air.",
    ),
    (
        ClassName::ThirdPersonController,
        "GroundFriction",
        "Above 0, speeding up and slowing down (Acceleration and Deceleration) scale with how much the ground under the feet grips, against Plastic's friction, times this: on Ice a character slides. 0 (the default) grips the same everywhere.",
    ),
    (
        ClassName::ThirdPersonController,
        "CollisionMode",
        "How the character finds walls as it walks. \"Rays\" (the default) casts rays across at a few heights. \"Sweep\" also sweeps the body's shape (an upright cylinder from just over MaxStepHeight to the head) along each move, so a thin rail, a pillar or an edge between the rays stops it as well; it costs a little more each step.",
    ),
    (
        ClassName::ThirdPersonController,
        "ClimbSpeed",
        "Units a second the character climbs at. Walking into a ladder (a part tagged \"Ladder\", or any part in a Model tagged so) as high as its middle grabs it: pushing toward it climbs up, pulling away climbs down, sideways goes along it, Jump leaps off and Crouch lets go. At the top it climbs over; at the bottom it stands. 0 never climbs. 8 is the default.",
    ),
    (
        ClassName::ThirdPersonController,
        "WallClimb",
        "On, the character climbs any wall too steep to walk on (steeper than MaxSlopeAngle, not an overhang) as it climbs ladders, at ClimbSpeed. Off (the default), only ladders.",
    ),
    (
        ClassName::ThirdPersonController,
        "MantleHeight",
        "Ledges the character climbs onto: walking or jumping into one whose top is over MaxStepHeight and no higher than this over its feet, with room to stand on it, climbs up onto it at ClimbSpeed and walks on (over a thin wall it carries on off the far side, a vault). Crouch lets go. 0 (the default) never mantles.",
    ),
    (
        ClassName::ThirdPersonController,
        "LedgeGrab",
        "On, a falling character pushed toward a ledge whose top is within its hands' reach hangs from it, its head at the top: pushing toward the wall or Jump pulls up onto it, sideways goes along the ledge to its end, and pushing away or Crouch drops. Off (the default), it falls past.",
    ),
    (
        ClassName::ThirdPersonController,
        "ShimmySpeed",
        "Units a second a character hanging from a ledge goes along it (LedgeGrab), its hands going over one another on the top with HandPlacement on. 0 (the default) goes at ClimbSpeed, as it always did; the Natural preset sets 2 (0.7 m/s).",
    ),
    (
        ClassName::ThirdPersonController,
        "PullUpSpeed",
        "Units a second a character hanging from a ledge rises as it pulls up onto it (LedgeGrab): the default character's PullUp take keeps step with it however fast, pulling up, pressing over the edge, bringing a knee up and standing, and the pull-up ends with it standing on the top. 0 (the default) rises at ClimbSpeed and steps just over the edge, as it always did; the Natural preset sets 3.5 (about 1.4 s).",
    ),
    (
        ClassName::ThirdPersonController,
        "WallJump",
        "On, Jump pressed in the air beside a wall (upright, too steep to walk on) jumps as from the ground and kicks the character away from the wall at its walking speed; the kick fades over about half a second. A wall jump counts as the first jump, so with MaxJumps 2 a double jump can follow. Off (the default), Jump in the air does what MaxJumps says.",
    ),
    (
        ClassName::ThirdPersonController,
        "SlopeSlide",
        "On, a character standing on ground steeper than MaxSlopeAngle (but not a wall) slides down it: gravity speeds it up along the slope, no faster than it walks (or runs), it steers across the slope but not up it, and it stops sliding where the ground is walkable. Off (the default), it stands still there, as always.",
    ),
    (
        ClassName::ThirdPersonController,
        "RunSlide",
        "On, Crouch pressed while the character runs on the ground slides it along the ground, low, at the speed it ran: the keys steer it a little, it slows by SlideFriction and ends at a crouched walk's speed, crouched while Crouch is still held. Jump jumps out of it; a wall stops it; off an edge it falls. An Animator with SlideStart, Slide and SlideEnd states plays them. Off (the default), Crouch at a run crouches, as always.",
    ),
    (
        ClassName::ThirdPersonController,
        "SlideFriction",
        "How fast a slide from a run (RunSlide) slows, in units a second each second (14: from a sprint of 17, about a second and 10 units).",
    ),
    (
        ClassName::ThirdPersonController,
        "HardLandingHeight",
        "Above 0, a fall from higher than this, in units, lands hard: for about half a second the legs take it, slowing the character to a fifth of its speed and back, and it can't jump for the first 0.2 seconds. An Animator with a LandHard state plays it. 0 (the default) lands from any height as always.",
    ),
    (
        ClassName::ThirdPersonController,
        "LandingRoll",
        "On, a hard landing (HardLandingHeight) while the character runs on toward where it was going rolls instead: for 0.7 seconds it goes on low (crouched) at the speed it ran and comes up running. A hit stops it. An Animator with a LandRoll state plays it (else Roll). Off (the default), it lands hard.",
    ),
    (
        ClassName::ThirdPersonController,
        "CameraDistance",
        "How far behind the character the camera sits during Play, in units. The mouse wheel zooms it between CameraMinZoomDistance and CameraMaxZoomDistance and keeps the zoom here.",
    ),
    (
        ClassName::ThirdPersonController,
        "CameraMinZoomDistance",
        "The closest the mouse wheel zooms the camera, in units (at least 0.5). At 0.5, zooming all the way in puts the camera at the character's eyes (first person: the eye bones of a skinned body, and the mouse looks round without a button); set it higher to keep the camera behind the character. Set it to CameraMaxZoomDistance to lock the distance.",
    ),
    (
        ClassName::ThirdPersonController,
        "CameraMaxZoomDistance",
        "The farthest the mouse wheel zooms the camera out, in units.",
    ),
    (
        ClassName::ThirdPersonController,
        "CameraHeight",
        "How far above the character's feet the camera looks, in units.",
    ),
    (
        ClassName::FirstPersonController,
        "Movement",
        "\"Walk\", \"Run\" or \"Crouch\", or any other name for a custom mode: the controller stops moving the character, and scripts and blocks move it. Set \"\" to clear a custom mode; the controller puts back the built-in mode it had. Set and read from a script or the set-property and property blocks.",
    ),
    (
        ClassName::FirstPersonController,
        "MovementPreset",
        "A named set of movement settings. Setting a new name writes that preset's values into WalkSpeed, RunSpeed, JumpHeight, MaxSlopeAngle, MaxStepHeight, TurnSpeed, PushForce, Acceleration, Deceleration, AirControl, CoyoteTime, JumpBuffer, MaxJumps, JumpCutoff, TerminalVelocity, GroundFriction, CollisionMode, ClimbSpeed, WallClimb, MantleHeight, LedgeGrab, ShimmySpeed, PullUpSpeed, WallJump, SlopeSlide, RunSlide, SlideFriction, HardLandingHeight, LandingRoll, SwimSpeed, SprintSpeed, SprintBuildTime and GravityScale: \"Classic\" (the default: how characters always moved), \"Natural\" (moves like a person: a brisk walk, a jog that builds to a sprint, eased starts and stops, a low jump that stays in the air about half a second, ledge climbing and hangs that go along hand over hand and pull up onto the top, a slide when Crouch is pressed at a run, and a hard landing from higher than 6 units, rolled out of at a run; new projects' default character starts on it), \"Realistic\" (weighty, low jumps, slides on ice and steep slopes, climbs ledges, pushes crates, sweeps for walls), \"Arcade\" (fast and snappy, high jumps, pushes crates), \"Platformer\" (double jump, short hops, coyote time, wall jumps, ledge grabs) or \"Shooter\" (quick starts, low jumps, mantles over cover). Tune any value afterwards: setting the same name again keeps it. \"Custom\" writes nothing.",
    ),
    (
        ClassName::FirstPersonController,
        "WalkSpeed",
        "How fast Movement \"Walk\" moves, in units a second, on flat ground.",
    ),
    (
        ClassName::FirstPersonController,
        "RunSpeed",
        "How fast Movement \"Run\" moves, in units a second, on flat ground.",
    ),
    (
        ClassName::FirstPersonController,
        "SprintSpeed",
        "Units a second a run builds up to while Run stays held on the ground, over SprintBuildTime seconds; the sprint holds through a jump and starts again once Run is let go or the character stops. 0, or no more than RunSpeed, never sprints.",
    ),
    (
        ClassName::FirstPersonController,
        "SprintBuildTime",
        "Seconds of holding Run on the ground for a run to build from RunSpeed to SprintSpeed, eased in and out. 0 sprints at once.",
    ),
    (
        ClassName::FirstPersonController,
        "JumpHeight",
        "How high a jump rises, in units. Space jumps during Play.",
    ),
    (
        ClassName::FirstPersonController,
        "Jump",
        "Set true to jump once if the character is on the ground. The controller sets it back to false on its next step, so a jump in the air does nothing.",
    ),
    (
        ClassName::FirstPersonController,
        "LookAround",
        "If true, a skinned character looks around while it plays, on each device: into a turn before its body gets there, at people near it and in front of it (picking someone every few seconds, sometimes no one), and, for the player's own character, where the camera looks while that's ahead of it. Its spine, neck and head share the turn, within 75 degrees to the side and 35 up or down, and a FaceControls with GazeMode Animation looks there with its eyes. It needs an Animator and a humanoid skeleton with a head.",
    ),
    (
        ClassName::FirstPersonController,
        "LookTarget",
        "What the character looks at above everything else: a Part, an Attachment, or a Model (its head). It works even with LookAround off; set it to nil to stop. Its head turns to it more quickly than to what it looks at by itself.",
    ),
    (
        ClassName::FirstPersonController,
        "HandPlacement",
        "If true, a skinned character puts its hands on what's beside it, on each device: flat on a wall it's close beside or facing, a little below the shoulder, and resting on a top at waist height (a rail, a counter, a table). Hands ease on and off, slide with the body, and leave things alone while running, in the air or holding a Tool. It needs an Animator, a humanoid skeleton with fingers, and a host that gives foot placement its rays.",
    ),
    (
        ClassName::FirstPersonController,
        "FootPlacement",
        "If true, a skinned character plants each foot on what's under it on slopes and stairs, and lowers its hips to match, on each device. It needs an Animator and a skeleton with `LeftFoot` and `RightFoot` bones.",
    ),
    (
        ClassName::FirstPersonController,
        "BodyLean",
        "0 to 1: how much a skinned character's body leans the way it moves, on each device: into turns, forward as it sets off and back as it pulls up, forward walking uphill and a little back downhill. The head keeps the eyes about level. 0 (the default) doesn't lean. It needs an Animator and a humanoid skeleton with a spine.",
    ),
    (
        ClassName::FirstPersonController,
        "MaxSlopeAngle",
        "The steepest slope the character walks up, in degrees from flat. A steeper slope stops it.",
    ),
    (
        ClassName::FirstPersonController,
        "MaxStepHeight",
        "The tallest ledge the character steps onto without jumping, in units. A taller one stops it.",
    ),
    (
        ClassName::FirstPersonController,
        "Crouch",
        "Set true to crouch and false to stand. Holding C crouches too. The character stays crouched while something overhead is in the way of standing.",
    ),
    (
        ClassName::FirstPersonController,
        "CrouchHeight",
        "How tall the character is while crouched, in units. Its parts squash toward its feet, and the eyes drop as far as its top.",
    ),
    (
        ClassName::FirstPersonController,
        "CrouchSpeedScale",
        "0 to 1: how much of WalkSpeed or RunSpeed the character keeps while crouched.",
    ),
    (
        ClassName::FirstPersonController,
        "SnowSpeedScale",
        "0 to 1: how much of the Weather's SnowSlowdown the character feels wading through deep snow (1 by default; 0 isn't slowed).",
    ),
    (
        ClassName::FirstPersonController,
        "SwimDepth",
        "0 to 1: how deep swimmable water must be for the character to swim, as a share of its height above its feet (0.7, its chest). Swimming, it floats with the surface this high up its body.",
    ),
    (
        ClassName::FirstPersonController,
        "SwimSpeed",
        "How fast the character swims across, in units a second. The water's WaterCurrent carries it too.",
    ),
    (
        ClassName::FirstPersonController,
        "SwimVerticalSpeed",
        "How fast the character swims up (holding Jump) or down (holding Crouch), in units a second. Jump at the surface leaps out of the water, as from the ground.",
    ),
    (
        ClassName::FirstPersonController,
        "PushForce",
        "How hard the character pushes the loose (unanchored) parts it walks into, in force units: each step a part gains PushForce × the step's seconds ÷ its assembly's mass in speed, never more than the character walks into it. 0 (the default) doesn't push, so loose parts stop the character like walls. Around 1500 slides a 1 × 1 × 1 Plastic crate ahead at WalkSpeed; a part far heavier than the push holds still.",
    ),
    (
        ClassName::FirstPersonController,
        "Acceleration",
        "How fast the character speeds up toward the way it's asked to go, in units a second squared. 0 (the default) reaches its speed at once, as characters always have. 100 reaches WalkSpeed 16 in about a sixth of a second.",
    ),
    (
        ClassName::FirstPersonController,
        "Deceleration",
        "How fast the character slows down when nothing asks it to move, in units a second squared. 0 (the default) stops at once. Below Acceleration it slides to a stop.",
    ),
    (
        ClassName::FirstPersonController,
        "AirControl",
        "0 to 1: how much steering the character has in the air, as a share of what Acceleration and Deceleration give it on the ground. 1 (the default) steers in the air as on the ground; 0 keeps the speed it left the ground with.",
    ),
    (
        ClassName::FirstPersonController,
        "CoyoteTime",
        "Seconds after walking off an edge that a jump still works, as if from the ground. 0 (the default) jumps only from the ground. 0.1 is forgiving without being noticed.",
    ),
    (
        ClassName::FirstPersonController,
        "JumpBuffer",
        "Seconds a Jump pressed in the air is kept: landing within that time jumps at once. 0 (the default) keeps none (holding Jump through the landing still jumps again).",
    ),
    (
        ClassName::FirstPersonController,
        "MaxJumps",
        "How many jumps the character makes before it lands again, the first one included; each in the air needs Jump pressed again. 1 (the default) is one jump; 2 is a double jump.",
    ),
    (
        ClassName::FirstPersonController,
        "JumpCutoff",
        "0 to 1: how much of its rising speed a jump loses when Jump is let go before the top, so a tap hops lower than a hold. 0 (the default) always jumps JumpHeight; a script's jump is never cut.",
    ),
    (
        ClassName::FirstPersonController,
        "TerminalVelocity",
        "The fastest the character falls, in units a second. 0 (the default) has no limit.",
    ),
    (
        ClassName::FirstPersonController,
        "GravityScale",
        "How strongly the Workspace's Gravity pulls the character, as a share: 1 (the default) is all of it. JumpHeight stays how high a jump reaches, so below 1 a jump rises and falls more slowly over a longer arc, and falls are slower too. The Natural preset sets 0.25, about 1.75 times real gravity, so a half-metre hop is half a second in the air.",
    ),
    (
        ClassName::FirstPersonController,
        "GroundFriction",
        "Above 0, speeding up and slowing down (Acceleration and Deceleration) scale with how much the ground under the feet grips, against Plastic's friction, times this: on Ice a character slides. 0 (the default) grips the same everywhere.",
    ),
    (
        ClassName::FirstPersonController,
        "CollisionMode",
        "How the character finds walls as it walks. \"Rays\" (the default) casts rays across at a few heights. \"Sweep\" also sweeps the body's shape (an upright cylinder from just over MaxStepHeight to the head) along each move, so a thin rail, a pillar or an edge between the rays stops it as well; it costs a little more each step.",
    ),
    (
        ClassName::FirstPersonController,
        "ClimbSpeed",
        "Units a second the character climbs at. Walking into a ladder (a part tagged \"Ladder\", or any part in a Model tagged so) as high as its middle grabs it: pushing toward it climbs up, pulling away climbs down, sideways goes along it, Jump leaps off and Crouch lets go. At the top it climbs over; at the bottom it stands. 0 never climbs. 8 is the default.",
    ),
    (
        ClassName::FirstPersonController,
        "WallClimb",
        "On, the character climbs any wall too steep to walk on (steeper than MaxSlopeAngle, not an overhang) as it climbs ladders, at ClimbSpeed. Off (the default), only ladders.",
    ),
    (
        ClassName::FirstPersonController,
        "MantleHeight",
        "Ledges the character climbs onto: walking or jumping into one whose top is over MaxStepHeight and no higher than this over its feet, with room to stand on it, climbs up onto it at ClimbSpeed and walks on (over a thin wall it carries on off the far side, a vault). Crouch lets go. 0 (the default) never mantles.",
    ),
    (
        ClassName::FirstPersonController,
        "LedgeGrab",
        "On, a falling character pushed toward a ledge whose top is within its hands' reach hangs from it, its head at the top: pushing toward the wall or Jump pulls up onto it, sideways goes along the ledge to its end, and pushing away or Crouch drops. Off (the default), it falls past.",
    ),
    (
        ClassName::FirstPersonController,
        "ShimmySpeed",
        "Units a second a character hanging from a ledge goes along it (LedgeGrab), its hands going over one another on the top with HandPlacement on. 0 (the default) goes at ClimbSpeed, as it always did; the Natural preset sets 2 (0.7 m/s).",
    ),
    (
        ClassName::FirstPersonController,
        "PullUpSpeed",
        "Units a second a character hanging from a ledge rises as it pulls up onto it (LedgeGrab): the default character's PullUp take keeps step with it however fast, pulling up, pressing over the edge, bringing a knee up and standing, and the pull-up ends with it standing on the top. 0 (the default) rises at ClimbSpeed and steps just over the edge, as it always did; the Natural preset sets 3.5 (about 1.4 s).",
    ),
    (
        ClassName::FirstPersonController,
        "WallJump",
        "On, Jump pressed in the air beside a wall (upright, too steep to walk on) jumps as from the ground and kicks the character away from the wall at its walking speed; the kick fades over about half a second. A wall jump counts as the first jump, so with MaxJumps 2 a double jump can follow. Off (the default), Jump in the air does what MaxJumps says.",
    ),
    (
        ClassName::FirstPersonController,
        "SlopeSlide",
        "On, a character standing on ground steeper than MaxSlopeAngle (but not a wall) slides down it: gravity speeds it up along the slope, no faster than it walks (or runs), it steers across the slope but not up it, and it stops sliding where the ground is walkable. Off (the default), it stands still there, as always.",
    ),
    (
        ClassName::FirstPersonController,
        "RunSlide",
        "On, Crouch pressed while the character runs on the ground slides it along the ground, low, at the speed it ran: the keys steer it a little, it slows by SlideFriction and ends at a crouched walk's speed, crouched while Crouch is still held. Jump jumps out of it; a wall stops it; off an edge it falls. An Animator with SlideStart, Slide and SlideEnd states plays them. Off (the default), Crouch at a run crouches, as always.",
    ),
    (
        ClassName::FirstPersonController,
        "SlideFriction",
        "How fast a slide from a run (RunSlide) slows, in units a second each second (14: from a sprint of 17, about a second and 10 units).",
    ),
    (
        ClassName::FirstPersonController,
        "HardLandingHeight",
        "Above 0, a fall from higher than this, in units, lands hard: for about half a second the legs take it, slowing the character to a fifth of its speed and back, and it can't jump for the first 0.2 seconds. An Animator with a LandHard state plays it. 0 (the default) lands from any height as always.",
    ),
    (
        ClassName::FirstPersonController,
        "LandingRoll",
        "On, a hard landing (HardLandingHeight) while the character runs on toward where it was going rolls instead: for 0.7 seconds it goes on low (crouched) at the speed it ran and comes up running. A hit stops it. An Animator with a LandRoll state plays it (else Roll). Off (the default), it lands hard.",
    ),
    (
        ClassName::ThirdPersonController,
        "Sit",
        "True while the character sits on a Seat (its Movement reads \"Seated\"). Set it false to stand the character up a little in front of the seat, as Jump does. Setting it true does nothing; use `seat:Sit(controller)`.",
    ),
    (
        ClassName::FirstPersonController,
        "Sit",
        "True while the character sits on a Seat (its Movement reads \"Seated\"). Set it false to stand the character up a little in front of the seat, as Jump does. Setting it true does nothing; use `seat:Sit(controller)`.",
    ),
    (
        ClassName::ThirdPersonController,
        "MoveDirection",
        "Where the character walks while no move key is held for it, across the ground (Y is ignored); a length under 1 walks that much slower. A controller that doesn't receive input (an NPC's) walks it too. Avatar:Move and MoveTo set it.",
    ),
    (
        ClassName::ThirdPersonController,
        "PlatformStand",
        "If true, the controller neither moves nor jumps the character; it stays where it is until this is false again.",
    ),
    (
        ClassName::ThirdPersonController,
        "AutoRotate",
        "If true, the character turns about the middle of its body to face the way it walks (a first-person one, the way the camera looks). It's taken to face -Z when Play starts.",
    ),
    (
        ClassName::FirstPersonController,
        "MoveDirection",
        "Where the character walks while no move key is held for it, across the ground (Y is ignored); a length under 1 walks that much slower. A controller that doesn't receive input (an NPC's) walks it too. Avatar:Move and MoveTo set it.",
    ),
    (
        ClassName::FirstPersonController,
        "PlatformStand",
        "If true, the controller neither moves nor jumps the character; it stays where it is until this is false again.",
    ),
    (
        ClassName::ThirdPersonController,
        "TurnSpeed",
        "The fastest the character turns to face the way it walks, in degrees a second (720). Each step turns it part of the way that's left, so it eases into a turn and settles at the end, and a turn started goes on to the end after the keys are let go. 0 turns it at once. A camera at the eyes (a first-person one, or a third-person one zoomed all the way in) turns the character with the camera at once.",
    ),
    (
        ClassName::FirstPersonController,
        "TurnSpeed",
        "The fastest the character turns to face the way it walks, in degrees a second (720). Each step turns it part of the way that's left, so it eases into a turn and settles at the end, and a turn started goes on to the end after the keys are let go. 0 turns it at once. A camera at the eyes (a first-person one, or a third-person one zoomed all the way in) turns the character with the camera at once.",
    ),
    (
        ClassName::FirstPersonController,
        "AutoRotate",
        "If true, the character turns about the middle of its body to face the way it walks (a first-person one, the way the camera looks). It's taken to face -Z when Play starts.",
    ),
    (
        ClassName::Seat,
        "Occupant",
        "The character controller sitting on the seat, or nil. Read-only: `seat:Sit(controller)` sits one, and `controller.Sit = false` stands it up.",
    ),
    (
        ClassName::Seat,
        "Disabled",
        "If true, characters that touch the seat don't sit on it. `seat:Sit(controller)` still works.",
    ),
    (
        ClassName::Seat,
        "SeatOffset",
        "An Attachment where a sitting character's feet go, or nil for the middle of the seat's top face.",
    ),
    (
        ClassName::VehicleSeat,
        "MaxSpeed",
        "Units a second the driven wheels stop pushing at. They push less the closer the car gets.",
    ),
    (
        ClassName::VehicleSeat,
        "Torque",
        "How hard the driven wheels push at full Throttle: units a second squared on flat ground, whatever the car weighs (in first gear at the engine's best, with Gears). At the default 80 a car climbs slopes up to about 24°.",
    ),
    (
        ClassName::VehicleSeat,
        "TurnSpeed",
        "Degrees a second the steering wheels turn toward where Steer points them.",
    ),
    (
        ClassName::VehicleSeat,
        "SteerAngle",
        "Degrees the wheels with Steers on turn at full Steer.",
    ),
    (
        ClassName::VehicleSeat,
        "Throttle",
        "-1 (full reverse) to 1 (full forward). While someone sits on the seat, the Move action sets it every frame (W and S, or a stick); scripts set it to drive an empty car. Getting out sets it to 0.",
    ),
    (
        ClassName::VehicleSeat,
        "Steer",
        "-1 (left) to 1 (right), set like Throttle (A and D, or a stick).",
    ),
    (
        ClassName::VehicleSeat,
        "HandBrake",
        "If true, the wheels with Brakes on hold the car still. An empty seat with no Throttle holds the car the same way; otherwise a car with no Throttle coasts, slowing a little.",
    ),
    (
        ClassName::VehicleSeat,
        "VehiclePreset",
        "How the car drives, in one choice: Classic (one steady push, as cars always drove), Car, Truck, Sports or OffRoad. Picking one writes MaxSpeed, Torque, TurnSpeed, SteerAngle, Gears, IdleRpm, RedlineRpm, Ackermann, SteerAtSpeed, AntiRoll, BodyRoll and BrakeStrength; picking the same one again keeps what was tuned after. Custom writes nothing.",
    ),
    (
        ClassName::VehicleSeat,
        "Gears",
        "Forward gears of the automatic gearbox, 0 for none. With gears, the engine runs between IdleRpm and RedlineRpm, the top gear reaches MaxSpeed at the redline, the gearbox shifts by the engine's speed, reverse is as short as first, and Torque is the push in first gear.",
    ),
    (
        ClassName::VehicleSeat,
        "IdleRpm",
        "The engine's speed at rest, for the gearbox and Rpm.",
    ),
    (
        ClassName::VehicleSeat,
        "RedlineRpm",
        "The engine's most speed: the gearbox shifts up just under it, and the limiter stops the push at it.",
    ),
    (
        ClassName::VehicleSeat,
        "Ackermann",
        "0 to 1. At 1 each steering wheel turns round the same point on the line of the wheels that don't steer, so the inside wheel turns tighter, as a real steering axle does; at 0 both turn alike.",
    ),
    (
        ClassName::VehicleSeat,
        "SteerAtSpeed",
        "How much of SteerAngle is left at MaxSpeed (0 to 1): the faster the car, the less it steers, so it doesn't spin at speed. 1 steers fully at any speed.",
    ),
    (
        ClassName::VehicleSeat,
        "AntiRoll",
        "How hard each axle's anti-roll bar (two wheels side by side) keeps the car level in a turn, like SuspensionStiffness. 0 for none.",
    ),
    (
        ClassName::VehicleSeat,
        "BodyRoll",
        "0 to 1: how much the tires' sideways grip leans the car in a turn. 1 leans as much as it would; the default 0.1 barely.",
    ),
    (
        ClassName::VehicleSeat,
        "SteeringWheel",
        "A part in the cabin that turns as the car steers, as a steering wheel does: physics turns it round its own Z axis (point Z along the column, toward the driver) from where it was when the car started moving. Leave it unwelded and Anchored, as a VehicleWheel's WheelPart is. None for none.",
    ),
    (
        ClassName::VehicleSeat,
        "SteeringRatio",
        "How many times as far the SteeringWheel turns as the steering wheels do: about 14 in a car, so it turns about one and a quarter times each way at a SteerAngle of 30.",
    ),
    (
        ClassName::VehicleSeat,
        "BrakeStrength",
        "Units a second squared the brakes slow the car when Throttle is against the way it rolls (S while going forward); once it has all but stopped, it reverses. 0: Throttle pushes back instead.",
    ),
    (
        ClassName::VehicleSeat,
        "Speed",
        "Read-only: units a second the car rolls forward (negative backward), written by physics every frame.",
    ),
    (
        ClassName::VehicleSeat,
        "Gear",
        "Read-only: the gear it's in, -1 reverse, 0 none, 1 and up forward (1 or -1 without Gears).",
    ),
    (
        ClassName::VehicleSeat,
        "Rpm",
        "Read-only: the engine's speed, between IdleRpm and RedlineRpm, for a rev counter or an engine sound's PlaybackSpeed.",
    ),
    (
        ClassName::VehicleWheel,
        "Position",
        "The wheel's middle with its spring at rest length, in units from the middle of its part, along the part's own axes.",
    ),
    (
        ClassName::VehicleWheel,
        "Orientation",
        "How the wheel is turned relative to its part, in degrees like a Part's Orientation. The wheel rolls toward its -Z, turns on its X axle, and its spring is along its Y.",
    ),
    (
        ClassName::VehicleWheel,
        "Radius",
        "The wheel's radius in units. Its bottom is this far below its middle.",
    ),
    (
        ClassName::VehicleWheel,
        "SuspensionRestLength",
        "Units of spring above the wheel's middle. The car's weight squashes it; a wheel off the ground hangs at this length.",
    ),
    (
        ClassName::VehicleWheel,
        "SuspensionStiffness",
        "How hard the spring pushes back for each unit it's squashed, whatever the car weighs. With four wheels, the default 100 squashes each half a unit at rest.",
    ),
    (
        ClassName::VehicleWheel,
        "SuspensionDamping",
        "How much the spring holds back bouncing. Higher settles the car sooner; the engine lowers it where more would make the car rock.",
    ),
    (
        ClassName::VehicleWheel,
        "Friction",
        "How much grip the tire has before it slides, braking or pushing, on Plastic. Other ground scales it by its friction: Concrete grips more, Ice almost not at all.",
    ),
    (
        ClassName::VehicleWheel,
        "WheelPartOrientation",
        "How the WheelPart is turned on the wheel, in degrees like an Orientation, so a model's wheel keeps the way it was made (its hubcap facing out) while it spins and steers. Make Drivable sets it.",
    ),
    (
        ClassName::VehicleWheel,
        "Steers",
        "If true, the wheel turns with the seat's Steer.",
    ),
    (
        ClassName::VehicleWheel,
        "Driven",
        "If true, the wheel pushes with the seat's Throttle.",
    ),
    (
        ClassName::VehicleWheel,
        "Brakes",
        "If true, the wheel holds the car on the HandBrake, and when nobody drives.",
    ),
    (
        ClassName::VehicleWheel,
        "WheelPart",
        "A part moved to the wheel every frame during Play, spinning as it rolls and turning as it steers: its middle at the wheel's and its X along the axle, as a Cylinder's round faces are. Make it Anchored with CanCollide off; nil shows nothing.",
    ),
    (
        ClassName::VehicleWheel,
        "DustIntensity",
        "Multiplier for how much dust, snow powder, water spray, or mud this wheel kicks up while rolling. Set to 0 to disable wheel particles, 1 for light natural dust, or up to 3 for thick off-road plumes.",
    ),
    (
        ClassName::Ragdoll,
        "Enabled",
        "If true, physics moves the ragdoll's capsules and they pose the bones (the MeshPart follows the hips across the ground). Setting it false blends back to the Animator's pose over BlendTime, after playing GetUpState.",
    ),
    (
        ClassName::Ragdoll,
        "BlendTime",
        "Seconds to blend from where the ragdoll lies back to the Animator's pose once Enabled is false.",
    ),
    (
        ClassName::Ragdoll,
        "GetUpState",
        "The name of the Animator's state to play (with no blend of its own) when Enabled turns false, such as a getting-up clip, or empty to carry on with the state playing.",
    ),
    (
        ClassName::Ragdoll,
        "GetUpFaceDownState",
        "The state to play instead of GetUpState when the ragdoll lies face down as Enabled turns false (a getting-up clip that starts on the front), or empty to use GetUpState either way.",
    ),
    (
        ClassName::Ragdoll,
        "HitReaction",
        "How strongly the character flinches from a Hit while the ragdoll is off: 1 as a body of its weight would, 0 not at all, 2 twice as far.",
    ),
    (
        ClassName::Ragdoll,
        "Strength",
        "While Enabled, how hard its joints pull toward the pose the Animator is playing under it (a powered ragdoll): 0 limp, 1 holding the pose against gravity, as stiff as the heavier side of each joint needs. Set it high as a character is hit and back to 0 as it gives way, so it falls stiffly, then slumps.",
    ),
    (
        ClassName::FaceControls,
        "Enabled",
        "If false, the face rests: the model's own blend shape values, and the eyes and jaw as the body's pose has them.",
    ),
    (
        ClassName::FaceControls,
        "Profile",
        "The face profile mapping the controls to the model's blend shapes and bones: a built-in one's name (`\"axcenity\"`, `\"arkit\"` or `\"vroid\"`), a `*.face.json` file's path, or empty for the one that names the most of the model's blend shapes.",
    ),
    (
        ClassName::FaceControls,
        "LayerOrder",
        "The face layers' order, lowest first, as names separated by commas (`\"Base, Expression, Dialogue, Procedural, Override\"`): Base is these properties, Expression is `SetExpression`'s, Dialogue is lip sync, Procedural is blinking, gaze and idle motion, and Override is `SetOverride`'s. Layers left out keep their place after the named ones.",
    ),
    (
        ClassName::FaceControls,
        "BlinkEnabled",
        "Whether the eyes blink by themselves, now and then.",
    ),
    (
        ClassName::FaceControls,
        "BlinkEyes",
        "Which eyes blink by themselves: `\"Both\"`, `\"Left\"` or `\"Right\"`.",
    ),
    (
        ClassName::FaceControls,
        "BlinkIntervalMin",
        "The fewest seconds between blinks; each wait is a random time from this to BlinkIntervalMax.",
    ),
    (
        ClassName::FaceControls,
        "BlinkIntervalMax",
        "The most seconds between blinks.",
    ),
    (
        ClassName::FaceControls,
        "BlinkDuration",
        "Seconds a blink takes, closing and opening.",
    ),
    (
        ClassName::FaceControls,
        "DoubleBlinkChance",
        "How often a blink is followed straight away by another, from 0 (never) to 1 (always).",
    ),
    (
        ClassName::FaceControls,
        "GazeMode",
        "What the eyes look at: `\"Animation\"` (only what the controls say), `\"Camera\"`, `\"Target\"` (GazeTarget) or `\"Position\"` (GazePosition). The eyes turn within the face profile's limits and look ahead again when the target is too far round.",
    ),
    (
        ClassName::FaceControls,
        "GazeTarget",
        "With GazeMode `\"Target\"`: the part, Attachment or character (a Model, looked at in its Head) to look at.",
    ),
    (
        ClassName::FaceControls,
        "GazePosition",
        "With GazeMode `\"Position\"`: the point in the world to look at.",
    ),
    (
        ClassName::FaceControls,
        "GazeSmoothing",
        "About how many seconds the eyes take to catch up with a moving target; 0 follows at once.",
    ),
    (
        ClassName::FaceControls,
        "GazeWeight",
        "How much the gaze counts over the eye controls, from 0 to 1.",
    ),
    (
        ClassName::FaceControls,
        "IdleMotion",
        "Small movements a living face makes by itself (the eyes darting, the brows drifting), from 0 (none) to 1.",
    ),
    (
        ClassName::FaceControls,
        "Liveliness",
        "How alive the character looks by itself, from 0 (only what's played on it) to 1 (0.5 by default): blinks that vary in length and depth, the mouth's corners and the lids never quite still, now and then the lips pressing together, and its shares GlanceAway, HeadMotion and Breathing. Character Studio's Natural is 0.7. For posing and pictures, set it to 0.",
    ),
    (
        ClassName::FaceControls,
        "GlanceAway",
        "The share of Liveliness, 0 to 1, that goes to the eyes glancing away for a moment from what they look at (GazeMode Camera, Target or Position) and coming back, as people do in conversation. A big glance often comes with a blink.",
    ),
    (
        ClassName::FaceControls,
        "HeadMotion",
        "The share of Liveliness, 0 to 1, that goes to the head: turning part of the way toward what the eyes look at (a little after them) and drifting by itself. It turns the Neck and Head bones of a humanoid skeleton.",
    ),
    (
        ClassName::FaceControls,
        "Breathing",
        "The share of Liveliness, 0 to 1, that goes to breathing: the chest rising and falling 12 to 17 times a minute, the shoulders with it, and the upper body's small sway. Left alone while the character is a ragdoll.",
    ),
    (
        ClassName::FaceControls,
        "Reactions",
        "How much the face answers what the character's body does in play, from 0 (not at all, the default) to 1: it strains sprinting and climbing, gets out of breath the longer it runs and pants a while after it stops (its breathing quickens too, with Breathing), and winces on a hard landing or a hit that takes Health. They are the expressions Straining, Panting, Wincing and Pain (a project's own of the same name first), shown under the expressions scripts play, which win where they meet.",
    ),
    (
        ClassName::FaceControls,
        "ExpressionStagger",
        "How out of step the face's parts are as an expression comes and goes, as real faces are: the share of the transition, 0 to 0.5, the mouth trails the brows and eyes by as an expression arrives (and lets go before them as it leaves). 0 moves every part together.",
    ),
    (
        ClassName::FaceControls,
        "VisemeMap",
        "Which viseme map lip sync uses: what each of the 12 visemes (Silence, AI, E, O, U, FV, L, MBP, WQ, TH, TDN, KG) does to the controls, and how much of the opening the jaw carries. A `*.visemes.json` file's name or path in assets/faces/visemes, or empty for the built-in one.",
    ),
    (
        ClassName::FaceControls,
        "LipSyncSmoothing",
        "Seconds one viseme takes to blend into the next during lip sync.",
    ),
    (
        ClassName::FaceControls,
        "LipSyncAnticipation",
        "Seconds before its time each viseme starts, since mouths move a little before the sound comes.",
    ),
    (
        ClassName::FaceControls,
        "LipSyncStyle",
        "How a lip sync's mouth shapes run together. `Natural`: the jaw, the lips and the tongue each follow the sounds that need them most, as a real mouth does (the lips round early for an \"oo\", and always close on an M, B or P). `Simple`: each shape cross-fades into the next over LipSyncSmoothing seconds.",
    ),
    (
        ClassName::FaceControls,
        "SpeechExpressiveness",
        "How much the brows and head mark the stressed words of a spoken line and its questions, from 0 (not at all) through 1 (normal) to 2 (strong). The marks come from the line's lip sync: a typed line's (Say) or one made from a recording.",
    ),
    (
        ClassName::FaceControls,
        "ProceduralEnabled",
        "If false, the face doesn't blink, look about or move by itself: it shows only its controls, expressions, lip sync and overrides. For background characters, or a face a cutscene keys whole.",
    ),
    (
        ClassName::FaceControls,
        "LodDistance",
        "Units from the camera where the face starts costing less: beyond it the face updates 15 times a second without idle motion, beyond twice it only its expressions 4 times a second, and beyond four times it (or out of view) it rests. 0 keeps it whole at any distance.",
    ),
    (
        ClassName::FaceControls,
        "ReplicateExpressions",
        "In multiplayer, whether expressions set on the server (`SetExpression`, `ClearExpression`) show on players' devices. Off, each device's own ClientScripts set them.",
    ),
    (
        ClassName::FaceControls,
        "ReplicateOverrides",
        "In multiplayer, whether overrides and layer settings set on the server (`SetOverride`, `ClearOverrides`, `SetLayer`) go to players' devices.",
    ),
    (
        ClassName::FaceControls,
        "ReplicateLipSync",
        "In multiplayer, whether a lip sync played on the server (`PlayLipSync`, `StopLipSync`) plays on players' devices, kept in time with the server's.",
    ),
    (
        ClassName::FaceControls,
        "ReplicationRate",
        "In multiplayer, the most times a second the face's changes go to players' devices (they blend between them themselves). 0 sends every change at once.",
    ),
    (
        ClassName::IKControl,
        "Type",
        "How it turns the bones: `\"Position\"` puts EndEffector at the Target, `\"Rotation\"` turns it as the Target is turned from the MeshPart, `\"Transform\"` does both, and `\"LookAt\"` faces it at the Target.",
    ),
    (
        ClassName::IKControl,
        "Enabled",
        "If false, the pose goes back to the plain animation over SmoothTime.",
    ),
    (
        ClassName::IKControl,
        "EndEffector",
        "The bone that reaches or faces the Target, by its name or path, such as `\"Head\"` (which finds `rig:Head`).",
    ),
    (
        ClassName::IKControl,
        "ChainRoot",
        "The highest bone that turns. Empty is the two bones above EndEffector for Position and Transform, or just EndEffector for LookAt and Rotation.",
    ),
    (
        ClassName::IKControl,
        "Target",
        "The Part or Attachment to reach or face. With none, the pose goes back to the plain animation over SmoothTime.",
    ),
    (
        ClassName::IKControl,
        "Pole",
        "A Part or Attachment that the elbow or knee of a Position or Transform chain bends toward. With none, the limb bends the way it already bends.",
    ),
    (
        ClassName::IKControl,
        "ReachWithBody",
        "For a humanoid's hand or foot with no ChainRoot: when its arm or leg can't reach the Target alone, the spine bends and turns toward it within a back's limits and the hips move for the rest, while feet with no reach of their own stay where they stand (a body reaching low crouches). Off, the limb reaches alone and stops short.",
    ),
    (
        ClassName::IKControl,
        "Weight",
        "How much of the solved pose is used, from 0 (the plain animation) to 1. A change fades in over SmoothTime.",
    ),
    (
        ClassName::IKControl,
        "SmoothTime",
        "Seconds a change in Weight or Enabled takes, and about how long the IK trails its Target. 0 follows at once.",
    ),
    (
        ClassName::IKControl,
        "MaxAngle",
        "LookAt only: the most degrees the EndEffector turns from the way the character faces.",
    ),
    (
        ClassName::IKControl,
        "Forward",
        "LookAt only: the way the EndEffector faces in the MeshPart's own axes, such as `Vector3.new(0, 0, 1)`. (0, 0, 0) works it out from the way the skeleton's toes point, or else -Z.",
    ),
    (
        ClassName::StarterPlayer,
        "CharacterFootPlacement",
        "If true, each player's character spawns with its controller's FootPlacement on. If false, a StarterCharacter prefab keeps its own setting.",
    ),
    (
        ClassName::StarterPlayer,
        "CharacterReactions",
        "If true, each player's character spawns reacting to its surroundings: its controller's FootPlacement, LookAround and HandPlacement on and BodyLean at 1, and its face's Reactions at 1 (with a FaceControls added to the MeshPart its Animator is in, at Liveliness 0.7, if it has none). What a StarterCharacter prefab already turned on stays on. New projects start with it on; an older project keeps its characters as they were until it's turned on.",
    ),
    (
        ClassName::StarterPlayer,
        "CharacterFighting",
        "If true, every player can punch with left click (held for a heavy blow) and guard with F, and a knocked-out character falls. Off by default. Each player's character gets a Fighter (with FallWhenKnockedOut on) if it has none, and its controller's FootPlacement is turned on so its feet step as it moves in and out to punch; a Fighter a StarterCharacter prefab already has is left as it is.",
    ),
    (ClassName::WeldConstraint, "BreakForce", BREAK_FORCE_DOC),
    (ClassName::WeldConstraint, "BreakTorque", BREAK_TORQUE_DOC),
    (ClassName::HingeConstraint, "BreakForce", BREAK_FORCE_DOC),
    (ClassName::HingeConstraint, "BreakTorque", BREAK_TORQUE_DOC),
    (
        ClassName::BallSocketConstraint,
        "BreakForce",
        BREAK_FORCE_DOC,
    ),
    (
        ClassName::BallSocketConstraint,
        "BreakTorque",
        BREAK_TORQUE_DOC,
    ),
    (
        ClassName::PrismaticConstraint,
        "BreakForce",
        BREAK_FORCE_DOC,
    ),
    (
        ClassName::PrismaticConstraint,
        "BreakTorque",
        BREAK_TORQUE_DOC,
    ),
    (
        ClassName::CylindricalConstraint,
        "BreakForce",
        BREAK_FORCE_DOC,
    ),
    (
        ClassName::CylindricalConstraint,
        "BreakTorque",
        BREAK_TORQUE_DOC,
    ),
    (ClassName::SpringConstraint, "BreakForce", BREAK_FORCE_DOC),
    (ClassName::SpringConstraint, "BreakTorque", BREAK_TORQUE_DOC),
    (ClassName::RopeConstraint, "BreakForce", BREAK_FORCE_DOC),
    (ClassName::RopeConstraint, "BreakTorque", BREAK_TORQUE_DOC),
    (ClassName::RodConstraint, "BreakForce", BREAK_FORCE_DOC),
    (ClassName::RodConstraint, "BreakTorque", BREAK_TORQUE_DOC),
    (
        ClassName::Fracture,
        "Pieces",
        "How many pieces Generate (in its Properties) cuts the part into.",
    ),
    (
        ClassName::Fracture,
        "Seed",
        "The same Seed always makes the same pieces; change it for a different break.",
    ),
    (
        ClassName::Fracture,
        "Pattern",
        "`Enum.FracturePattern.Uniform` makes pieces of about one size; `Impact` makes more, smaller pieces toward the part's middle, as where something struck it.",
    ),
    (
        ClassName::Fracture,
        "InteriorMaterial",
        "What the faces the cuts make inside the part look like, in the part's color.",
    ),
    (
        ClassName::Fracture,
        "Threshold",
        "How fast, in units a second, something must hit the part (the two closing at the point they touch) to shatter it. 0 or less: only `Shatter` breaks it.",
    ),
    (
        ClassName::Fracture,
        "DebrisLifetime",
        "Seconds the pieces last once the part shatters. They fade out over the last second and are destroyed. 0 keeps them.",
    ),
    (
        ClassName::Fracture,
        "DamageMode",
        "`Enum.FractureDamageMode.Shatter`: one hit past Threshold (or `Shatter`) breaks the whole part. `Progressive`: hits past Threshold, and `Damage`, damage the pieces near them; a piece breaks off past Strength, and two pieces part where their damage together passes ConnectionStrength times the face they share. A part that's anchored stands on the pieces resting on something (Generate finds them); what no longer reaches one falls as one welded piece. Needs the `.fracture.json` Generate writes beside the pieces.",
    ),
    (
        ClassName::Fracture,
        "Strength",
        "In Progressive DamageMode, the damage a piece takes before it breaks off. A hit's damage is its force: its speed times the mass it brings (the reduced mass of the two), for a piece right where it hits, less farther away.",
    ),
    (
        ClassName::Fracture,
        "ConnectionStrength",
        "In Progressive DamageMode, the damage two neighboring pieces take between them, per unit of the face they share, before they part. Lower it for cracks that run, raise it for a wall that only loses pieces.",
    ),
    (
        ClassName::Fracture,
        "MaxReleasesPerStep",
        "In Progressive DamageMode, the most anchored pieces let go in one physics step (60 a second); the rest stay up a step or more longer. The first group in a step goes however big it is.",
    ),
    (
        ClassName::Fracture,
        "MaxActivePieces",
        "In Progressive DamageMode, the most pieces broken off that may be about at once; past it the oldest go early. 0: no limit.",
    ),
    (
        ClassName::Fracture,
        "LoadStrength",
        "How much load each unit of the faces between its pieces carries before they part: what rests on it, the wheels of cars and characters on it, and its own weight across a span. The load flows to the supports, so a plank snaps under a heavy crate, a bridge under a truck, and what is left above a hole in a wall falls. Faces pressed together hold ten times as much as ones pulled or bent. A Shatter part shatters where it gives; a Progressive one breaks there and drops only what no longer holds. 0: weight never breaks it. Needs the `.fracture.json` Generate writes.",
    ),
    (
        ClassName::Fracture,
        "Variation",
        "0 to 1: how much each connection's strength (for ConnectionStrength and LoadStrength) varies at random, from Seed, so the part never breaks the same tidy way. Attachments in the Fracture are weak spots: connections near one hold as little as a fifth of their strength, and Generate cuts more, smaller pieces there.",
    ),
    (
        ClassName::Fracture,
        "PiecesId",
        "The pieces' file, which Generate writes: `<name>.fracture.glb` next to the MeshPart's model, or in `assets/models` for a Part. Empty until it's generated; the part can't shatter until then.",
    ),
    (
        ClassName::Health,
        "MaxHealth",
        "The most Health it can have. Heal and regeneration stop here, and lowering it lowers a Health above it.",
    ),
    (
        ClassName::Health,
        "Health",
        "How much is left, 0 to MaxHealth. Setting it fires HealthChanged (and Died, if it reaches 0). At 0 the Model is dead: damage and Heal do nothing, and it doesn't regenerate, until a script sets Health again.",
    ),
    (
        ClassName::Health,
        "RegenRate",
        "Health a second won back once RegenDelay seconds pass without damage, up to MaxHealth. 0 never regenerates.",
    ),
    (
        ClassName::Health,
        "RegenDelay",
        "Seconds without damage before it starts regenerating. Any damage, from TakeDamage, a DamageZone or a fall, starts the wait again.",
    ),
    (
        ClassName::Health,
        "Invulnerable",
        "If true, TakeDamage, DamageZones and falls do nothing to it. Heal still heals.",
    ),
    (
        ClassName::Health,
        "FallDamage",
        "If true, the character controller in its Model loses health when it lands faster than FallDamageThreshold: FallDamageScale for each unit a second over it. Off by default.",
    ),
    (
        ClassName::Health,
        "FallDamageThreshold",
        "Units a second a character can land at without damage. At the default Gravity, 60 is a fall of about 9 units; a jump lands at about 53.",
    ),
    (
        ClassName::Health,
        "FallDamageScale",
        "Health lost for each unit a second a landing is over FallDamageThreshold.",
    ),
    (
        ClassName::Health,
        "DisplayName",
        "The name a game shows over the character. Empty is the Model's Name. An Avatar's DisplayName is this.",
    ),
    (
        ClassName::Health,
        "HealthDisplayDistance",
        "How far away, in units, a game shows the character's health over it; 0 never. An Avatar's HealthDisplayDistance is this.",
    ),
    (
        ClassName::ProximityPrompt,
        "ActionText",
        "What it does, such as \"Open\", shown in the prompt before ObjectText.",
    ),
    (
        ClassName::ProximityPrompt,
        "ObjectText",
        "What it does it to, such as \"Door\": the prompt shows \"Open · Door\". Empty shows ActionText alone.",
    ),
    (
        ClassName::ProximityPrompt,
        "Action",
        "The input map action that uses it: Interact (E, or X on a controller) by default. The prompt shows the key, or the controller button once a controller was used last, with the player's rebinds.",
    ),
    (
        ClassName::ProximityPrompt,
        "HoldDuration",
        "Seconds the action is held before Triggered fires; the prompt's ring fills meanwhile. 0 triggers on the press.",
    ),
    (
        ClassName::ProximityPrompt,
        "MaxActivationDistance",
        "Units from the middle of the player character (or the camera, with no character) it shows within.",
    ),
    (
        ClassName::ProximityPrompt,
        "RequiresLineOfSight",
        "If true, it doesn't show while a part that can be hit by queries is between it and the character. Its own part and the character don't count.",
    ),
    (
        ClassName::ProximityPrompt,
        "Enabled",
        "If false, it never shows, and one showing hides.",
    ),
    (
        ClassName::ProximityPrompt,
        "Exclusivity",
        "`Enum.ProximityPromptExclusivity`: OnePerButton shows the nearest prompt for each action, OneGlobally the nearest of all, and AlwaysShow shows this one whenever it's in reach.",
    ),
    (
        ClassName::ProximityPrompt,
        "Dialogue",
        "A dialogue file (`assets/dialogue/Farmer.dialogue.json`) it starts when triggered, with no script, said by the Model it's in. Empty starts none.",
    ),
    (
        ClassName::ProximityPrompt,
        "PromptStyle",
        "The PromptStyle it's drawn with. None (the default) uses the first PromptStyle in the game, or the standard look when there's none.",
    ),
    (
        ClassName::PromptStyle,
        "Size",
        "How big the whole prompt is, its text, key and box together: 1 is the standard size, 0.5 half and 2 twice (from 0.25 to 4). Players' text size setting scales it too.",
    ),
    (
        ClassName::PromptStyle,
        "Placement",
        "`Enum.PromptPlacement`: OnObject (the default) shows each prompt over its part; BelowCenter shows it just under the middle of the screen, where the crosshair is; Bottom near the bottom of the screen. Prompts placed on the screen stack when more than one shows.",
    ),
    (
        ClassName::PromptStyle,
        "Offset",
        "Pixels the prompt is moved from where Placement puts it: X to the right, Y down (scaled by Size). Move it off a door's middle so it doesn't cover the view.",
    ),
    (
        ClassName::PromptStyle,
        "ShowBackground",
        "If true (the default), a rounded box is drawn behind the key and text. Off shows the key and text on their own.",
    ),
    (
        ClassName::PromptStyle,
        "BackgroundColor",
        "The colour of the box behind the prompt.",
    ),
    (
        ClassName::PromptStyle,
        "BackgroundTransparency",
        "How see-through the box is: 0 solid, 1 invisible.",
    ),
    (
        ClassName::PromptStyle,
        "CornerRadius",
        "Pixels the box's corners are rounded by, at Size 1.",
    ),
    (
        ClassName::PromptStyle,
        "ShowObjectText",
        "If true (the default), the prompt says its ObjectText after its ActionText (\"Open · Door\"); off, only the ActionText (\"Open\").",
    ),
    (
        ClassName::PromptStyle,
        "TextColor",
        "The colour of the prompt's text.",
    ),
    (
        ClassName::PromptStyle,
        "KeyColor",
        "The colour of the round cap the key or button is shown in.",
    ),
    (
        ClassName::PromptStyle,
        "KeyTextColor",
        "The colour of the key's letter on its cap.",
    ),
    (
        ClassName::PromptStyle,
        "RingColor",
        "The colour of the ring round the key that fills while it's held (for a prompt with a HoldDuration).",
    ),
    (
        ClassName::ClickDetector,
        "MaxActivationDistance",
        "Units from the middle of the player character (or the camera, with no character) to the point clicked. Farther clicks, and pointing from farther, do nothing.",
    ),
    (
        ClassName::ClickDetector,
        "CursorIcon",
        "The cursor over the part, as a CSS cursor name such as \"pointer\", \"crosshair\" or \"grab\". Empty is the pointing hand.",
    ),
    (
        ClassName::Fighter,
        "Enabled",
        "Off, it doesn't attack, block or react, and its character moves as it would without it.",
    ),
    (
        ClassName::Fighter,
        "Moveset",
        "The attacks it plays. Unarmed: a jab, a cross and a hook that chain into each other (holding Primary through the jab finishes with the hook), and a shoulder charge from rest that knocks down. Sword (with a Tool in the right hand): three slashes and a heavy combo. Each plays its Animator state from the character's state machine, such as BoxingJab. With bare hands and AutoTarget on, the character stands in a fighting stance (FightStance) between blows, and holds Guard while the guard is up.",
    ),
    (
        ClassName::Fighter,
        "ControlledBy",
        "Who fights with it. Player (the default): the player whose character it's in, with their keys: Primary attacks (hold it for a heavy attack) and Block (F, or the left trigger) holds the guard up. Computer: the game itself, as an enemy, with no script: it walks up to the nearest player's fighter (or, with none, the nearest other fighter), circles just out of a jab's reach, steps in to throw a jab, a combo or a heavy blow, and sometimes raises its guard as the other swings, as its Skill says. It runs on the server in a multiplayer game. A character whose Fighter is the computer's never becomes a player's character, even placed in the World before Play. Nothing: only scripts make it fight (Attack, HeavyAttack, Block).",
    ),
    (
        ClassName::Fighter,
        "Skill",
        "How well the computer fights with it (ControlledBy Computer), from 0 (easy) to 1 (hard): harder, it waits less between attacks, closes in faster, combos and throws heavy blows more often and guards more. 0.5 is the combat sample's opponent.",
    ),
    (
        ClassName::Fighter,
        "PlayerControlled",
        "The older switch for ControlledBy, kept for games made before it: off, a Fighter ControlledBy Player is left to scripts, as Nothing is. New games set ControlledBy instead.",
    ),
    (
        ClassName::Fighter,
        "DamageScale",
        "Times every blow's damage: 2 hits twice as hard. The damage goes through the struck character's Health.",
    ),
    (
        ClassName::Fighter,
        "AutoTarget",
        "On, each attack turns to the nearest opponent ahead within TargetRange and steps in to reach it, so blows land without exact aiming.",
    ),
    (
        ClassName::Fighter,
        "TargetRange",
        "How far it looks for an opponent to turn to, in units (12 is about 4 m).",
    ),
    (
        ClassName::Fighter,
        "FallWhenKnockedOut",
        "If true, its character falls to the floor as a ragdoll when its Health runs out, as an Avatar's RagdollOnDeath makes it, with or without an Avatar. A character with no Avatar that a script has already put down (a ragdoll on, or its controller's Movement \"Dead\") is left alone. False for a Fighter made by Instance.new, so a game that handles its own knockouts plays as before; true for one made by Insert > Fighter or PlayerSetup's CharacterFighting.",
    ),
    (
        ClassName::Fighter,
        "State",
        "Read-only: \"Ready\", \"Attacking\", \"Blocking\" or \"Stunned\" (reeling from a hit, a blocked blow or a parry, or knocked down).",
    ),
    (
        ClassName::Fighter,
        "CurrentAttack",
        "Read-only: the name of the attack playing, such as \"Jab\", or empty.",
    ),
    (
        ClassName::Fighter,
        "Target",
        "Read-only: the character it last turned to, or nil.",
    ),
    (
        ClassName::Mechanism,
        "Motion",
        "Hinge turns the parts around the Pivot's X axis, as a door, lid or valve does; Slide moves them along it, as a drawer or a sliding hatch does.",
    ),
    (
        ClassName::Mechanism,
        "Pivot",
        "The Attachment it turns around or slides along: on the frame it hangs in, or on its own moving part, such as one at a door's hinge edge with its X axis pointing up. nil: a Hinge turns like a door around the left edge (-X side) of its part (a Model's PrimaryPart), upright, and a Slide moves toward the front (LookVector).",
    ),
    (
        ClassName::Mechanism,
        "OpenAmount",
        "How far it goes when open: degrees for a Hinge (negative turns the other way), units for a Slide (negative slides back).",
    ),
    (
        ClassName::Mechanism,
        "OpenTime",
        "Seconds to go all the way open or closed. It eases in and out; 0 jumps there.",
    ),
    (
        ClassName::Mechanism,
        "IsOpen",
        "Whether it's open or opening. Setting it opens or closes it, as Open and Close do but without checking IsLocked. With it on when the game starts, a closed one swings open.",
    ),
    (
        ClassName::Mechanism,
        "IsLocked",
        "On, it stays as it is: its prompt says Locked, Open and Toggle return false, and players who try get Denied. A player holding its KeyItem unlocks it with the prompt.",
    ),
    (
        ClassName::Mechanism,
        "NeedsPower",
        "On, it only moves while IsPowered is on too, such as a shutter on a switch or a lift gate; players who try without power get Denied with \"NoPower\".",
    ),
    (
        ClassName::Mechanism,
        "IsPowered",
        "Whether its power is on, for one that NeedsPower. Turning it off stops it where it is; on again, it carries on.",
    ),
    (
        ClassName::Mechanism,
        "AutoCloseDelay",
        "Seconds after it's fully open before it closes itself, such as a self-closing door. 0 stays open.",
    ),
    (
        ClassName::Mechanism,
        "Interactive",
        "On, players open and close it with its Prompt during Play. Off, only scripts move it.",
    ),
    (
        ClassName::Mechanism,
        "Opens",
        "How an Interactive one opens for players: \"WhenUsed\" (the default) with its Prompt, or \"WhenNear\" by itself as a player's character comes within 8 units of a part it moves, closing a second after the last one leaves. A WhenNear one makes no Prompt; a locked one opens only for a player near it holding its KeyItem.",
    ),
    (
        ClassName::Mechanism,
        "Prompt",
        "The InteractPrompt players use it with. nil: one is made in its part (its Model's PrimaryPart, or first part) when the game starts, saying Open, Close, Locked or Unlock.",
    ),
    (
        ClassName::Mechanism,
        "KeyItem",
        "An item name, such as \"Cellar Key\". While it's locked, a player who holds one (in one of their item containers, or as a Tool of that name) unlocks and opens it with the prompt. Empty: no key unlocks it.",
    ),
    (
        ClassName::Mechanism,
        "Openness",
        "Read-only: how far open it is now, from 0 (closed) to 1 (OpenAmount). The server moves it over OpenTime. Its parts are placed at this much open: 0, closed, unless the editor left it open.",
    ),
    (
        ClassName::MovingPlatform,
        "Enabled",
        "Off: its part stays where it is.",
    ),
    (
        ClassName::MovingPlatform,
        "End",
        "The part marking the other end: the platform's middle goes to where this part's middle is when the game starts, and back. The End is hidden during Play.",
    ),
    (
        ClassName::MovingPlatform,
        "Speed",
        "How fast it moves, in units a second.",
    ),
    (
        ClassName::MovingPlatform,
        "Wait",
        "Seconds it waits at each end before going back.",
    ),
    (
        ClassName::Pickup,
        "Enabled",
        "Off: walking into its part does nothing.",
    ),
    (
        ClassName::Pickup,
        "Stat",
        "The player stat it adds to: a number of that name in the player's leaderstats folder (made when it's missing, so the leaderboard shows it too), such as \"Coins\". Read it with `player.leaderstats.Coins.Value`.",
    ),
    (
        ClassName::Pickup,
        "Amount",
        "How much it adds to the stat of the player who collects it.",
    ),
    (
        ClassName::Pickup,
        "RespawnTime",
        "Seconds after it's collected before it comes back. 0: it stays collected until the game starts over.",
    ),
    (
        ClassName::Pickup,
        "IsCollected",
        "Read-only: true while it's collected (its part is hidden), until it comes back.",
    ),
    (
        ClassName::TitleScreen,
        "Title",
        "The game's name, shown big in the middle (the Screen's Label named Title).",
    ),
    (
        ClassName::TitleScreen,
        "Subtitle",
        "A line under the title (the Label named Subtitle); empty shows none.",
    ),
    (
        ClassName::TitleScreen,
        "ButtonText",
        "The words on its Start button (the Button named Start).",
    ),
    (
        ClassName::TitleScreen,
        "HoldPlayer",
        "On: until the player presses Start, their character can't move and nothing hurts it (the server keeps its Health Invulnerable).",
    ),
    (
        ClassName::TitleScreen,
        "IsShowing",
        "Read-only: whether this device's player still sees it. Call Show or Hide to change it.",
    ),
    (
        ClassName::GameResult,
        "WinWhen",
        "How a player wins: KnockOutEnemies (the first to knock out KnockOuts of the Fighters the computer controls, the enemies), CounterGoal (the player a Counter's goal is reached by), TouchPart (the first whose character touches WinPart) or Never (only a Script's Win).",
    ),
    (
        ClassName::GameResult,
        "KnockOuts",
        "With WinWhen KnockOutEnemies: how many enemies a player has to knock out; 0, all of them (then whoever knocked out the most wins).",
    ),
    (
        ClassName::GameResult,
        "WinPart",
        "With WinWhen TouchPart: the part a player's character touches to win, such as a finish line.",
    ),
    (
        ClassName::GameResult,
        "LoseWhen",
        "How a player loses: HealthRunsOut (their character's Health reaches 0, by a Damage Zone, a fall or a fight) or Never (only a Script's Lose).",
    ),
    (
        ClassName::GameResult,
        "WinText",
        "What the winner sees (the Screen's Label named Result). Everyone else sees who won.",
    ),
    (
        ClassName::GameResult,
        "LoseText",
        "What a player who lost sees.",
    ),
    (
        ClassName::GameResult,
        "PlayAgain",
        "On: the screen has a Play again button (the Button named PlayAgain). Once someone has won or everyone has lost it starts the whole game over; a player who lost while others play on tries again on their own.",
    ),
    (
        ClassName::GameResult,
        "ButtonText",
        "The words on its Play again button.",
    ),
    (
        ClassName::GameResult,
        "Winner",
        "Read-only: the Player who won this round, nil until someone has. The server sets it.",
    ),
    (
        ClassName::GameResult,
        "Round",
        "Read-only: 1 as the game starts, one more each time Play again starts the game over.",
    ),
    (
        ClassName::GameResult,
        "IsShowing",
        "Read-only: whether this device's player sees it (they won, lost, or someone else won).",
    ),
    (
        ClassName::Counter,
        "Stat",
        "The player stat it counts: the Stat of the Pickups it counts, such as \"Coins\".",
    ),
    (
        ClassName::Counter,
        "Label",
        "The word shown before the count, as in \"Coins 3 / 10\".",
    ),
    (
        ClassName::Counter,
        "Goal",
        "What it counts to: AllOfThem, every Pickup of its Stat in the world (they must all be gone at once, so Pickups that come back need a number), or Number, GoalNumber.",
    ),
    (
        ClassName::Counter,
        "GoalNumber",
        "The goal while Goal is Number: the first player whose stat gets there reaches it.",
    ),
    (
        ClassName::Counter,
        "AtGoal",
        "What it does when a player reaches the goal: Nothing, or ShowMessage, which shows Message to that player and \"<name> reached the goal\" to everyone else.",
    ),
    (
        ClassName::Counter,
        "Message",
        "What the player who reached the goal sees, while AtGoal is ShowMessage.",
    ),
    (
        ClassName::Counter,
        "Total",
        "Read-only: the goal now, worked out by the server (the number of Pickups of its Stat with AllOfThem); 0 for none.",
    ),
    (
        ClassName::Counter,
        "ReachedBy",
        "Read-only: the Player who reached the goal first, or nil until someone has. With AllOfThem, whoever collected the most once they're all gone.",
    ),
    (
        ClassName::Tool,
        "Handle",
        "The part held in the hand and touched to pick the Tool up. nil uses its child part named \"Handle\".",
    ),
    (
        ClassName::Tool,
        "Grip",
        "The Attachment in the Handle that's put in the right hand, turned as the hand is. nil uses the Handle's Attachment named \"Grip\", else the Handle's middle.",
    ),
    (
        ClassName::Tool,
        "RequiresHandle",
        "If false, a Tool with no Handle can be carried and equipped (by scripts and the hotbar); it's never picked up by touch.",
    ),
    (
        ClassName::Tool,
        "LagCompensated",
        "If true, the server's `world:Raycast` calls in handlers of a NetworkEvent inside this Tool are lag compensated for the Player who fired it, until the handler first waits (see RaycastParams.CompensateFor).",
    ),
    (
        ClassName::Tool,
        "CanBeDropped",
        "If false, the Drop action and tool:Drop() leave it carried.",
    ),
    (
        ClassName::Tool,
        "ToolTip",
        "Text the hotbar shows over the bar while it's in hand.",
    ),
    (
        ClassName::Tool,
        "TextureId",
        "The image in its hotbar slot, such as \"assets/textures/sword.png\". Empty shows its Name.",
    ),
    (
        ClassName::Tool,
        "Item",
        "The data-table row it is, as \"table:key\" (such as \"weapons:sword\"), for scripts to read with DataService. Save slots keep it. Empty for none.",
    ),
    (
        ClassName::Tool,
        "HoldAnimation",
        "A clip (`*.anim.json`) the holder plays over its own animation while the Tool is in hand, on the bones HoldBones names: the grip, the wrists and the fingers that hold this Tool. It fades in and out over HoldBlendTime. Empty plays none.",
    ),
    (
        ClassName::Tool,
        "HoldBones",
        "The bones HoldAnimation moves: \"Arms\" (both arms from the shoulders to the fingertips), \"UpperBody\" (the spine and everything above it, for a stance) or \"All\".",
    ),
    (
        ClassName::Tool,
        "SupportGrip",
        "The Attachment in the Tool the holder's left hand reaches for (a pistol's support grip, a rifle's handguard), solved after the Tool is in the right hand so the hand is on it as drawn. nil uses an Attachment in the Tool named \"SupportGrip\"; with none, the left hand is left to the animation.",
    ),
    (
        ClassName::Tool,
        "SupportHand",
        "How far the left hand reaches for SupportGrip, 0 to 1; it eases there over HoldBlendTime. Set 0 to take the hand off (to fetch a magazine) and 1 to put it back.",
    ),
    (
        ClassName::Tool,
        "SupportGripTurns",
        "On, the left hand also turns as SupportGrip is turned from the holder's MeshPart (as a Transform IKControl's end does), so the support palm lies over the firing hand where the Tool says. Off (the default), only the wrist is put on SupportGrip and the hand keeps the turn its animation gives it.",
    ),
    (
        ClassName::Tool,
        "HoldBlendTime",
        "Seconds HoldAnimation and the support hand take to ease in and out when the Tool is equipped, put away or SupportHand changes. The fingers take the first 40% of it going in and the last 40% coming out, so they hold the Tool while the arm moves.",
    ),
    (
        ClassName::ItemContainer,
        "Slots",
        "How many records (slots) it holds; a stack of one item is one record. 0: no limit.",
    ),
    (
        ClassName::ItemContainer,
        "MaxWeight",
        "The most its items may weigh together, from each item's Weight column. 0: no limit.",
    ),
    (
        ClassName::ItemContainer,
        "Accepts",
        "The item category it takes, and those under it (\"Weapon\" takes Weapon.Sword), from each item's Category column. Empty: any.",
    ),
    (
        ClassName::ItemContainer,
        "Public",
        "On, every player's device gets its records, as a chest's, and players may move items in and out of it from within 12 studs. Off, only the player it's under (inside their Player or their character) gets them. A container under ServerStorage or ServerScriptService reaches no device.",
    ),
    (
        ClassName::ItemContainer,
        "SaveWithPlayer",
        "On, and directly in a Player (a Backpack, a Bank), its items are kept with the player's data by UserId (as SaveService:SetPlayerData keeps values) and come back when they join again, before any ItemService change to it. A copy from PlayerSetup has them before PlayerAdded fires. Off: they last only as long as the Player.",
    ),
    (
        ClassName::ItemContainer,
        "EquipmentSlots",
        "Comma-separated slot names (\"Head,Chest,MainHand,OffHand\"): it's equipment, holding one item per slot, each an item whose EquipSlot column names that slot. Items go in with ItemService:Equip, which checks their Requires against its holder (the Model it's in, or its Player's character); while there, their Stat.<name> columns add to the holder's stats and an item with a Tool template is in hand. Empty: not equipment.",
    ),
    (
        ClassName::ItemContainer,
        "StartingItems",
        "Its contents when the game starts, comma-separated: \"weapons:sword, potions:heal*3\". Given on the server if it's empty then (what a player kept with SaveWithPlayer comes back first), and to a copy that comes into the Workspace or a Player later, such as a PlayerSetup Backpack or a chest a Script clones. One emptied later isn't filled again. The records are game state; only this text is saved in the project.",
    ),
    (
        ClassName::Inventory,
        "Capacity",
        "How many Tools it holds. A full Inventory leaves a touched Tool on the ground, and Add returns false.",
    ),
    (
        ClassName::Inventory,
        "Equipped",
        "The Tool in hand, or nil. Read-only: change it with Equip and UnequipAll.",
    ),
    (
        ClassName::Inventory,
        "HotbarEnabled",
        "If false, the default hotbar doesn't show and its number keys, wheel and bumpers do nothing, for a game that makes its own. Drop and Primary still work.",
    ),
    (
        ClassName::Humanoid,
        "BreakJointsOnDeath",
        "If true, dying turns off the WeldConstraints and joints in the character (not its Ragdolls') and unanchors its parts, so they fall apart.",
    ),
    (
        ClassName::Humanoid,
        "RagdollOnDeath",
        "If true, dying turns on every Ragdoll in the character.",
    ),
    (
        ClassName::HumanoidDescription,
        "Base",
        "The ID of its base model in the project's character library, such as `axcenity/human`. The methods keep it the same as the `base` in Data; with Data empty, the description is this base model's default character (of the library's default base, `axcenity/human`, when this is empty too).",
    ),
    (
        ClassName::HumanoidDescription,
        "Data",
        "The description: the text of a character file (`*.character.json`), with the base model, parameter values, items worn and material values. Empty is the base model's default character. The methods read and write it, and setting it to a saved character's text loads that character. Changing the Data of the one inside an Avatar changes that character by the next frame.",
    ),
    (
        ClassName::Players,
        "CharacterAutoLoads",
        "If true, each player gets a character as they join (unless one is already in the World, which becomes theirs) and a new one RespawnTime seconds after their character's Avatar dies. If false, characters come only from `LoadCharacter`.",
    ),
    (
        ClassName::Players,
        "RespawnTime",
        "Seconds between a character's Avatar dying and its player getting a new character, while CharacterAutoLoads is on.",
    ),
    (
        ClassName::Players,
        "FallOutHeight",
        "The world height a character falls out of the world below: once every part of a Model with a Health is lower than this (or lower than 100 under the bottom of the lowest Terrain, if that's further down), its Health goes to 0, so a player's character respawns on a SpawnPoint after RespawnTime. -500 by default.",
    ),
    (
        ClassName::Players,
        "LeaderboardEnabled",
        "If false, the default leaderboard isn't drawn, for a game that makes its own. It shows each Player's `scoreboard` Folder of Value objects (a `leaderstats` Folder, its old name, works too), top right, and Tab shows and hides it.",
    ),
    (
        ClassName::Script,
        "SourceFile",
        "For a script inside an object: the project file its code is in, such as `objects/Door/Open.server.lua`, which every copy shares. Empty for a script in the `scripts` folder. Changing it while the game runs doesn't change the code that runs.",
    ),
    (
        ClassName::LocalScript,
        "SourceFile",
        "For a script inside an object: the project file its code is in, such as `objects/Door/Open.client.lua`, which every copy shares. Empty for a script in the `scripts` folder. Changing it while the game runs doesn't change the code that runs.",
    ),
    (
        ClassName::Script,
        "Enabled",
        "False stops the script as Destroy would (its handlers disconnected, its waits dropped) after the code running now; true starts it again from the top. A script disabled before the game starts waits until it's enabled. A Script in the `scripts` folder is made again from its file each load, so only a script inside an object keeps Enabled false in the world file.",
    ),
    (
        ClassName::LocalScript,
        "Enabled",
        "False stops the script as Destroy would (its handlers disconnected, its waits dropped) after the code running now; true starts it again from the top. A script disabled before the game starts waits until it's enabled. A LocalScript in the `scripts` folder is made again from its file each load, so only a script inside an object keeps Enabled false in the world file.",
    ),
    (
        ClassName::ModuleScript,
        "SourceFile",
        "For a script inside an object: the project file its code is in, such as `objects/Door/Open.module.lua`, which every copy shares. Empty for a script in the `scripts` folder. Changing it while the game runs doesn't change the code that runs.",
    ),
    (
        ClassName::VariantSet,
        "ActiveVariant",
        "The Name of the set's active Variant, \"\" for none. Read-only for scripts: set:Activate(name) switches it.",
    ),
    (
        ClassName::Variant,
        "ShowLayers",
        "Data layers this Variant switches on while it's active, their names split by commas. In the editor it sets each one's ActiveOnStart.",
    ),
    (
        ClassName::Variant,
        "HideLayers",
        "Data layers this Variant switches off while it's active, their names split by commas.",
    ),
    (
        ClassName::VariantOverride,
        "Target",
        "The Instance whose property this override sets.",
    ),
    (
        ClassName::VariantOverride,
        "Property",
        "The name of the property it sets, such as \"Color\" or \"Material\".",
    ),
    (
        ClassName::Annotation,
        "Position",
        "Where the pin is, in the world, wherever the Annotation sits in the tree.",
    ),
    (
        ClassName::Annotation,
        "Orientation",
        "The pin's turn, for the editor's Move handles; it doesn't change how the pin looks.",
    ),
    (
        ClassName::Annotation,
        "Adornee",
        "What the note is about, if anything: selecting the pin's object in the editor shows it.",
    ),
    (
        ClassName::Annotation,
        "Label",
        "A short title drawn beside the pin in the Scene View.",
    ),
    (ClassName::Annotation, "Text", "The note itself."),
    (
        ClassName::Annotation,
        "Status",
        "Where the review stands: Open, InProgress or Resolved. A resolved pin is drawn faded.",
    ),
    (ClassName::Annotation, "Color", "The pin's color."),
    (
        ClassName::Annotation,
        "Metadata",
        "Free text for tools and scripts, usually JSON, kept with the pin.",
    ),
    (ClassName::Annotation, "Author", "Who made the pin."),
    (
        ClassName::Annotation,
        "Created",
        "When the pin was made, as YYYY-MM-DDTHH:MM:SSZ in UTC.",
    ),
    (
        ClassName::Dimension,
        "Start",
        "Where the measured line starts, in the world.",
    ),
    (
        ClassName::Dimension,
        "End",
        "Where the measured line ends, in the world.",
    ),
    (
        ClassName::Dimension,
        "Offset",
        "How far the drawn line stands off the points it measures, in the world, so it doesn't sit on the surface.",
    ),
    (
        ClassName::Dimension,
        "Text",
        "Drawn in place of the length when set.",
    ),
    (
        ClassName::Dimension,
        "Color",
        "The line's and label's color.",
    ),
    (
        ClassName::DataLayer,
        "Color",
        "The color the editor's Layers panel marks the layer with (roadmap R16).",
    ),
    (
        ClassName::DataLayer,
        "ActiveOnStart",
        "If false, a game starts with the layer's Instances set aside, until a script makes it active (roadmap R16.4). The editor shows every layer whatever this is; hiding one there is the Layers panel's eye.",
    ),
    (
        ClassName::DataLayer,
        "Active",
        "Whether the layer is on in the running game (roadmap R16.4): a game starts it at ActiveOnStart. Read-only: DataLayerService:SetLayerActive switches it, and every device sees the change.",
    ),
    (
        ClassName::TextChatService,
        "ChatEnabled",
        "If false, the default chat window isn't drawn and `/` doesn't open it, for a game with its own chat or none. Scripts can still send and hear messages.",
    ),
    (
        ClassName::Players,
        "MaxPlayers",
        "How many players a hosted game takes, the host's own player among them. A player who joins a full game is refused, and their `NetworkService.ConnectionFailed` says the game is full.",
    ),
    (
        ClassName::Players,
        "CharacterAuthority",
        "Who moves players' characters in a hosted game. \"Client\" (the default): each device moves its own player's character at once and the server checks it. \"Server\": the server moves them from the keys players' devices send, and each device predicts its own character and is corrected when the server disagrees, so a modified client can't move it where the game wouldn't.",
    ),
    (
        ClassName::StarterPlayer,
        "StarterCharacter",
        "The prefab (`assets/prefabs/*.prefab.json`) each player's character is a copy of. Empty uses the character Insert > Character makes: six welded parts with an Avatar, a ThirdPersonController, a Health, an Inventory and an Animator.",
    ),
    (
        ClassName::Player,
        "Character",
        "The character Model the player plays as, or nil. Set by spawning and `LoadCharacter`; a character placed in the World before Play becomes the player's.",
    ),
    (
        ClassName::Player,
        "Team",
        "The Team the player is on, or nil. Setting it also sets Neutral (false on a team, true on nil). Players join the AutoAssignable Team with the fewest players.",
    ),
    (
        ClassName::Player,
        "Neutral",
        "If true, the player is on no team, and spawns only on Neutral SpawnPoints.",
    ),
    (
        ClassName::Player,
        "UserId",
        "Who plays: a number that stays the same each time they play on one install of Axcenity, so a server can recognize them when they join again. Read-only.",
    ),
    (
        ClassName::Player,
        "DisplayName",
        "The name the player joined with. `Name` is the same, but numbered when someone in the game already has it (`Player2`). Read-only.",
    ),
    (
        ClassName::Team,
        "TeamColor",
        "The team's color: its players spawn on SpawnPoints of this TeamColor.",
    ),
    (
        ClassName::Team,
        "AutoAssignable",
        "If true, players joining are put on this team, or on the AutoAssignable team with the fewest players when there are several.",
    ),
    (
        ClassName::Team,
        "Faction",
        "The faction its players' characters are in (a row of the `factions` data table), unless a character's own `Faction` attribute says another. Empty: none. FactionService reads it.",
    ),
    (
        ClassName::SpawnLocation,
        "Enabled",
        "If false, nobody spawns here.",
    ),
    (
        ClassName::SpawnLocation,
        "Neutral",
        "If true, any player can spawn here: neutral players, and players whose team has no enabled SpawnPoint of its own. If false, only players on the Team of its TeamColor.",
    ),
    (
        ClassName::SpawnLocation,
        "TeamColor",
        "While Neutral is off, the players of the Team with this TeamColor spawn here.",
    ),
    (
        ClassName::SpawnLocation,
        "Duration",
        "Seconds a ForceField keeps a character spawned here from losing Health. 0 gives none.",
    ),
    (
        ClassName::DamageZone,
        "DamagePerSecond",
        "Health a second taken from every Health whose Model has a part inside the zone (once each, however many of its parts are in). The damage's source is the zone. 0 or less does nothing.",
    ),
    (
        ClassName::FirstPersonController,
        "EyeHeight",
        "How far above the character's feet its eyes are, in units. The camera sits there during Play.",
    ),
    (
        ClassName::FirstPersonController,
        "BodyCamera",
        "0 to 1: how much the first-person camera moves as one worn on the body does, a bodycam: it dips with each step and sways with each stride (more the faster the character goes), leans into strafes and turns, trails a fast turn a little, dips on landing (more after a longer fall) and breathes while standing. 0 (the default) holds it still; where the character goes and aims doesn't change. The player's UserGameSettings.CameraMotion (the game menu's Camera motion) scales it. New projects' default character starts at 0.5.",
    ),
    (
        ClassName::ThirdPersonController,
        "BodyCamera",
        "0 to 1: how much the camera, zoomed all the way in to the eyes, moves as one worn on the body does, a bodycam: it dips with each step and sways with each stride (more the faster the character goes), leans into strafes and turns, trails a fast turn a little, dips on landing (more after a longer fall) and breathes while standing. 0 (the default) holds it still; where the character goes and aims doesn't change. The player's UserGameSettings.CameraMotion (the game menu's Camera motion) scales it. New projects' default character starts at 0.5.",
    ),
    (
        ClassName::NavigationAgent,
        "Destination",
        "Where the agent walks to, along the navigation mesh, during Play. Setting a new one finds a new path. A point off the mesh, or with no walkable route to it, leaves the agent where it is: Status becomes \"Unreachable\" and Output says why. The editor starts it where the agent stands. Set it from a script or the \"walk to\" block.",
    ),
    (
        ClassName::NavigationAgent,
        "WalkSpeed",
        "How fast the agent walks its path, in units a second. It steers round anything that moves into its path, and rejoins the path past it.",
    ),
    (
        ClassName::NavigationAgent,
        "Velocity",
        "Units a second. Not zero, the agent moves straight that way along the ground, with no path, and stops at the edge of walkable ground. Destination follows it, so setting Velocity back to zero leaves it where it is. Y is ignored. Set it from a script or the \"set velocity\" block.",
    ),
    (
        ClassName::NavigationAgent,
        "Status",
        "\"Moving\" while it walks a path or moves at Velocity, \"Reached\" at its Destination, \"Unreachable\" when no path leads to its Destination, \"Blocked\" when something in the way of its path has no way round (it stops, Output says so, and it carries on once the way clears), and \"Idle\" after Velocity stopped it. Set by the game during Play; read it from a script or the property block.",
    ),
    (
        ClassName::NavigationAgent,
        "SightRange",
        "How far the agent sees the player character, in units, from its eyes near the top of its body. Parts that collide block its sight. 0 sees nothing.",
    ),
    (
        ClassName::NavigationAgent,
        "SightAngle",
        "How wide the agent sees, in degrees across, centered on the way it faces: the way it last moved, or its body's front before it has moved. 360 sees all round; 0 sees nothing.",
    ),
    (
        ClassName::NavigationAgent,
        "HearingRange",
        "How far the agent hears the player character, in units, through walls. It hears a Sound playing anywhere inside the player character's model. 0 hears nothing.",
    ),
    (
        ClassName::NavigationAgent,
        "SeesPlayer",
        "True while the agent sees any player's character (every Player's, or with no Players the one whose controller owns the camera). Set by the game during Play; PlayerSensed fires for each character it starts seeing.",
    ),
    (
        ClassName::NavigationAgent,
        "HearsPlayer",
        "True while the agent hears a Sound playing in any player's character. Set by the game during Play; PlayerSensed fires for each character it starts hearing.",
    ),
    (
        ClassName::NavigationAgent,
        "BehaviorTree",
        "The behavior tree the agent runs during Play: a .behaviortree.json file in the project, made in the Behavior Tree tab. Every frame, before the agent walks, the tree decides where it goes (it can test SeesPlayer and HearsPlayer, set Destination, chase the player character and wait), so it may overwrite a Destination a script set. Empty runs none, and scripts set Destination themselves. A file that isn't a behavior tree, or has problems, runs nothing and Output says why once.",
    ),
    (
        ClassName::NavigationAgent,
        "PatrolSpline",
        "A Spline whose points the agent walks to in order during Play, with no script: round again from the last to the first on a Closed spline, back and forth on an open one. It walks the navigation mesh between points, so it goes round walls; a point it can't reach is skipped. nil patrols nothing. `agent:Patrol(spline)` sets it.",
    ),
    (
        ClassName::Spline,
        "Closed",
        "If true, the curve goes on from the last SplinePoint back to the first, as a loop.",
    ),
    (
        ClassName::SplinePoint,
        "Position",
        "Where the curve passes, in the world. Its place among the Spline's children is its place along the curve.",
    ),
    (
        ClassName::SplinePoint,
        "TangentMode",
        "How the curve bends here: `Enum.SplineTangentMode.Auto` (the default) passes through smoothly, from where its neighbors are; `Linear` heads straight for its neighbors (two Linear points are joined by a straight line); `Free` uses InTangent and OutTangent.",
    ),
    (
        ClassName::SplinePoint,
        "InTangent",
        "With TangentMode Free: from the point to the handle the curve arrives along, in units.",
    ),
    (
        ClassName::SplinePoint,
        "OutTangent",
        "With TangentMode Free: from the point to the handle the curve leaves along, in units. Longer handles bend the curve further their way.",
    ),
    (
        ClassName::SplinePoint,
        "Elevation",
        "For a road (a TerrainPath) on the Spline, what holds it up from this point to the next: `Enum.RoadElevation.Ground` (the default) follows the ground with FollowGround; `Embankment`, `Bridge` and `Tunnel` are at the points' own heights, and a stretch from a Ground point eases up to them as a ramp; `Automatic` (what the Draw Road tool sets) is picked from the point's height over the ground or a block's top: on the ground within about 1 unit of it, a `Bridge` above it, a `Tunnel` below it. Apply fills an embankment up to the road with sloped sides, and leaves the ground alone under a bridge or over a tunnel. A road off the ground only joins roads at about its height.",
    ),
    (
        ClassName::SplinePoint,
        "Straight",
        "When true, the curve runs in a straight line from this point to the next, and the stretches either side leave that line along it, so a road's straight and its curves meet smoothly. False (the default) bends through the point as its TangentMode says.",
    ),
    (
        ClassName::SplinePoint,
        "Smoothing",
        "With TangentMode Auto: how far the curve rounds out on both sides of the point, its handles this many times as long as usual, from 0.25 to 3. 1 (the default) is the usual smooth curve. Dragging a road's point in the editor raises it where the bend would otherwise be too tight for the road.",
    ),
    (
        ClassName::Ability,
        "Cooldown",
        "Seconds after it activates before it can activate again.",
    ),
    (
        ClassName::Ability,
        "CostAttribute",
        "The number attribute activating spends, such as `\"Mana\"`, of its holder: the Model or Player it's in, or that Player's character or that character's Player. Empty costs nothing.",
    ),
    (
        ClassName::Ability,
        "CostAmount",
        "How much of CostAttribute activating spends. It can't activate while its holder has less.",
    ),
    (
        ClassName::Ability,
        "ActivationKey",
        "The input map action, such as `\"Ability1\"`, that activates it for the player whose character or Player holds it. The ability bar shows it. Empty: only scripts activate it.",
    ),
    (
        ClassName::Ability,
        "BlockedByTags",
        "Tags, separated by commas, such as `\"Stunned, Silenced\"`: while its holder has any of them, it can't activate.",
    ),
    (
        ClassName::Ability,
        "Requires",
        "A condition its holder must meet to activate, as JSON, such as `{\"attribute\": \"Level\", \"atLeast\": 5}` (see GameplayService:Check). It's checked on the character, else the parent. Empty: none.",
    ),
    (
        ClassName::Ability,
        "GrantsTags",
        "Tags, separated by commas, its holder's character has while it's active (for its Duration).",
    ),
    (
        ClassName::Ability,
        "Duration",
        "Seconds it stays active after activating, giving its GrantsTags, before Ended fires. 0 ends at once.",
    ),
    (
        ClassName::Ability,
        "Icon",
        "The picture the ability bar shows for it, such as `\"assets/textures/fireball.png\"`. Empty shows its Name.",
    ),
    (
        ClassName::Ability,
        "CooldownLeft",
        "Read-only: seconds until it can activate again. 0 when it's ready.",
    ),
    (
        ClassName::Ability,
        "Active",
        "Read-only: true from activating until Ended, for an Ability with a Duration.",
    ),
    (
        ClassName::Effect,
        "Attribute",
        "What it changes on the Model it's in: a property of its Health (`Health`, `MaxHealth`, `RegenRate`), of its character controller, as the Avatar's (`WalkSpeed`, `JumpHeight`), or else the Model's number attribute of this name.",
    ),
    (
        ClassName::Effect,
        "Operation",
        "`Enum.EffectOperation.Add` adds Amount (a negative Amount on Health is damage); `Multiply` multiplies by it; `Override` sets the value to Amount, whatever else changes it. Each stack of Add or Multiply does it again.",
    ),
    (
        ClassName::Effect,
        "Amount",
        "How much it adds, or what it multiplies by.",
    ),
    (
        ClassName::Effect,
        "Duration",
        "Seconds it lasts. 0 is instant: it changes once and is gone. Below 0 it lasts until it's removed.",
    ),
    (
        ClassName::Effect,
        "Period",
        "With a Duration: above 0, it changes again every Period seconds, for good (poison, a heal over time). 0 changes once for as long as it lasts, and removing it undoes that.",
    ),
    (
        ClassName::Effect,
        "MaxStacks",
        "How many times applying it to a Model that has it already adds to it. Applying it again also starts its Duration over. With StackPolicy Independent, how many copies it may have.",
    ),
    (
        ClassName::Effect,
        "StackPolicy",
        "What applying it again to a Model that has it does: `Enum.EffectStackPolicy.Refresh` adds a stack and starts the Duration over; `Extend` adds its Duration to the time left; `Independent` puts another copy with its own time (up to MaxStacks copies; past that, the oldest starts over); `Strongest` puts another copy, but only the copy with the largest Amount changes anything, and the others wait.",
    ),
    (
        ClassName::Effect,
        "Source",
        "Who or what applied it: ApplyEffect's second argument. `model:RemoveEffectsFrom(source)` removes theirs.",
    ),
    (
        ClassName::Effect,
        "GrantsTags",
        "Tags, separated by commas, its Model has while it's active.",
    ),
    (
        ClassName::Effect,
        "Stacks",
        "Read-only: how many times it's applied.",
    ),
    (
        ClassName::Effect,
        "TimeLeft",
        "Read-only: the seconds it has left.",
    ),
    (
        ClassName::SplineFollower,
        "Spline",
        "The Spline it moves its parent along. nil moves nothing.",
    ),
    (
        ClassName::SplineFollower,
        "Speed",
        "Units a second along the curve, the same speed however its points are spaced.",
    ),
    (
        ClassName::SplineFollower,
        "Mode",
        "What it does at the ends: `Enum.SplineFollowMode.Loop` goes on from the start again (round a Closed spline), `PingPong` (the default) turns back at each end, and `Once` stops at the end.",
    ),
    (
        ClassName::SplineFollower,
        "FaceAlong",
        "If true, its parent turns to face the way it goes along the curve, upright, as a train does. If false (the default), it keeps the way it was turned.",
    ),
    (
        ClassName::SplineFollower,
        "Enabled",
        "If false, it stops where it is; true carries on from there.",
    ),
    (
        ClassName::SplineFollower,
        "LaneOffset",
        "Units to the right of the curve (seen the way it's going) its parent rides, so cars keep to a lane of a road drawn down its middle and turn round into the other lane when they PingPong back. 0, on the curve, by default; negative is to the left.",
    ),
    (
        ClassName::NegateOperation,
        "MeshId",
        "For a MeshPart or union that was negated: its model, which the negated part is drawn and cut as in place of its Shape. Empty for a negated Part.",
    ),
    (
        ClassName::Hedge,
        "Look",
        "Which clipped hedge it grows: Privet (the default: small glossy oval leaves), Boxwood (tiny round leaves, for low bed edges) or Yew (flat dark needles, for tall formal hedges).",
    ),
    (
        ClassName::Hedge,
        "Height",
        "How tall it's clipped, in units, up from the ground under its spline. 5 (about 1.75 m) by default.",
    ),
    (
        ClassName::Hedge,
        "Width",
        "How wide it's clipped, in units, across its spline. 2.5 (about 0.9 m) by default.",
    ),
    (
        ClassName::Hedge,
        "Seed",
        "The same seed grows the same leaves; another seed, other leaves on the same shape.",
    ),
    (
        ClassName::Hedge,
        "Growth",
        "How long since it was clipped, from 0 (just now: flat and tight) to 1 (a season's growth: lumpy, with shoots standing out). 0.3 by default.",
    ),
    (
        ClassName::Hedge,
        "Round",
        "How round the top's long edges are, from 0 (sharp) to 1 (a half-round top). 0.12 by default: a few centimetres.",
    ),
    (
        ClassName::Hedge,
        "CanCollide",
        "If true (the default), its pieces block characters and loose parts.",
    ),
    (
        ClassName::Hedge,
        "CastShadow",
        "If true (the default), its pieces cast shadows.",
    ),
    (
        ClassName::SplineMesh,
        "MeshId",
        "The model bent along the Spline it's in, such as \"assets/models/road.glb\": a straight piece whose length runs along its Z. Empty makes nothing.",
    ),
    (
        ClassName::SplineMesh,
        "MaterialVariant",
        "A material file its pieces are drawn with in place of the model's materials. Empty for the model's own.",
    ),
    (
        ClassName::SplineMesh,
        "Size",
        "One piece in units: its width (X), height (Y, up from the curve) and length (Z, along it). A whole number of pieces fills the curve, each stretched a little to fit. (8, 1, 8) by default.",
    ),
    (
        ClassName::SplineMesh,
        "CanCollide",
        "If true (the default), its pieces collide as their bent shapes, so cars drive and characters walk on a road.",
    ),
    (
        ClassName::SplineMesh,
        "CastShadow",
        "If true (the default), its pieces cast shadows.",
    ),
    (
        ClassName::SplineScatter,
        "RemovedSpots",
        "Where the models taken away by hand grew, across the ground (X,Z), separated by spaces, such as \"12,3 7.5,-1\": in the editor, select one of its models in the Scene View and press Delete. When the layout is made again, the spot nearest each place within half the spacing stays empty, so it stays where it was taken away when the line gets longer or its spacing changes. Empty by default.",
    ),
    (
        ClassName::SplineScatter,
        "MovedSpots",
        "The models moved by hand, separated by `;`, each as where it grew and where it was put across the ground, its turn in degrees, its scale and its model file, such as \"5,1>7,3 45 1 assets/models/tree.glb\": in the editor, drag one of its models in the Scene View. When the layout is made again, the spot nearest where it grew within half the spacing is left out and it stands where it was put. Empty by default.",
    ),
    (
        ClassName::SplineScatter,
        "Models",
        "The model files it places, separated by `;`, such as \"assets/models/tree.glb; assets/models/rock.glb\". Each spot picks one. In the editor, click models in the Assets panel while it's selected to add or take them out.",
    ),
    (
        ClassName::SplineScatter,
        "Seed",
        "Which random layout it makes: the same seed, spline and settings give the same layout every time. 1 by default.",
    ),
    (
        ClassName::SplineScatter,
        "Spacing",
        "Units between models along the curve (at least 0.5). 8 by default.",
    ),
    (
        ClassName::SplineScatter,
        "FillInside",
        "If true, it fills the inside of a Closed spline at Density instead of placing models along the curve. False by default.",
    ),
    (
        ClassName::SplineScatter,
        "Density",
        "Models per 100 square units inside a Closed spline, with FillInside. 1 by default.",
    ),
    (
        ClassName::SplineScatter,
        "RotationRange",
        "Each model is turned round its up by a random number of degrees between X and Y. (0, 360) by default.",
    ),
    (
        ClassName::SplineScatter,
        "ScaleRange",
        "Each model is its own size times a random number between X and Y. (1, 1) by default.",
    ),
    (
        ClassName::SplineScatter,
        "Offset",
        "Each model along the curve is moved up to this many units to one side or the other at random. 0 by default.",
    ),
    (
        ClassName::SplineScatter,
        "AlignToSurface",
        "If true (the default), each model stands out from the surface below it, tilted with the ground; if false, upright.",
    ),
    (
        ClassName::SplineScatter,
        "MaxSlope",
        "Ground steeper than this many degrees gets no model. 35 by default.",
    ),
    (
        ClassName::SplineScatter,
        "CanCollide",
        "If true (the default), the models it places collide.",
    ),
    (
        ClassName::IntValue,
        "Value",
        "The whole number it holds; others are rounded. 0 by default.",
    ),
    (
        ClassName::NumberValue,
        "Value",
        "The number it holds. 0 by default.",
    ),
    (
        ClassName::StringValue,
        "Value",
        "The string it holds. Empty by default.",
    ),
    (
        ClassName::BoolValue,
        "Value",
        "The boolean it holds. False by default.",
    ),
    (
        ClassName::Vector3Value,
        "Value",
        "The Vector3 it holds. Zero by default.",
    ),
    (
        ClassName::Color3Value,
        "Value",
        "The Color it holds. Black by default.",
    ),
    (
        ClassName::CFrameValue,
        "Value",
        "The Transform it holds. At the origin, unturned, by default.",
    ),
    (
        ClassName::ObjectValue,
        "Value",
        "The Instance it points at, or nil (the default).",
    ),
    (
        ClassName::Checkpoint,
        "Position",
        "Where SaveService:RestoreCheckpoint stands the player character: the middle of its feet goes here.",
    ),
    (
        ClassName::Attachment,
        "Position",
        "Where it is, in units from the middle of its part, along the part's own axes.",
    ),
    (
        ClassName::Attachment,
        "Orientation",
        "How it's turned relative to its part, in degrees like a Part's Orientation.",
    ),
    (
        ClassName::WeldConstraint,
        "Part0",
        "One of the two parts it holds together.",
    ),
    (
        ClassName::WeldConstraint,
        "Part1",
        "The other part it holds together.",
    ),
    (
        ClassName::WeldConstraint,
        "Enabled",
        "On (the default), it holds the parts together. Off, they move apart; turned on again, it welds them where they are then.",
    ),
    (
        ClassName::HingeConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::HingeConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::HingeConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::HingeConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::HingeConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::HingeConstraint,
        "LimitsEnabled",
        "On, Attachment1 only turns between LowerAngle and UpperAngle.",
    ),
    (
        ClassName::HingeConstraint,
        "LowerAngle",
        "While LimitsEnabled is on, the farthest it turns one way, in degrees.",
    ),
    (
        ClassName::HingeConstraint,
        "UpperAngle",
        "While LimitsEnabled is on, the farthest it turns the other way, in degrees.",
    ),
    (
        ClassName::HingeConstraint,
        "ActuatorType",
        "What turns it: `Enum.ActuatorType.None` (free, with AngularFriction), `Motor` (spins at AngularVelocity), `Servo` (turns to TargetAngle and holds it) or `Spring` (pulled back toward TargetAngle with AngularStiffness and AngularDamping, like a self-closing door).",
    ),
    (
        ClassName::HingeConstraint,
        "AngularVelocity",
        "With a Motor actuator, how fast it turns Attachment1 around the axis, in radians a second.",
    ),
    (
        ClassName::HingeConstraint,
        "MotorMaxTorque",
        "With a Motor actuator, the most torque it turns with. `math.huge` has no limit.",
    ),
    (
        ClassName::HingeConstraint,
        "TargetAngle",
        "With a Servo actuator, the angle it turns Attachment1 to and holds, in degrees. With a Spring, the angle it rests at.",
    ),
    (
        ClassName::HingeConstraint,
        "AngularSpeed",
        "With a Servo actuator, the fastest it turns toward TargetAngle, in radians a second.",
    ),
    (
        ClassName::HingeConstraint,
        "ServoMaxTorque",
        "With a Servo actuator, the most torque it turns and holds with. Too little, and a heavy load drags it.",
    ),
    (
        ClassName::HingeConstraint,
        "AngularStiffness",
        "With a Spring actuator, how hard it pulls back toward TargetAngle: torque for each radian away. Heavier parts need more.",
    ),
    (
        ClassName::HingeConstraint,
        "AngularDamping",
        "With a Spring actuator, how much it slows the swing. Raise it if the part bounces back and forth; too much, and it creeps back slowly.",
    ),
    (
        ClassName::HingeConstraint,
        "AngularFriction",
        "With no actuator, the torque it takes to turn it at all. It stays where it is left (a stiff lid, a heavy valve wheel) until pushed harder than this. 0 turns freely.",
    ),
    (
        ClassName::BallSocketConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::BallSocketConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::BallSocketConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::BallSocketConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::BallSocketConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::BallSocketConstraint,
        "LimitsEnabled",
        "On, Attachment1's axis can only lean UpperAngle from Attachment0's.",
    ),
    (
        ClassName::BallSocketConstraint,
        "UpperAngle",
        "While LimitsEnabled is on, how far Attachment1's axis can lean from Attachment0's, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "TwistLimitsEnabled",
        "On, Attachment1 can only twist around its axis between TwistLowerAngle and TwistUpperAngle.",
    ),
    (
        ClassName::BallSocketConstraint,
        "TwistLowerAngle",
        "While TwistLimitsEnabled is on, the farthest it twists one way, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "TwistUpperAngle",
        "While TwistLimitsEnabled is on, the farthest it twists the other way, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "SwingLimitsEnabled",
        "On, Attachment1's axis leans within four angles of its own instead of the UpperAngle cone: SwingUpAngle toward Attachment0's Y axis, SwingDownAngle away from it, SwingRightAngle toward its Z axis and SwingLeftAngle away. For joints that bend further one way than the other, like a hip or a neck.",
    ),
    (
        ClassName::BallSocketConstraint,
        "CollideBeyond",
        "Above 0, the two parts collide with each other everywhere farther than this many units from the joint, so an upper arm stays out of the chest it hangs from. Near the joint, where such parts usually overlap, they still don't. At 0 they never collide.",
    ),
    (
        ClassName::BallSocketConstraint,
        "SwingUpAngle",
        "While SwingLimitsEnabled is on, how far Attachment1's axis may lean toward Attachment0's Y axis, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "SwingDownAngle",
        "While SwingLimitsEnabled is on, how far Attachment1's axis may lean away from Attachment0's Y axis, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "SwingLeftAngle",
        "While SwingLimitsEnabled is on, how far Attachment1's axis may lean away from Attachment0's Z axis, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "SwingRightAngle",
        "While SwingLimitsEnabled is on, how far Attachment1's axis may lean toward Attachment0's Z axis, in degrees.",
    ),
    (
        ClassName::BallSocketConstraint,
        "AngularDamping",
        "Slows how fast the two parts turn against each other: torque per radian a second. 0 lets them swing freely; a ragdoll's joints use some so its limbs don't flop. It slows leaning only with SwingLimitsEnabled or no limit; with the UpperAngle cone it slows only the twist.",
    ),
    (
        ClassName::BallSocketConstraint,
        "AngularStiffness",
        "Pulls Attachment1's frame toward TargetOrientation from Attachment0's (lined up, unless that's set): torque per radian it's off. 0 is no pull; a ragdoll's neck and spine use a little, like muscle tone, so a fallen head rests instead of lolling. Like AngularDamping, it acts on leaning only with SwingLimitsEnabled or no limit.",
    ),
    (
        ClassName::BallSocketConstraint,
        "TargetOrientation",
        "The turn (degrees, YXZ as Orientation) of Attachment1's frame from Attachment0's that AngularStiffness pulls toward: zero is lined up. Each way is read as the limits read it, so with the cone on only its twist counts. A powered Ragdoll sets it every frame to its animated pose.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::PrismaticConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::PrismaticConstraint,
        "LimitsEnabled",
        "On, Attachment1 only slides between LowerLimit and UpperLimit along the axis.",
    ),
    (
        ClassName::PrismaticConstraint,
        "LowerLimit",
        "While LimitsEnabled is on, the closest Attachment1 can be to Attachment0 along the axis, in units (negative is behind it).",
    ),
    (
        ClassName::PrismaticConstraint,
        "UpperLimit",
        "While LimitsEnabled is on, the farthest Attachment1 can slide along the axis, in units.",
    ),
    (
        ClassName::PrismaticConstraint,
        "ActuatorType",
        "What slides it: `Enum.ActuatorType.None` (free, with Friction), `Motor` (slides at Velocity), `Servo` (slides to TargetPosition and holds it) or `Spring` (pulled back toward TargetPosition with Stiffness and Damping, like a sprung plunger).",
    ),
    (
        ClassName::PrismaticConstraint,
        "Velocity",
        "With a Motor ActuatorType, how fast it slides Attachment1 along the axis, in units a second.",
    ),
    (
        ClassName::PrismaticConstraint,
        "MotorMaxForce",
        "With a Motor ActuatorType, the most force it slides with. `math.huge` has no limit.",
    ),
    (
        ClassName::PrismaticConstraint,
        "TargetPosition",
        "With a Servo ActuatorType, how far along the axis it slides Attachment1 to and holds, in units. With a Spring, where it rests.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Speed",
        "With a Servo ActuatorType, the fastest it slides toward TargetPosition, in units a second.",
    ),
    (
        ClassName::PrismaticConstraint,
        "ServoMaxForce",
        "With a Servo ActuatorType, the most force it slides and holds with.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Stiffness",
        "With a Spring ActuatorType, how hard it pulls back toward TargetPosition: force for each unit away. Heavier parts need more.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Damping",
        "With a Spring ActuatorType, how much it slows the slide. Raise it if the part bounces back and forth; too much, and it creeps back slowly.",
    ),
    (
        ClassName::PrismaticConstraint,
        "Friction",
        "With no ActuatorType, the force it takes to slide it at all. It stays where it is left (a stiff drawer runner) until pushed harder than this. 0 slides freely.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::CylindricalConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::CylindricalConstraint,
        "LimitsEnabled",
        "On, Attachment1 only slides between LowerLimit and UpperLimit along the axis.",
    ),
    (
        ClassName::CylindricalConstraint,
        "LowerLimit",
        "While LimitsEnabled is on, the closest Attachment1 can be to Attachment0 along the axis, in units (negative is behind it).",
    ),
    (
        ClassName::CylindricalConstraint,
        "UpperLimit",
        "While LimitsEnabled is on, the farthest Attachment1 can slide along the axis, in units.",
    ),
    (
        ClassName::CylindricalConstraint,
        "ActuatorType",
        "What slides it: `Enum.ActuatorType.None` (free, with Friction), `Motor` (slides at Velocity), `Servo` (slides to TargetPosition and holds it) or `Spring` (pulled back toward TargetPosition with Stiffness and Damping, like a sprung plunger).",
    ),
    (
        ClassName::CylindricalConstraint,
        "Velocity",
        "With a Motor ActuatorType, how fast it slides Attachment1 along the axis, in units a second.",
    ),
    (
        ClassName::CylindricalConstraint,
        "MotorMaxForce",
        "With a Motor ActuatorType, the most force it slides with. `math.huge` has no limit.",
    ),
    (
        ClassName::CylindricalConstraint,
        "TargetPosition",
        "With a Servo ActuatorType, how far along the axis it slides Attachment1 to and holds, in units. With a Spring, where it rests.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Speed",
        "With a Servo ActuatorType, the fastest it slides toward TargetPosition, in units a second.",
    ),
    (
        ClassName::CylindricalConstraint,
        "ServoMaxForce",
        "With a Servo ActuatorType, the most force it slides and holds with.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Stiffness",
        "With a Spring ActuatorType, how hard it pulls back toward TargetPosition: force for each unit away. Heavier parts need more.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Damping",
        "With a Spring ActuatorType, how much it slows the slide. Raise it if the part bounces back and forth; too much, and it creeps back slowly.",
    ),
    (
        ClassName::CylindricalConstraint,
        "Friction",
        "With no ActuatorType, the force it takes to slide it at all. It stays where it is left (a stiff drawer runner) until pushed harder than this. 0 slides freely.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularLimitsEnabled",
        "On, it only turns between LowerAngle and UpperAngle.",
    ),
    (
        ClassName::CylindricalConstraint,
        "LowerAngle",
        "While AngularLimitsEnabled is on, the farthest it turns one way, in degrees.",
    ),
    (
        ClassName::CylindricalConstraint,
        "UpperAngle",
        "While AngularLimitsEnabled is on, the farthest it turns the other way, in degrees.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularActuatorType",
        "What turns it around the axis: `Enum.ActuatorType.None` (free, with AngularFriction), `Motor` (spins at AngularVelocity), `Servo` (turns to TargetAngle) or `Spring` (pulled back toward TargetAngle with AngularStiffness and AngularDamping).",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularVelocity",
        "With a Motor actuator, how fast it turns Attachment1 around the axis, in radians a second.",
    ),
    (
        ClassName::CylindricalConstraint,
        "MotorMaxTorque",
        "With a Motor actuator, the most torque it turns with. `math.huge` has no limit.",
    ),
    (
        ClassName::CylindricalConstraint,
        "TargetAngle",
        "With a Servo actuator, the angle it turns Attachment1 to and holds, in degrees. With a Spring, the angle it rests at.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularSpeed",
        "With a Servo actuator, the fastest it turns toward TargetAngle, in radians a second.",
    ),
    (
        ClassName::CylindricalConstraint,
        "ServoMaxTorque",
        "With a Servo actuator, the most torque it turns and holds with. Too little, and a heavy load drags it.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularStiffness",
        "With a Spring actuator, how hard it pulls back toward TargetAngle: torque for each radian away. Heavier parts need more.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularDamping",
        "With a Spring actuator, how much it slows the swing. Raise it if the part bounces back and forth; too much, and it creeps back slowly.",
    ),
    (
        ClassName::CylindricalConstraint,
        "AngularFriction",
        "With no actuator, the torque it takes to turn it at all. It stays where it is left (a stiff lid, a heavy valve wheel) until pushed harder than this. 0 turns freely.",
    ),
    (
        ClassName::SpringConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::SpringConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::SpringConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::SpringConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::SpringConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::SpringConstraint,
        "Stiffness",
        "How hard it pulls or pushes toward FreeLength: force per unit it's stretched or squashed.",
    ),
    (
        ClassName::SpringConstraint,
        "Damping",
        "How much it resists moving, so it stops bouncing: force per unit a second of stretching.",
    ),
    (
        ClassName::SpringConstraint,
        "FreeLength",
        "The length it settles at with nothing pulling on it, in units.",
    ),
    (
        ClassName::SpringConstraint,
        "MinLength",
        "The shortest it can be squashed, in units.",
    ),
    (
        ClassName::SpringConstraint,
        "MaxLength",
        "The longest it can be stretched, in units.",
    ),
    (
        ClassName::SpringConstraint,
        "Coils",
        "How many turns the drawn coil has.",
    ),
    (
        ClassName::SpringConstraint,
        "Radius",
        "The drawn coil's radius, in units.",
    ),
    (
        ClassName::SpringConstraint,
        "Thickness",
        "How thick it's drawn while Visible, in units.",
    ),
    (
        ClassName::RopeConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::RopeConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::RopeConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::RopeConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::RopeConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::RopeConstraint,
        "Length",
        "The farthest apart the attachments can be, in units. Closer, the rope is slack.",
    ),
    (
        ClassName::RopeConstraint,
        "WinchEnabled",
        "On, a winch reels the rope in or out toward WinchTarget, starting from Length.",
    ),
    (
        ClassName::RopeConstraint,
        "WinchTarget",
        "The length the winch reels the rope to, in units.",
    ),
    (
        ClassName::RopeConstraint,
        "WinchSpeed",
        "How fast the winch reels, in units a second.",
    ),
    (
        ClassName::RopeConstraint,
        "WinchForce",
        "The most the winch pulls with: a heavier load stops it reeling in (it still holds).",
    ),
    (
        ClassName::RopeConstraint,
        "Thickness",
        "How thick it's drawn while Visible, in units.",
    ),
    (
        ClassName::RodConstraint,
        "Attachment0",
        "The Attachment on the first part. The joint's axis is this attachment's X axis (its `Axis`).",
    ),
    (
        ClassName::RodConstraint,
        "Attachment1",
        "The Attachment on the second part, held to Attachment0.",
    ),
    (
        ClassName::RodConstraint,
        "Enabled",
        "On (the default), it joins the attachments' parts. Off, it holds nothing.",
    ),
    (
        ClassName::RodConstraint,
        "Visible",
        "On, the game draws it in Color: a coil for a spring, a line for a rope or rod, an axle or ball for the others. Off by default; the editor's Constraints overlay always shows it.",
    ),
    (
        ClassName::RodConstraint,
        "Color",
        "The color it's drawn in while Visible.",
    ),
    (
        ClassName::RodConstraint,
        "Length",
        "How far apart the attachments are held, in units.",
    ),
    (
        ClassName::RodConstraint,
        "Thickness",
        "How thick it's drawn while Visible, in units.",
    ),
    (
        ClassName::Camera,
        "Position",
        "Where the camera is, in units.",
    ),
    (
        ClassName::Camera,
        "Orientation",
        "Which way it looks, in degrees like a Part's: X looks up (positive) and down, Y turns left (positive) and right. Z is ignored.",
    ),
    (
        ClassName::Camera,
        "FieldOfView",
        "How much it sees from top to bottom, in degrees (1 to 120; 50 to start with). Smaller zooms in. With LensMode Physical it's worked out from FocalLength and the sensor instead.",
    ),
    (
        ClassName::Camera,
        "LensMode",
        "Simple uses FieldOfView as it is. Physical is a real camera's lens: the field of view comes from FocalLength and SensorSize (vertical field of view = 2·atan(sensor height / 2·focal length)), and a DepthOfFieldEffect in Lighting blurs by FStop and FocusDistance as a lens would.",
    ),
    (
        ClassName::Camera,
        "FocalLength",
        "The lens's focal length in millimeters, for LensMode Physical: 24 is wide, 50 normal, 85 a portrait lens, 200 a telephoto (35 to start with).",
    ),
    (
        ClassName::Camera,
        "SensorSize",
        "The sensor or film gate the lens covers: FullFrame 36 × 24 mm, Super35 24.89 × 18.66, ApsC 23.6 × 15.7, MicroFourThirds 17.3 × 13, Imax 70.41 × 52.63, or Custom (SensorWidth × SensorHeight).",
    ),
    (
        ClassName::Camera,
        "SensorWidth",
        "The sensor's width in millimeters, for SensorSize Custom.",
    ),
    (
        ClassName::Camera,
        "SensorHeight",
        "The sensor's height in millimeters, for SensorSize Custom: with FocalLength it sets the field of view.",
    ),
    (
        ClassName::Camera,
        "FStop",
        "The aperture as an f-number (2.8 to start with): smaller lets in more light and blurs what's out of focus more. Used by LensMode Physical's depth of field and ExposureMode Manual.",
    ),
    (
        ClassName::Camera,
        "FocusDistance",
        "How far away, in units, what's sharp is, for LensMode Physical.",
    ),
    (
        ClassName::Camera,
        "ExposureMode",
        "Auto keeps the scene's own exposure. Manual sets it from ShutterSpeed, ISO and FStop as a camera would (f/16, 1/100 s and ISO 100 look like Auto's starting exposure on a sunny day).",
    ),
    (
        ClassName::Camera,
        "ShutterSpeed",
        "Seconds the shutter is open, for ExposureMode Manual (1/50 to start with): twice as long is twice as bright.",
    ),
    (
        ClassName::Camera,
        "ISO",
        "The sensor's sensitivity, for ExposureMode Manual (100 to start with): twice the ISO is twice as bright.",
    ),
    (
        ClassName::Camera,
        "ShutterAngle",
        "How much of each frame the shutter is open, in degrees (180 to start with, as cinema cameras shoot): a MotionBlurEffect's streaks are that share of a frame long while looking through this Camera.",
    ),
    (
        ClassName::Camera,
        "FollowTarget",
        "An Instance this Camera follows while the game runs (a Part, a Model, a character): it moves to the target's place plus FollowOffset. nil follows nothing.",
    ),
    (
        ClassName::Camera,
        "FollowOffset",
        "Where the Camera sits from its FollowTarget, in units along the world's axes ((0, 6, 16) to start with: above and behind).",
    ),
    (
        ClassName::Camera,
        "FollowDamping",
        "Seconds the Camera takes to catch up about two thirds of the way to where its FollowTarget puts it (0.3 to start with); 0 follows rigidly.",
    ),
    (
        ClassName::Camera,
        "LookAtTarget",
        "An Instance this Camera turns to face while the game runs, keeping its roll. nil looks where Orientation says.",
    ),
    (
        ClassName::Camera,
        "ShakeStyle",
        "How the picture shakes while looking through this Camera: None, Handheld, Dolly or Drone. It moves the picture, never the Camera's Position.",
    ),
    (
        ClassName::Camera,
        "ShakeAmount",
        "How strong the ShakeStyle is (1 to start with, 0 for none). A Sequence can key it.",
    ),
    (
        ClassName::Camera,
        "ShakeSeed",
        "Any number: two Cameras with different seeds don't shake in step. The same seed shakes the same way every time.",
    ),
    (
        ClassName::Frame,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::TextLabel,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::TextButton,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::ImageLabel,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::TextBox,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::PageLayout,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::Table,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::ScreenGui,
        "DisplayOrder",
        "Where this Screen is drawn among the others: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree.",
    ),
    (
        ClassName::ScrollingFrame,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::ScrollingFrame,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::ScrollingFrame,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ScrollingFrame,
        "Size",
        "The size of the window onto the canvas, relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ScrollingFrame,
        "BackgroundColor",
        "The frame's background color.",
    ),
    (
        ClassName::ScrollingFrame,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (
        ClassName::ScrollingFrame,
        "Visible",
        "If false, this frame and its children are hidden.",
    ),
    (
        ClassName::ScrollingFrame,
        "Interactable",
        "If false, it takes no hover or clicks and CSS :disabled styles it.",
    ),
    (
        ClassName::ScrollingFrame,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::ScrollingFrame,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::ScrollingFrame,
        "CanvasSize",
        "The area the children are laid out on: scale of the frame's own size plus pixels. It's never smaller than the frame. The default, 2 scale down, is twice as tall as the frame.",
    ),
    (
        ClassName::ScrollingFrame,
        "CanvasPosition",
        "How far the canvas is scrolled, in pixels from its top left: `Vector2.new(0, 120)` is 120 pixels down. Kept between 0 and as far as the canvas goes. The wheel, the scroll bars and dragging the content set it.",
    ),
    (
        ClassName::ScrollingFrame,
        "ScrollingDirection",
        "Which ways it scrolls: \"X\" (across), \"Y\" (up and down) or \"XY\" (both).",
    ),
    (
        ClassName::ScrollingFrame,
        "ScrollBarThickness",
        "How thick the scroll bars are, in pixels; 0 hides them. Style them with CSS: ScrollPanel::scrollbar for the track and ::thumb for the part you drag.",
    ),
    (
        ClassName::ScrollingFrame,
        "AutomaticCanvasSize",
        "\"None\", \"X\", \"Y\" or \"XY\": the canvas grows that way to fit the children, past CanvasSize.",
    ),
    (
        ClassName::Frame,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::TextLabel,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::TextButton,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::ImageLabel,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::TextBox,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::PageLayout,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::Table,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::ScrollingFrame,
        "Rotation",
        "Degrees clockwise: it and everything in it are drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::TextLabel,
        "TextTransparency",
        "How see-through its text is, from 0 (solid) to 1 (invisible); its outline and shadows fade with it. The background and picture keep their own transparency, and CSS opacity still fades the whole element.",
    ),
    (
        ClassName::TextButton,
        "TextTransparency",
        "How see-through its text is, from 0 (solid) to 1 (invisible); its outline and shadows fade with it. The background and picture keep their own transparency, and CSS opacity still fades the whole element.",
    ),
    (
        ClassName::TextBox,
        "TextTransparency",
        "How see-through its text is, from 0 (solid) to 1 (invisible); its outline and shadows fade with it. The background and picture keep their own transparency, and CSS opacity still fades the whole element.",
    ),
    (
        ClassName::ScreenGui,
        "ScreenInsets",
        "\"None\" lays it out over the whole screen. \"DeviceSafeInsets\" keeps it inside the device's safe area, clear of a phone's notch and home bar; a desktop screen has none, so it's the whole screen there.",
    ),
    (
        ClassName::Slider,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::Slider,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::Slider,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Slider,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Slider,
        "BackgroundColor",
        "The background color behind its parts.",
    ),
    (
        ClassName::Slider,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::Slider, "Visible", "If false, it's hidden."),
    (
        ClassName::Slider,
        "Interactable",
        "If false, the pointer can't change it, it takes no hover, and CSS :disabled styles it. Scripts can still set its Value.",
    ),
    (
        ClassName::Slider,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::Slider,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::Slider,
        "Rotation",
        "Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::Slider,
        "Value",
        "The number picked, from MinValue to MaxValue. Dragging the thumb or clicking the track sets it; setting it from a script moves the thumb. Each change fires ValueChanged.",
    ),
    (
        ClassName::Slider,
        "MinValue",
        "The number at the track's start (its left, or its bottom when Vertical).",
    ),
    (
        ClassName::Slider,
        "MaxValue",
        "The number at the track's end (its right, or its top when Vertical).",
    ),
    (
        ClassName::Slider,
        "Step",
        "Dragging picks numbers this far apart, counted from MinValue. 0 picks any number.",
    ),
    (
        ClassName::Slider,
        "Orientation",
        "\"Horizontal\" (MinValue at the left) or \"Vertical\" (MinValue at the bottom). Style its parts with CSS: Slider::track, ::fill (the track up to the thumb) and ::thumb.",
    ),
    (
        ClassName::Toggle,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::Toggle,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::Toggle,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Toggle,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Toggle,
        "BackgroundColor",
        "The background color behind its parts.",
    ),
    (
        ClassName::Toggle,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::Toggle, "Visible", "If false, it's hidden."),
    (
        ClassName::Toggle,
        "Interactable",
        "If false, the pointer can't change it, it takes no hover, and CSS :disabled styles it. Scripts can still set its Value.",
    ),
    (
        ClassName::Toggle,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::Toggle,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::Toggle,
        "Rotation",
        "Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::Toggle,
        "Value",
        "On (true) or off (false). A click flips it; setting it from a script flips it too. Each change fires ValueChanged. CSS :checked styles it while it's on.",
    ),
    (
        ClassName::Toggle,
        "Style",
        "\"Switch\" (a knob that slides across a track) or \"Checkbox\" (a box ticked while on). Style its parts with CSS: Toggle::track, ::thumb (a switch's knob) and ::check (a checkbox's tick).",
    ),
    (
        ClassName::Dropdown,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::Dropdown,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::Dropdown,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Dropdown,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::Dropdown,
        "BackgroundColor",
        "The background color behind its parts.",
    ),
    (
        ClassName::Dropdown,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::Dropdown, "Visible", "If false, it's hidden."),
    (
        ClassName::Dropdown,
        "Interactable",
        "If false, the pointer can't change it, it takes no hover, and CSS :disabled styles it. Scripts can still set its Value.",
    ),
    (
        ClassName::Dropdown,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::Dropdown,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::Dropdown,
        "Rotation",
        "Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::Dropdown,
        "Options",
        "The choices, one per line, in the order the list shows them.",
    ),
    (
        ClassName::Dropdown,
        "Value",
        "The chosen option's text; empty shows the Placeholder. Picking from the list sets it, and so can a script (to any text). Each change fires ValueChanged.",
    ),
    (
        ClassName::Dropdown,
        "Placeholder",
        "Shown faintly while nothing is chosen.",
    ),
    (
        ClassName::Dropdown,
        "TextColor",
        "The color of the chosen option's text, unless CSS `color` sets it.",
    ),
    (
        ClassName::Dropdown,
        "TextSize",
        "The size of its text in pixels, unless CSS `font-size` sets it.",
    ),
    (
        ClassName::ProgressBar,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::ProgressBar,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::ProgressBar,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ProgressBar,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ProgressBar,
        "BackgroundColor",
        "The background color behind its parts.",
    ),
    (
        ClassName::ProgressBar,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::ProgressBar, "Visible", "If false, it's hidden."),
    (
        ClassName::ProgressBar,
        "Interactable",
        "If false, the pointer can't change it, it takes no hover, and CSS :disabled styles it. Scripts can still set its Value.",
    ),
    (
        ClassName::ProgressBar,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::ProgressBar,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::ProgressBar,
        "Rotation",
        "Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::ProgressBar,
        "Value",
        "How far along it is, from MinValue (empty) to MaxValue (full). Setting it fires ValueChanged.",
    ),
    (
        ClassName::ProgressBar,
        "MinValue",
        "The Value at which it's empty.",
    ),
    (
        ClassName::ProgressBar,
        "MaxValue",
        "The Value at which it's full.",
    ),
    (
        ClassName::ProgressBar,
        "Orientation",
        "\"Horizontal\" (fills from the left) or \"Vertical\" (fills from the bottom). Style the filled part with CSS ProgressBar::fill, which can be a linear-gradient.",
    ),
    (
        ClassName::ProgressBar,
        "Shape",
        "\"Bar\" (a filled track) or \"Ring\" (a circle that fills clockwise from the top). A ring's track is the ProgressBar's background color and its thickness is the width of CSS ProgressBar::fill.",
    ),
    (
        ClassName::ProgressBar,
        "Indeterminate",
        "On, it shows work going on without saying how far: a piece of fill slides along the bar or spins round the ring, whatever Value is. Turn it off and set Value once you know how far along the work is.",
    ),
    (
        ClassName::ItemGrid,
        "Class",
        "Space-separated CSS class names used to style this UI Instance.",
    ),
    (
        ClassName::ItemGrid,
        "Id",
        "The CSS identifier used to style this UI Instance.",
    ),
    (
        ClassName::ItemGrid,
        "Position",
        "The top-left position relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ItemGrid,
        "Size",
        "The size relative to the parent, in scale and pixel offsets.",
    ),
    (
        ClassName::ItemGrid,
        "BackgroundColor",
        "The background color behind its parts.",
    ),
    (
        ClassName::ItemGrid,
        "BackgroundTransparency",
        "The background opacity: 0 is opaque and 1 is transparent.",
    ),
    (ClassName::ItemGrid, "Visible", "If false, it's hidden."),
    (
        ClassName::ItemGrid,
        "Interactable",
        "If false, items can't be dragged from or onto it and it takes no hover; CSS :disabled styles it.",
    ),
    (
        ClassName::ItemGrid,
        "Tooltip",
        "Text shown in a small box near the pointer after a short hover. Empty shows none. Style the box with a CSS Tooltip rule, such as #play Tooltip.",
    ),
    (
        ClassName::ItemGrid,
        "ZIndex",
        "Its place among its siblings: higher is drawn over lower and takes the pointer first, and equal ones keep their order in the tree. CSS `z-index` wins over it. Whole numbers; 1 by default.",
    ),
    (
        ClassName::ItemGrid,
        "Rotation",
        "Degrees clockwise: it's drawn turned around its middle, and clicks hit the turned shape. Layout doesn't change, so its Position and Size are those of the upright box. 0 by default.",
    ),
    (
        ClassName::ItemGrid,
        "Container",
        "The ItemContainer it shows. Empty: the local player's container named ContainerName, found on each device.",
    ),
    (
        ClassName::ItemGrid,
        "ContainerName",
        "With no Container, it shows the local Player's child with this name (\"Backpack\" by default), so one Screen shows each player their own.",
    ),
    (
        ClassName::ItemGrid,
        "MovesItems",
        "If true (the default), an item dropped on it asks the server to move it there: RequestMove from another grid, RequestSwap within one, RequestEquip onto equipment and RequestUnequip off it. Off, only ItemDropped fires, for the game to handle.",
    ),
    (
        ClassName::GearConstraint,
        "Joint0",
        "The joint that leads: a HingeConstraint, CylindricalConstraint or PrismaticConstraint.",
    ),
    (
        ClassName::GearConstraint,
        "Joint1",
        "The joint that follows Joint0, moving Ratio times as far. Either can drive the other.",
    ),
    (
        ClassName::GearConstraint,
        "Ratio",
        "How far Joint1 moves for each of Joint0's: turns for each turn between two turning joints (the first gear's teeth over the second's), units for each turn between a turning joint and a sliding one (a rack and pinion), or units for each unit between two slides.",
    ),
    (
        ClassName::GearConstraint,
        "Direction",
        "`Enum.GearDirection.Opposite` (like two gears that mesh: one turns left, the other right) or `Same` (like a belt or chain). If it runs the wrong way, swap it.",
    ),
    (
        ClassName::GearConstraint,
        "Enabled",
        "Off, the joints move on their own again.",
    ),
    (
        ClassName::LinearVelocity,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::LinearVelocity,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::LinearVelocity,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::LinearVelocity,
        "VectorVelocity",
        "The velocity it keeps Attachment0's part at, in units a second, in RelativeTo's axes. Zero holds the part still in the air.",
    ),
    (
        ClassName::LinearVelocity,
        "MaxForce",
        "The most force it pushes with, gravity included. A part too heavy for it sinks; `math.huge` has no limit.",
    ),
    (
        ClassName::LinearVelocity,
        "RelativeTo",
        "Which axes its vector is in: `Enum.ActuatorRelativeTo.World`, `Attachment0` (turning with the part) or `Attachment1`. World by default.",
    ),
    (
        ClassName::AngularVelocity,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::AngularVelocity,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::AngularVelocity,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::AngularVelocity,
        "AngularVelocity",
        "How fast it spins Attachment0's part around each axis, in radians a second, in RelativeTo's axes.",
    ),
    (
        ClassName::AngularVelocity,
        "MaxTorque",
        "The most torque it turns with. `math.huge` has no limit.",
    ),
    (
        ClassName::AngularVelocity,
        "RelativeTo",
        "Which axes its vector is in: `Enum.ActuatorRelativeTo.World`, `Attachment0` (turning with the part) or `Attachment1`. World by default.",
    ),
    (
        ClassName::VectorForce,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::VectorForce,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::VectorForce,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::VectorForce,
        "Force",
        "The force it pushes with every step. Its part's mass times `world.Gravity` upward makes the part hover.",
    ),
    (
        ClassName::VectorForce,
        "RelativeTo",
        "Which axes its vector is in: `Enum.ActuatorRelativeTo.World`, `Attachment0` (turning with the part) or `Attachment1`. Attachment0 by default.",
    ),
    (
        ClassName::VectorForce,
        "ApplyAtCenterOfMass",
        "On, it pushes at the center of mass, so it never turns the part. Off (the default), it pushes at Attachment0.",
    ),
    (
        ClassName::Torque,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::Torque,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::Torque,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::Torque,
        "Torque",
        "The torque it turns its part with every step, around RelativeTo's axes.",
    ),
    (
        ClassName::Torque,
        "RelativeTo",
        "Which axes its vector is in: `Enum.ActuatorRelativeTo.World`, `Attachment0` (turning with the part) or `Attachment1`. Attachment0 by default.",
    ),
    (
        ClassName::AlignPosition,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::AlignPosition,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::AlignPosition,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::AlignPosition,
        "Mode",
        "`Enum.PositionAlignmentMode.TwoAttachment` (the default) moves Attachment0 to Attachment1, following it; `OneAttachment` moves it to Position.",
    ),
    (
        ClassName::AlignPosition,
        "Position",
        "Where it moves Attachment0 in OneAttachment Mode, in the world.",
    ),
    (
        ClassName::AlignPosition,
        "MaxForce",
        "The most force it pushes with, gravity included. `math.huge` has no limit.",
    ),
    (
        ClassName::AlignPosition,
        "MaxVelocity",
        "The fastest it moves Attachment0 toward its target, in units a second.",
    ),
    (
        ClassName::AlignPosition,
        "Responsiveness",
        "How quickly it gets there, from 5 to 200: it closes most of the gap in about 1/Responsiveness seconds, smoothly, without overshooting.",
    ),
    (
        ClassName::AlignPosition,
        "RigidityEnabled",
        "On, it gets there as fast as MaxForce and MaxVelocity allow, ignoring Responsiveness.",
    ),
    (
        ClassName::AlignOrientation,
        "Attachment0",
        "The Attachment it pushes or turns, on the part it moves (with everything welded to it).",
    ),
    (
        ClassName::AlignOrientation,
        "Attachment1",
        "The Attachment it measures from with RelativeTo Attachment1, or follows in TwoAttachment Mode. Optional.",
    ),
    (
        ClassName::AlignOrientation,
        "Enabled",
        "On (the default), it acts. Off, it does nothing.",
    ),
    (
        ClassName::AlignOrientation,
        "Mode",
        "`Enum.OrientationAlignmentMode.TwoAttachment` (the default) turns Attachment0 to face the way Attachment1 does; `OneAttachment` turns it to Transform's rotation.",
    ),
    (
        ClassName::AlignOrientation,
        "Transform",
        "The rotation it turns Attachment0 to in OneAttachment Mode, in the world. Its position is ignored.",
    ),
    (
        ClassName::AlignOrientation,
        "MaxTorque",
        "The most torque it turns with. `math.huge` has no limit.",
    ),
    (
        ClassName::AlignOrientation,
        "MaxAngularVelocity",
        "The fastest it turns Attachment0 toward its target, in radians a second.",
    ),
    (
        ClassName::AlignOrientation,
        "Responsiveness",
        "How quickly it gets there, from 5 to 200: it closes most of the turn in about 1/Responsiveness seconds, smoothly, without overshooting.",
    ),
    (
        ClassName::AlignOrientation,
        "RigidityEnabled",
        "On, it turns there as fast as MaxTorque and MaxAngularVelocity allow, ignoring Responsiveness.",
    ),
    (
        ClassName::ScreenGui,
        "Theme",
        "The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`\"Night Sky\"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.",
    ),
    (
        ClassName::Frame,
        "Theme",
        "The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`\"Night Sky\"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.",
    ),
    (
        ClassName::ScrollingFrame,
        "Theme",
        "The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`\"Night Sky\"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.",
    ),
    (
        ClassName::BillboardGui,
        "Theme",
        "The UI kit theme it and everything inside it are drawn in: a built-in preset (Axcenity, Daylight, Midnight, Ember, Forest, Ocean, Candy, Arcade, Parchment, Terminal, Frost, Royal) or the name of a project's own `.theme-name` rule (`\"Night Sky\"` is `.theme-night-sky`). Inside it, the kit's component classes (`btn primary`, `card`, `progress`…) style elements. Empty uses the theme of the nearest ancestor that has one, and with none the kit doesn't apply. Set it from a script to switch the look at once.",
    ),
];

const BREAK_FORCE_DOC: &str = "How much force (mass times units a second squared: a 1×1×1 plastic block weighs 196.2) holds it together before it breaks, turns off and fires Broken. 0 (the default) never breaks. A weld with a BreakForce or BreakTorque holds its parts as two bodies joined by a joint, so its parts aren't one assembly.";
const BREAK_TORQUE_DOC: &str = "How much torque holds it together before it breaks, turns off and fires Broken; a weld's is measured halfway between its parts. 0 (the default) never breaks.";
const BROKEN_DOC: &str = "Fires once when the force or torque holding it together goes past its BreakForce or BreakTorque. It's already off (Enabled is false). The handler gets no arguments.";

/// What each event means, including what its handler receives. A test
/// checks every event in `core` is here.
pub(super) const EVENT_DOCS: &[(ClassName, &str, &str)] = &[
    (ClassName::WeldConstraint, "Broken", BROKEN_DOC),
    (ClassName::HingeConstraint, "Broken", BROKEN_DOC),
    (ClassName::BallSocketConstraint, "Broken", BROKEN_DOC),
    (ClassName::PrismaticConstraint, "Broken", BROKEN_DOC),
    (ClassName::CylindricalConstraint, "Broken", BROKEN_DOC),
    (ClassName::SpringConstraint, "Broken", BROKEN_DOC),
    (ClassName::RopeConstraint, "Broken", BROKEN_DOC),
    (ClassName::RodConstraint, "Broken", BROKEN_DOC),
    (
        ClassName::Fracture,
        "Shattered",
        "Fires once when the part is replaced by its pieces, hit hard enough or by `Shatter` (in Progressive DamageMode, when it first breaks). The handler gets no arguments; the part has left the game (its Parent is nil) and the pieces are in a Model named after it.",
    ),
    (
        ClassName::Part,
        "Touched",
        "Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.",
    ),
    (
        ClassName::Part,
        "TouchEnded",
        "Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.",
    ),
    (
        ClassName::MeshPart,
        "Touched",
        "Fires when another part starts touching this one, once per new contact (not every frame while they touch). The handler gets the other part: `part.Touched:Connect(function(otherPart) ... end)`.",
    ),
    (
        ClassName::MeshPart,
        "TouchEnded",
        "Fires when another part stops touching this one: once they've been apart for a few physics steps, or at once when one of them can't touch the other any more (`CanTouch` off, or set not to collide). The handler gets the other part.",
    ),
    (
        ClassName::RemoteEvent,
        "OnServerEvent",
        "Fires when a ClientScript calls `FireServer`. The handler gets the Player who sent it, then the arguments: `function(player, ...) ... end`.",
    ),
    (
        ClassName::RemoteEvent,
        "OnClientEvent",
        "Fires when a Script calls `FireClient` or `FireAllClients`. The handler gets the arguments.",
    ),
    (
        ClassName::BindableEvent,
        "Event",
        "Fires when a script on the same side calls `Fire`. The handler gets the same arguments (tables aren't copied).",
    ),
    (
        ClassName::TextButton,
        "Activated",
        "Fires when the player clicks or taps this button. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextBox,
        "FocusLost",
        "Fires when the player finishes typing: Enter on a one-line box, or clicking away (or Escape) on any box. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Frame,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Frame,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextLabel,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextLabel,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextButton,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextButton,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ImageLabel,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ImageLabel,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextBox,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::TextBox,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::PageLayout,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::PageLayout,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Table,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Table,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Sound,
        "Ended",
        "Fires when the sound plays to its end. Looped sounds, and sounds stopped with Stop, don't fire it.",
    ),
    (
        ClassName::Animator,
        "StateChanged",
        "Fires when the animator moves to another state. The handler gets the new state's name, then the old one's: `function(state, previous) ... end`.",
    ),
    (
        ClassName::Animator,
        "AnimationEvent",
        "Fires when a playing clip passes one of its animation events. The handler gets the event's name.",
    ),
    (
        ClassName::ThirdPersonController,
        "Seated",
        "Fires when the character sits down (true and the Seat) or stands up (false and the Seat it left).",
    ),
    (
        ClassName::FirstPersonController,
        "Seated",
        "Fires when the character sits down (true and the Seat) or stands up (false and the Seat it left).",
    ),
    (
        ClassName::ThirdPersonController,
        "Landed",
        "Fires when the character lands, with how fast it was falling in units a second. A Health in its Model with FallDamage on takes its damage first.",
    ),
    (
        ClassName::FirstPersonController,
        "Landed",
        "Fires when the character lands, with how fast it was falling in units a second. A Health in its Model with FallDamage on takes its damage first.",
    ),
    (
        ClassName::Health,
        "HealthChanged",
        "Fires whenever Health changes: damage, Heal, regeneration or a script setting it. The handler gets the new health and the old.",
    ),
    (
        ClassName::Health,
        "Damaged",
        "Fires when it takes damage, after HealthChanged. The handler gets how much health it lost and what did it: the `source` given to TakeDamage, the DamageZone, or nil (a fall, or no source).",
    ),
    (
        ClassName::Health,
        "Died",
        "Fires once when Health reaches 0, after HealthChanged, however many hits landed that frame. Nothing else happens to the Model unless it has an Avatar: scripts decide what dying does. It can fire again only after a script sets Health above 0.",
    ),
    (
        ClassName::Humanoid,
        "MoveToFinished",
        "Fires when a MoveTo ends. The handler gets true if the character got there, or false if it couldn't (no path on the navigation mesh, 8 seconds passed, or it died).",
    ),
    (
        ClassName::Humanoid,
        "StateChanged",
        "Fires when the character's state changes. The handler gets the old and new `Enum.HumanoidStateType`: Running, Jumping, Freefall, Landed (for the frame it lands), Seated, Swimming (in water deeper than its controller's SwimDepth), Climbing (on a ladder or, with WallClimb, a wall; hanging from a ledge or mantling), Ragdoll or Dead. While it slides down a steep slope (SlopeSlide) it is Running, and an Animator with a Slide state plays it.",
    ),
    (
        ClassName::Humanoid,
        "Died",
        "Fires once when the character's Health reaches 0, after the Health's own Died and StateChanged to Dead. By then the controller has stopped and RagdollOnDeath and BreakJointsOnDeath are done.",
    ),
    (
        ClassName::DataLayerService,
        "LayerChanged",
        "Fires with the layer's name and whether it's now on, after SetLayerActive switched it (or a save slot loaded with it the other way). On both sides: a player's device hears it once the change and the parts arrive.",
    ),
    (
        ClassName::TextChatService,
        "MessageReceived",
        "Fires on each device as a chat message arrives there, with the message: `message.Text`, and `message.Player` (nil for a system message). On both sides, after the server's OnIncomingMessage.",
    ),
    (
        ClassName::Players,
        "PlayerAdded",
        "Fires with the Player when someone joins, after they're put on a team and before their first character spawns.",
    ),
    (
        ClassName::Players,
        "PlayerRemoving",
        "Fires with the Player when someone leaves a hosted game, just before their Player (and character) are destroyed.",
    ),
    (
        ClassName::Players,
        "PlayerFlagged",
        "Scripts only: fires with the Player and why (a string) when the server catches what their device sent breaking a rule, such as sending far more than a game client does or tables nested too deep. At most once a second for each reason. The server kicks a player flagged too often in a minute on its own (`axcenity-server --kick-flags`); a script may kick sooner or note it. `ShieldService.PlayerFlagged` fires too, with the rule's name.",
    ),
    (
        ClassName::Player,
        "CharacterAdded",
        "Fires with the character Model once it's in the World: when the player first gets one, after each respawn and after `LoadCharacter`.",
    ),
    (
        ClassName::Player,
        "CharacterRemoving",
        "Fires with the old character Model just before it's destroyed to make way for a new one. It's already out of the World (its Parent is nil).",
    ),
    (
        ClassName::ProximityPrompt,
        "Triggered",
        "Fires with the Player when the action is pressed on a showing prompt (HoldDuration 0) or held for HoldDuration. Once per press: hold on and it doesn't fire again.",
    ),
    (
        ClassName::ProximityPrompt,
        "TriggerEnded",
        "Fires with the Player when the action that triggered it is let go, or the prompt hides.",
    ),
    (
        ClassName::ProximityPrompt,
        "PromptShown",
        "Fires when the prompt starts showing.",
    ),
    (
        ClassName::ProximityPrompt,
        "PromptHidden",
        "Fires when the prompt stops showing: out of reach, out of sight, Enabled off, or another is nearer.",
    ),
    (
        ClassName::ProximityPrompt,
        "PromptButtonHoldBegan",
        "Fires with the Player when the action is pressed on a showing prompt whose HoldDuration is above 0.",
    ),
    (
        ClassName::ProximityPrompt,
        "PromptButtonHoldEnded",
        "Fires with the Player when a hold ends: let go early, the prompt hid, or HoldDuration was reached (just before Triggered).",
    ),
    (
        ClassName::ClickDetector,
        "MouseClick",
        "Fires with the Player when the left button is pressed and let go on the part, from within MaxActivationDistance.",
    ),
    (
        ClassName::ClickDetector,
        "RightMouseClick",
        "Fires with the Player when the right button is pressed and let go on the part, from within MaxActivationDistance.",
    ),
    (
        ClassName::ClickDetector,
        "MouseHoverEnter",
        "Fires with the Player when the mouse starts pointing at the part from within reach.",
    ),
    (
        ClassName::ClickDetector,
        "MouseHoverLeave",
        "Fires with the Player when the mouse stops pointing at the part, or goes out of reach.",
    ),
    (
        ClassName::Fighter,
        "AttackStarted",
        "Fires as an attack starts, with its name (such as \"Jab\").",
    ),
    (
        ClassName::Fighter,
        "Hit",
        "Fires when a blow lands, with the character struck, the damage dealt and the blow's weight: \"Light\", \"Medium\", \"Heavy\" or \"Knockdown\". On the server, and in a game on one device its ClientScripts too.",
    ),
    (
        ClassName::Fighter,
        "Blocked",
        "Fires when a blow is blocked, with the character that blocked it and whether its guard broke (a heavy blow breaks it).",
    ),
    (
        ClassName::Fighter,
        "Parried",
        "Fires when the guard went up just as a blow arrived: the attacker, this Fighter, reels back. It gets the character that parried.",
    ),
    (
        ClassName::Fighter,
        "KnockedOut",
        "Fires when this Fighter's blow takes the other's Health to 0, with the character knocked out (after its Hit or Blocked): a win. A knockout by anything else (a Damage Zone, a script) fires only that Health's Died.",
    ),
    (
        ClassName::Mechanism,
        "Opened",
        "Fires as IsOpen turns on (it starts opening), on the server and on every player's device.",
    ),
    (
        ClassName::Mechanism,
        "Closed",
        "Fires as IsOpen turns off (it starts closing), on the server and on every player's device.",
    ),
    (
        ClassName::Mechanism,
        "StateChanged",
        "Fires with what it became: \"Open\", \"Closed\", \"Locked\" or \"Unlocked\", on the server and on every player's device.",
    ),
    (
        ClassName::Mechanism,
        "Denied",
        "Fires on the server with the Player and why (\"Locked\" or \"NoPower\") when a player tries to open or close it and can't, such as to play a rattle.",
    ),
    (
        ClassName::Pickup,
        "Collected",
        "Fires on the server with the Player who collected it, after their stat went up, such as to play a sound or open a door.",
    ),
    (
        ClassName::TitleScreen,
        "Started",
        "Fires on the server with the Player who pressed Start, once they can move (and be hurt).",
    ),
    (
        ClassName::GameResult,
        "Won",
        "Fires on the server with the Player who won, once the server has decided.",
    ),
    (
        ClassName::GameResult,
        "Lost",
        "Fires on the server with a Player who lost.",
    ),
    (
        ClassName::Counter,
        "GoalReached",
        "Fires once on the server with the Player who reached the goal first.",
    ),
    (
        ClassName::PlanOpening,
        "Opened",
        "Fires as a door's IsOpen turns on (it starts opening), on the server and on every player's device.",
    ),
    (
        ClassName::PlanOpening,
        "Closed",
        "Fires as a door's IsOpen turns off (it starts closing), on the server and on every player's device.",
    ),
    (
        ClassName::PlanOpening,
        "StateChanged",
        "Fires with what the door became: \"Open\", \"Closed\", \"Locked\" or \"Unlocked\", on the server and on every player's device.",
    ),
    (
        ClassName::PlanOpening,
        "Denied",
        "Fires on the server with the Player and \"Locked\" when a player tries to open a locked door, such as to play a rattle.",
    ),
    (
        ClassName::Tool,
        "Equipped",
        "Fires when it goes into the hand: Equip, the hotbar, or a save slot loading with it in hand.",
    ),
    (
        ClassName::Tool,
        "Unequipped",
        "Fires when it leaves the hand: put away, another equipped, dropped or removed.",
    ),
    (
        ClassName::Tool,
        "Activated",
        "Fires when the Primary action (the left mouse button, or RT) is pressed while it's in the player character's hand, such as to swing a sword.",
    ),
    (
        ClassName::Tool,
        "Deactivated",
        "Fires when the Primary action is let go after Activated, or the Tool leaves the hand first.",
    ),
    (
        ClassName::Ability,
        "Activated",
        "Fires on the server and its players' devices as it activates, with the Player who asked (nil when a Script activated it). Do what it does here, such as the damage.",
    ),
    (
        ClassName::Ability,
        "Ended",
        "Fires as it stops being active, with true when Cancel ended it early. An Ability with no Duration ends as it activates.",
    ),
    (
        ClassName::Ability,
        "CooldownChanged",
        "Fires as its cooldown starts, with Cooldown, and as it ends, with 0.",
    ),
    (
        ClassName::SplineFollower,
        "Reached",
        "Fires as it gets to an end of its spline, with \"End\" or \"Start\": a Loop as it comes round to the start again, a PingPong as it turns back, and a Once as it stops.",
    ),
    (
        ClassName::NavigationAgent,
        "PlayerSensed",
        "Fires when the agent starts seeing or hearing a player's character. The handler gets the sense (\"Sight\" or \"Hearing\") and the Player, or nil for a character no Player has.",
    ),
    (
        ClassName::NavigationAgent,
        "PlayerLost",
        "Fires when the agent stops seeing or hearing a player's character. The handler gets the sense (\"Sight\" or \"Hearing\") and the Player, or nil for a character no Player has.",
    ),
    (
        ClassName::NavigationAgent,
        "DestinationReached",
        "Fires when the agent reaches its Destination. The handler gets no arguments.",
    ),
    (
        ClassName::Climate,
        "DayStarted",
        "Fires at midnight, as a new day starts. The handler gets the Year and the DayOfYear (both from 1).",
    ),
    (
        ClassName::Climate,
        "Sunrise",
        "Fires when the clock passes today's sunrise (SunriseTime). Not under the midnight sun or in the polar night, and not when a script jumps Day more than a day.",
    ),
    (
        ClassName::Climate,
        "Sunset",
        "Fires when the clock passes today's sunset (SunsetTime).",
    ),
    (
        ClassName::Climate,
        "SeasonChanged",
        "Fires when a new season starts, or a script moves Day into another one. The handler gets the new season (`Enum.Season`).",
    ),
    (
        ClassName::Climate,
        "YearStarted",
        "Fires when a new year starts (the first day of spring). The handler gets the new Year.",
    ),
    (
        ClassName::Sequence,
        "Completed",
        "Fires once when it reaches its end, or is skipped there. The handler gets no arguments.",
    ),
    (
        ClassName::Sequence,
        "EventReached",
        "Fires with an event's name as it passes the event on its Events track. Events skipped over aren't fired.",
    ),
    (
        ClassName::Animation,
        "Completed",
        "Fires when the Animation, played by AutoPlay, reaches the end of a clip that doesn't loop. The handler gets no arguments.",
    ),
    (
        ClassName::Animation,
        "AnimationEvent",
        "Fires when the Animation, played by AutoPlay, passes one of the clip's events. The handler gets the event's name.",
    ),
    (
        ClassName::AnimationTrack,
        "Stopped",
        "Fires when the track has stopped: after Stop's fade, or at the end of a clip that doesn't loop.",
    ),
    (
        ClassName::AnimationTrack,
        "KeyframeReached",
        "Fires each time the track passes one of the clip's events. The handler gets the event's name; GetMarkerReachedSignal hears one name.",
    ),
    (
        ClassName::ScrollingFrame,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ScrollingFrame,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Slider,
        "ValueChanged",
        "Fires each time Value changes, from the pointer or a script, with the new Value.",
    ),
    (
        ClassName::Slider,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Slider,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Toggle,
        "ValueChanged",
        "Fires each time Value changes, from the pointer or a script, with the new Value.",
    ),
    (
        ClassName::Toggle,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Toggle,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Dropdown,
        "ValueChanged",
        "Fires each time Value changes, from the pointer or a script, with the new Value.",
    ),
    (
        ClassName::Dropdown,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::Dropdown,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ProgressBar,
        "ValueChanged",
        "Fires each time Value changes, from the pointer or a script, with the new Value.",
    ),
    (
        ClassName::ProgressBar,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ProgressBar,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ItemGrid,
        "ItemDropped",
        "Fires in ClientScripts when an item is dragged onto it from an ItemGrid (this one too), with the record's Id, the grid it came from and the cell it was dropped on (from 1). With MovesItems on, the move has already been asked for.",
    ),
    (
        ClassName::ItemGrid,
        "MouseEnter",
        "Fires when the pointer comes onto this element: the topmost visible, interactable element under it, as CSS :hover follows. The handler gets no arguments; ClientScripts only.",
    ),
    (
        ClassName::ItemGrid,
        "MouseLeave",
        "Fires when the pointer goes off this element (or something else comes on top of it under the pointer). The handler gets no arguments; ClientScripts only.",
    ),
];

/// What each class is. A `match` with no `_` case, so adding a class won't
/// compile until it has a description here.
pub(super) fn class_doc(class: ClassName) -> &'static str {
    match class {
        ClassName::DataModel => "The root of the game, called `game` in scripts.",
        ClassName::Workspace => "The service that holds the 3D world. Parts inside it are drawn.",
        ClassName::Players => "The service with a Player for everyone in the game.",
        ClassName::Lighting => {
            "The service for the world's lighting. It sets sun shadows, the sky colors that metal parts reflect, and post-processing (exposure, tone mapping and bloom)."
        }
        ClassName::ReplicatedStorage => {
            "The service for things Scripts and ClientScripts share, such as NetworkEvents and ModuleScripts."
        }
        ClassName::ServerScriptService => {
            "The service that holds server scripts (`scripts/*.server.lua`). Players' devices never get what's inside."
        }
        ClassName::ServerStorage => {
            "The service for things only the server uses, such as Models a Script clones into the World. It's saved with the world, and players' devices never get what's inside: to them it's empty."
        }
        ClassName::StarterPlayer => {
            "The service with what each player starts with: PlayerScripts, and the StarterCharacter each character is a copy of."
        }
        ClassName::Teams => "The service that holds the Teams players can be on.",
        ClassName::SoundService => {
            "The service that holds the SoundGroups, the game's audio buses. Its groups' volumes are saved with the world in save slots. When a group is UserAdjustable, the game has an AudioSettings Screen in the World (made when it starts, hidden until a script sets its Enabled) with a slider for UserGameSettings.MasterVolume and one for each of those groups."
        }
        ClassName::DataLayerService => {
            "The service that holds the project's DataLayers (roadmap R16). Every level shares them. In a game, a switched-off layer's Instances are set aside inside the layer: not simulated, drawn or sent to players. SetLayerActive (Scripts only) switches a layer, IsLayerActive reads it and LayerChanged reports it on every device. A loaded level's own members of a switched-off layer are set aside too, and save slots keep each layer's state."
        }
        ClassName::ScatterRule => {
            "Inside a Terrain: places plants, props or models (Models) over the ground by itself, where its height, slope, layer and water settings allow, about Spacing units apart at Density, gathered into clumps by Clumping and keeping AvoidRadius from what the rules before it placed. Rules work in order, like TerrainLayers. What they place is made again on every device whenever the ground or the rules change (only the parts of the terrain that changed), and is never saved; Bake in the Terrain Studio keeps it as painted foliage."
        }
        ClassName::Biome => {
            "Inside a Terrain: an area of the ground, such as a forest or an alpine meadow (procedural worlds PW2). It covers ground where its height, slope and moisture settings hold, with soft edges (later biomes cover earlier ones), and wherever its GroundLayer is painted. Its GroundLayer is laid under the other layers' own rules there, and the ScatterRules inside it place only where it covers, thinning out at its edges. ScatterRules outside every Biome place anywhere."
        }
        ClassName::TerrainPath => {
            "Inside a Spline: a road or path on the terrain (procedural worlds PW4), Width units across along the Spline's curve. ScatterRules keep off it (ClearScatter) wherever it goes, on every device, without changing the terrain. In the editor, Apply to Terrain flattens the ground under it to the curve, paints its Layer and its ShoulderLayer out over Falloff with an edge EdgeNoise breaks up, and takes painted foliage off it, thinning it over ClearFalloff (one undo step), and Route lays the Spline's points over the terrain from its first point to its last, no stretch climbing more than MaxGrade degrees, so a road winds round or up a hill (one undo step). With a Surface it lays the road itself as anchored MeshParts, its children: asphalt or concrete with lane paint, curbs with gutters and sidewalks, made again whenever the spline or its settings change and never saved (Bake keeps them). In the editor, World > Terrain > Road draws one, and its Properties set it up as a Road, Street, Concrete Path, Footpath or Trail in one click."
        }
        ClassName::GrassLayer => {
            "Inside a Terrain: wild grass drawn over the ground on the graphics card, with weeds, flowers, seed heads and dead brush among it. Each tuft stands where the ground's Layer, slope and water let it grow, gathered into patches by Clumping, and nothing grows over holes. It sways in the GlobalWind, takes snow and rain from the Weather like leaves, and thins out with distance up to MaxDistance. It's never saved as parts and nothing collides with it."
        }
        ClassName::BuildingGenerator => {
            "A building made from a footprint (procedural worlds PW6). Standing free, its footprint is its own box (Position, Size, and its turn round Y from Orientation, front facing -Z), which the editor's Move, Rotate and Scale handles change; inside a Spline, the Spline's points are its corners. On a foundation Size.Y units thick, it stacks Floors storeys FloorHeight units tall of wall bays about BayWidth units wide, each a window (WindowChance of them) or plain wall, with a doorway in the middle of the front, under a Flat or Gable roof. Bays, the door and corners are built-in parts unless WallModel, WindowModel, DoorModel or CornerModel name a model to stretch into place. The same Seed gives the same building. Its parts are made again on every device whenever its settings change and are never saved; Bake in the editor keeps them as a Model."
        }
        ClassName::RoadSign => {
            "A road sign standing where it is (traffic control): plates of thin aluminium with rounded corners and faces of retroreflective sheeting, drawn as the MUTCD's sign book draws each sign in its colours and real wording (a speed, a street or a route number is what you type in Text), bolted to a punched U-channel, a perforated square tube, a round pipe in band clamps or a wooden post, or street name blades in brackets on the post's top. Its box is Position, Orientation and Size: it stands on the box's bottom, its top Size.Y above, its face looking along its front (-Z). Its parts are made again on every device whenever its settings change and are never saved; Bake in the editor keeps them as a model."
        }
        ClassName::TrafficSignal => {
            "A traffic signal standing where it is (traffic control): heads of 12 inch LED lamps in sections with tunnel visors and backplates, on a tapered galvanized mast arm over the road, on an aluminium pedestal, or hung from a span wire between two wooden poles, with a head on the pole too. Its lamps light by themselves: green, yellow and red in turn (Mode Cycle, GreenTime, YellowTime and RedTime seconds, its green Offset seconds into a clock every device shares), flashing yellow or red, or dark; in Manual a script sets Light, and in Cycle Light says what it shows. A left turn head shows arrows, or a flashing yellow arrow while the others are green. Position is its pole's foot; its heads face its front (-Z). Its parts are made again on every device whenever what it looks like changes and are never saved; its lamps change without that."
        }
        ClassName::PedestrianSignal => {
            "A pedestrian signal standing where it is (traffic control): a 16 inch head with the raised hand in orange and the walking person in white, and a countdown of the seconds left to cross, on its own aluminium post or clamped to a pole, with a push button and its sign. It follows its Signal (a TrafficSignal): WALK for WalkTime seconds when that one turns green, then the flashing hand counting down to its yellow, then the steady hand; dark while it flashes. In Manual a script sets Light; in Follow, Light says what it shows. Position is its post's foot; its head faces its front (-Z). Its parts are made again on every device whenever what it looks like changes and are never saved; its lamps change without that."
        }
        ClassName::SignalCabinet => {
            "A traffic signal controller cabinet standing where it is (traffic control): a mill-finish aluminium (or painted) box with a full-height door on a continuous hinge, a three-point latch handle and its lock, the small police door, filtered louvres at the door's foot and a roof that overhangs to shed rain, on a concrete pad or strapped to a pole, with a battery backup cabinet or the power meter beside it if you like. Position is the ground under its middle; its door faces its front (-Z). Its parts are made again on every device whenever its settings change and are never saved."
        }
        ClassName::WorkZoneDevice => {
            "A road works device standing where it is (traffic control, MUTCD Part 6): a traffic cone, a tall channelizer cone, a tubular marker, a drum, a Type II, Type III or folding barricade, a solar hazard beacon, a temporary rumble strip, a trailer arrow board, a message board, a radar speed trailer or a roll-up sign on its spring stand, at its real size, its white bands and rails retroreflective. Drums and barricades can carry warning lights, flashing or steady, an arrow board shows a flashing or sequential arrow, chevrons, a double arrow or caution, a message board shows the words you type and a speed trailer the speed a script sets; their lamps change on every device without making it again, flashing together on the clock the traffic signals share. Position is the ground under its middle; its front faces its -Z. Its parts are made again on every device whenever its settings change and are never saved."
        }
        ClassName::Train => {
            "A train on a railway (a TerrainPath with a Track surface): a regional diesel unit of Cars cars (a cab at each end) at its real size, standing on the track nearest its Position, or on its Railway when that's set. In a game it sets off in its Direction, speeds up and slows down at a regional train's rate to no more than its Speed (km/h, and the railway's LineSpeed), stops with its middle at each station's platforms (the railway's own and each Station beside it) for StopTime seconds, and at each end of the line waits as long and turns back, for good. Where it is comes from the seconds since it set off (Departed, on the clock every device shares, set as the game starts), so every device shows it in the same place. While editing it stands where it was put. Its cars (MeshParts named Car1, Car2, …, with their doors' leaves, Car1Door, and each cab's lamps, Car1Lamps) are made again whenever its settings or a railway change and are never saved. A player standing in a car rides along; at a station the doors on its platforms' side open, and the leading cab shows white headlights, the last red tail lights."
        }
        ClassName::Station => {
            "A station on a railway (a TerrainPath with a Track surface): its platforms, the railway's own kind (surface, underground under a vault, or raised under a canopy, as its StationStyle says), beside the tracks nearest its Position, or of its Railway, their middle level with where it was put. A railway takes as many stations as fit along it, each at least 10 m from its ends and 30 m from the next; one put too near another says so. A Train stops at each in turn, the railway's own station too, opening its doors on the side its platforms stand on, and a TransitLine's stop can be any of them. Its parts are made again whenever its settings or its railway change and are never saved."
        }
        ClassName::Ferry => {
            "A double-ended car ferry of our own design (transit ferries), 62 m long and 15 m across: a car deck for two lanes of cars and trucks between two tall casings, a passenger lounge over it with seats, tables, wheelchair spaces and a lift at each end, and a wheelhouse on top. It floats with its waterline on the water under its Position, its keel 2.6 m under, its length along its front (-Z). Put within 30 m of a FerrySlip's berth, it docks there instead, end on to the ramp, that end's ramp let down onto the quay's apron. With a Destination, in a game it sails between the two slips on a timetable (Speed, StopTime), carrying what stands on it; its ramps are then parts of their own (FerryRamp1, FerryRamp2) that come down at each slip. People and vehicles stand on its car deck, stairs, passenger deck and lounge floor; its walls and railings keep them in (its seats and wheelhouse don't block them). They are made again whenever it or the water under it changes and are never saved."
        }
        ClassName::FerrySlip => {
            "A ferry slip on a quay (transit ferries): a 22 m steel ramp hinged at its Position on the quay's top, reaching out along its front (-Z), its tip hung between two lifting towers level with a ferry's car deck on the water there (never steeper than 1 in 8), with a hinged apron, a walkway, timber wingwalls with fenders, dolphins, bollards and a paved approach. With no water under its ramp, the quay stands 1.4 m over the water. People and vehicles go down its approach, ramp and apron onto a Ferry docked at it. They are made again whenever it or the water changes and are never saved."
        }
        ClassName::Airliner => {
            "An airliner of our own design (transit planes), a twin jet with one aisle at its real size, 38 m long with a 35.8 m wingspan: parked on its wheels at its Position, its nose along its front (-Z), with boarding stairs at its front door on the left while Stairs is on. People walk round it and under its wings but not through it. An Attachment named FrontDoor marks where that door opens, for a stair or a jet bridge to meet. It's parked: it can't be flown yet. Its parts are made again whenever it changes and are never saved."
        }
        ClassName::TransitLine => {
            "A metro, train or bus line (transit lines): its name, colour and badge, what runs it and how often, and its stops, the TransitStops inside it in the order it calls at them. Its route runs along the railways joining one stop to the next; on a double track trains keep to their own track each way. It puts up its stations' signs: a pylon naming each station and the lines calling there, and an arrival board over each platform (lines sharing a station share one set). In the editor, the Lines panel makes one: click its stations in the Scene view in order."
        }
        ClassName::TransitStop => {
            "One stop of the TransitLine it's in, in order among its stops: a station's platform its trains call at, or a kerb its buses stop at (with its other side Across the road). Its name is its StopName, else its station's."
        }
        ClassName::StreetFixture => {
            "A street kit piece standing on its own at its real size: a wooden or concrete utility pole, with or without a transformer, or a utility box (a pad-mounted transformer, telecom pedestal, splice box or fiber handhole), a fire hydrant, its blue road marker, a valve lid or a stretch of painted curb, or a bus stop's shelter, sign, arrival sign, pad or litter bin, or a parking lot's wheel stop, cart corral, pay station, EV charger, lot light, speed hump or table, clearance bar or pipe guard, or a railroad crossing's track and panels, flashing-light signal (gate up or down) or relay bungalow (a unit is 0.35 m). Its model fills its own box (Position, Orientation, Size), which the editor's Move, Rotate and Scale handles change. With LinesTo another StreetFixture, its lines hang from its crossarm and racks to the same points on that pole, and follow either pole when it moves. A piece with lamps, such as the lot light, also makes a SpotLight named Light under each. Its parts are made again on every device whenever it or its LinesTo pole changes and are never saved; Bake in the editor keeps them as a Model."
        }
        ClassName::Intersection => {
            "What one road junction does differently from what its roads ask (roads): its crosswalks, stop lines, signs or signals, how round its corners are and which road has the way. It sits inside one of the TerrainPaths that meet there, at the junction's middle (Position). Each setting left Automatic is as the roads make it, so deleting it puts the junction back. In the editor, click a junction in the Scene view to change it."
        }
        ClassName::FloorPlan => {
            "A floor plan (world building): walls drawn from above as straight lines between corners, with doors, windows and rooms. Put PlanWalls, PlanOpenings, PlanRooms, PlanStairs and a PlanRoof in it (or build them from a script with AddWalls and AddOpening; FindRoom, ToWorld and ToPlan find your way round it); it stands on its own flat ground at Position, turned round Y by Orientation, its walls running down through its floor. A FloorPlan inside it is the level above, whose floors leave a stairwell over its stairs. Walls whose ends meet share a corner, and walls join cleanly at any angle, where one ends on another (a T) and where two cross. In the editor, its Floor Plan panel draws walls corner by corner or a Room at a time, cuts doors and windows, and drags corners and walls; Bake keeps everything it made as parts."
        }
        ClassName::PlanWall => {
            "Inside a FloorPlan: a straight wall from Start to End on the plan, Height tall and Thickness thick (0 takes the plan's). Its ends join the walls that meet them with a mitre, and its PlanOpenings cut holes in it. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanOpening => {
            "Inside a FloorPlan: a door, window or plain opening cut into its Wall, Width by Height from Sill above the floor, its middle Offset units along the wall. A door gets a frame and Leaves (solid with panels, or Glazed), hung on its Hinge side and standing Open into the room; a window gets a frame, glass split into PanesAcross by PanesUp panes and a ledge outside. The inside is the side its wall closes a room on, unless Flip. A Model stretches a model file over the hole instead. Its parts are made again on every device whenever the plan changes and are never saved. A door opens in Play while IsOpen (players use its prompt unless it's IsLocked); scripts set IsOpen or call Toggle, Close, Lock and Unlock, and hear Opened, Closed, StateChanged and Denied, as on a Mechanism."
        }
        ClassName::PlanRoom => {
            "Inside a FloorPlan: a room, the smallest space the walls close round Point. It lays a floor there under the plan's ground (Floor), and a ceiling under the top of the walls if Ceiling is on, and can paint the walls' faces round it (PaintWalls) and trim them with a Baseboard and a Crown. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanStair => {
            "Inside a FloorPlan: stairs from Start (the middle of the bottom step) up to the floor above, in risers all the same height and none taller than StepHeight. Straight stairs run from Start to End; L and U stairs climb half way along Start to End to a landing and turn (a quarter or half turn, Turn Left or Right seen walking up) for their second flight; a Spiral winds once round a post at Start, its treads reaching out to End. A FloorPlan inside this one is the level above: its floors (and this plan's ceilings) leave a stairwell over the stairs. Its steps are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanRailing => {
            "Inside a FloorPlan: a railing from Start to End on the plan, for a balcony, a porch or round a stairwell: a post at each end (railings that meet share one), balusters at most Spacing apart and a level handrail Height above Base (0: the floor). Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanFence => {
            "Inside a FloorPlan: a fence from Start to End on the plan, round its plot, standing on the ground under it (terrain, or the part it stands on): posts at its ends and evenly between, no more than its Style's bay apart, its rails and its pickets, boards or rails, following the ground or stepping down it (Slope), with a walk or drive Gate if it has one. Fences that meet share the post there. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanRamp => {
            "Inside a FloorPlan: a ramp from Start (the middle of its foot) up to End, Width wide, climbing Rise from Base but never steeper than 1 up in Slope along (12 by default), with a flat rest landing LandingLength long after every MostRise of climb. A line too short for Rise at that slope climbs only what fits. Solid down to the floor, railed on the sides Railing asks. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanColumn => {
            "Inside a FloorPlan: a column standing at Point on the plan, from Base (0: the floor) up to Height (0: as high as the plan's walls), Width across, Round or Square, with a wider base and a cap unless Trim is off. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanBeam => {
            "Inside a FloorPlan: a beam from Start to End on the plan, its top at Top (0: the walls' tops), Depth tall and Width wide, for a porch's header, a span across an open room or ceiling beams. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanSkylight => {
            "Inside a FloorPlan: a skylight in the slope of its gable or hip PlanRoof over Point, Width along the slope's eave and Length up the slope, lined up with that eave. The roof leaves a hole for it, and it has a curb round the hole and glass over it, in the slope's plane. Over no slope (a flat or shed roof, a gable end, past the eaves) it makes nothing. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanChimney => {
            "Inside a FloorPlan: a chimney at Point, up through the roof inside the walls or against the nearest wall outside them; outside the building it stands against the nearest wall from below the ground, wide at its base for a fireplace, with sloped shoulders narrowing to its stack. Its top stands 3 ft over where it comes through the roof and 2 ft over any roof within 10 ft (plus ExtraHeight), with step flashing round it, a cricket on the high side of a wide one, a crown, Corbel courses and Pots or a Cap. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanFixture => {
            "Inside a FloorPlan: a fixture on the outside of its Wall, Offset along it: an electric meter, a hose tap, a dryer vent, an air conditioner's outdoor unit, or a wall lantern or sconce shining a real light (Kind), each built at its real size, its middle Height over the ground (0: its kind's own). Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanCeilingLight => {
            "Inside a FloorPlan: a light on the ceiling over Point (a Flush drum with a frosted diffuser, or a Pendant's bowl shade on its rod, Kind), shining a real, warm light when its Switch says it's on. It hangs under its room's ceiling, or with none under the floor of the level above or the roof (at its walls' top), or under its own Height. Its parts and light are made again on every device whenever the plan changes, and at dusk and dawn, and are never saved."
        }
        ClassName::PlanBay => {
            "Inside a FloorPlan: a bay window standing out from the outside of its Wall, Offset along it: Width across and Depth out, angled, square or bowed (Shape), with a window in each face. It stands on the ground or hangs off the wall on brackets (Base), under a hipped, bell-cast or flat roof of its own or up to the house's soffit (Roof). The wall is opened behind it, so the room runs into it, its floor and ceiling carried in; its walls take the house's cladding, finish and trim, and by default its windows and roofing match the house's. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanBalcony => {
            "Inside a FloorPlan: a balcony standing out from the outside of its Wall at the plan's floor, Offset along it: Width along the wall and Depth out. A cantilevered concrete slab with a drip groove under its edge, a deck hung on steel brackets, or a Juliet rail across the wall with no floor (Kind), railed round its open sides in one of the railing kit's styles (RailingStyle). Put a door in the wall behind it. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanGutter => {
            "Inside a FloorPlan: a gutter placed by hand on the stretch of eaves nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Gutter tool places them). It makes nothing itself: the roof hangs the gutter, with its downspouts from PlanDownspouts."
        }
        ClassName::PlanDownspout => {
            "Inside a FloorPlan: a downspout placed by hand under the gutter nearest Point, for a PlanRoof whose GutterLayout is ByHand (the floor plan panel's Downspout tool places them). It makes nothing itself: the roof runs the pipe down the wall to the ground."
        }
        ClassName::PlanPorch => {
            "Inside a FloorPlan: a porch or patio along the outside of a wall from Start to End, reaching Depth out from the wall's face. Each part can be on or off: a deck at the floor closed in by a skirt down into the ground (or on piers) with steps down from the middle of its front, or a patio laid on the ground (Raised off); a railing; posts at most PostSpacing apart carrying a beam; and a roof (RoofShape shed, flat, gable or hip) from under the main roof's eaves out over the beam with its own gutter and downspouts. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanRoof => {
            "Inside a FloorPlan: a roof over the outside of its walls, whatever their shape, standing on their tops. Its slopes rise Pitch degrees from the walls' outer faces and run on past them by Overhang: Hip slopes in from every wall to hips and ridges (the outline's straight skeleton), Gable leaves the short ends standing and walls them up to the ridge, Shed is one slope from the longest wall with the other walls filled up under it, and Flat is one slab. Gambrel, Mansard, Saltbox, DutchGable, ClippedGable and Pyramid are built the same way as Gable and Hip: some slopes bend (LowerPitch, BreakHeight), some ends stand still only part of the way up, and Height sets the peak's height instead of Pitch. Put it in the top level. Its parts are made again on every device whenever the plan changes and are never saved."
        }
        ClassName::PlanUnderlay => {
            "Inside a FloorPlan: a 2D drawing, such as a DXF floor plan from a CAD program, laid faintly on the plan's ground to trace walls over. File names it in the project; Offset, Rotation and Scale place it on the plan; Opacity and HiddenLayers say what shows. Only the editor draws it (never a game), and wall corners snap to its lines while Snap is on. Floor Plan panel > Underlay imports one."
        }
        ClassName::Sketch => {
            "A sketch (sketch modeling): a flat plane at Position, turned by Orientation, with 2D shapes drawn on it (SketchProfiles) and Extrudes that push them into solids. A shape inside another is a hole through it, and a shape inside that hole is an island again. Draw with AddRectangle, AddCircle, AddPolygon, AddSlot and AddPath, and make solids with Extrude; ToWorld and ToPlane turn points between the sketch and the world. In the editor, New Sketch (the Shape tab) places one on a part's face or the ground, its Sketch panel draws lines and Bezier curves, rectangles, circles, polygons and slots, and Bake keeps the solids as model files."
        }
        ClassName::SketchProfile => {
            "Inside a Sketch: one closed shape: a Rectangle (with round corners when CornerRadius is more than 0), Circle, Polygon, Slot or a Path through the SketchPoints inside it, straight or curved. Shapes inside others are holes."
        }
        ClassName::SketchPoint => {
            "Inside a Path SketchProfile: one corner of the path, in order. Linear points are sharp; Auto and Free points curve (Free through its own Bezier handles)."
        }
        ClassName::Extrude => {
            "Inside a Sketch: a solid made by pushing every closed shape of the sketch Distance off its plane (both ways when Symmetric), its sides leaning in by Taper, with holes right through it. It's a MeshPart named Body, made again on every device whenever the sketch changes and never saved; it collides with its holes left open. With Operation Cut it makes no solid: its shapes are cut out of every sketch solid they reach instead."
        }
        ClassName::Sweep => {
            "Inside a Sketch: a solid made by carrying the sketch's shapes along the Spline in Path, as a handrail, moulding, gutter or trim, its corners mitred or rounded. The shapes are drawn across the path: the sketch's X is the path's right and its Y is up, with the origin on the path, wherever the sketch itself stands. Every outermost shape is swept (shapes inside others are left out). It's a MeshPart named Body, made again on every device whenever the sketch or the spline changes and never saved. Add one with Sketch:Sweep; Sketch:AddMoulding draws a built-in profile to sweep."
        }
        ClassName::Revolve => {
            "Inside a Sketch: a solid made by turning the sketch's outermost shapes Angle degrees round its X or Y axis (through its origin): a column, a baluster, a vase. A shape must keep to one side of the axis. It's a MeshPart named Body, made again on every device whenever the sketch changes and never saved. Add one with Sketch:Revolve."
        }
        ClassName::Loft => {
            "Inside a Sketch: a solid from the sketch's biggest shape to the biggest shape of the Sketch in To, such as a square base rising into a round top. Each shape is resampled to the same number of points and lined up with the other. It's a MeshPart named Body, made again on every device whenever either sketch changes and never saved. Add one with Sketch:Loft."
        }
        ClassName::Guide => {
            "A guide to draw and place against: an endless line through Point along Direction, or a guide point at Point when Direction is zero. The editor's Guide and Angle Guide tools make them, in a Guides folder in the Workspace; the sketch drawing tools snap to them. Saved with the world, shown only while editing, never in a game."
        }
        ClassName::SketchHole => {
            "Inside a Sketch: a round hole drilled at Position, Diameter wide and Depth down into the sketch solids under its plane, plain or with a Counterbore or Countersink head. Add one with Sketch:AddHole or the editor's Hole tool."
        }
        ClassName::DataLayer => {
            "A data layer (roadmap R16): the Instances tagged with its Name (TagService), wherever they are in the tree. The editor's Layers panel shows, hides and locks them together; renaming the layer renames the tag."
        }
        ClassName::VariantSet => {
            "Design options (engineering toolkit M6), inside DataLayerService: its Variants are the choices, and at most one is active (ActiveVariant). Switch with set:Activate(name) or the editor's Layers panel; switching back puts back everything the last one changed."
        }
        ClassName::Variant => {
            "One option of a VariantSet: while it's active, each VariantOverride inside it sets a property, and the data layers it names in ShowLayers and HideLayers are switched on and off."
        }
        ClassName::VariantOverride => {
            "Inside a Variant: while the Variant is active, sets Target's Property to this override's Value attribute (any value an attribute can hold; not an Instance). Its Base attribute keeps what the property was, to put back."
        }
        ClassName::Annotation => {
            "A review pin: a note at Position, about Adornee when it's set, with a Label drawn beside it, its Text, a Status (Open, InProgress, Resolved), a Color, free Metadata and who made it when. The editor's Pin tool makes them in an Annotations folder in the Workspace. Saved with the world and shared in Collaborate like any Instance; shown only while editing, never in a game."
        }
        ClassName::Dimension => {
            "A measured line from Start to End, drawn Offset away from them and labeled with its length in the unit lengths are shown in, or its own Text. The Measure tool's Keep as Dimensions makes them in an Annotations folder in the Workspace. Shown only while editing, never in a game."
        }
        ClassName::TextChatService => {
            "The default chat (Phase 67): a chat window at the bottom left that `/` opens, styled with `ChatService` rules (`ChatService::key` styles the names). SendMessage sends from a ClientScript; on the server, OnIncomingMessage sees every message and returns its text, changed or not, or nil to drop it; DisplaySystemMessage shows a message from the game. MessageReceived fires on each device as a message arrives. ChatEnabled off hides the window."
        }
        ClassName::SoundGroup => {
            "An audio bus: the Sounds whose SoundGroup is it, and the SoundGroups inside it, are mixed together at its Volume, through the sound effects inside it. Put them in SoundService, such as Master with Music and SFX inside."
        }
        ClassName::ReverbSoundEffect => {
            "Inside a Sound or SoundGroup: makes it sound like a room, with DecayTime, Density, DryLevel and WetLevel."
        }
        ClassName::EqualizerSoundEffect => {
            "Inside a Sound or SoundGroup: raises or lowers its lows, mids and highs (LowGain, MidGain, HighGain, around MidRange)."
        }
        ClassName::CompressorSoundEffect => {
            "Inside a Sound or SoundGroup: turns down what's louder than Threshold by Ratio, so loud and quiet sit closer together."
        }
        ClassName::EchoSoundEffect => {
            "Inside a Sound or SoundGroup: repeats it every Delay seconds, each repeat Feedback decibels quieter."
        }
        ClassName::DistortionSoundEffect => {
            "Inside a Sound or SoundGroup: overdrives it, by Level."
        }
        ClassName::PitchShiftSoundEffect => {
            "Inside a Sound or SoundGroup: raises or lowers its pitch by Octave without changing its speed."
        }
        ClassName::LowPassSoundEffect => {
            "Inside a Sound or SoundGroup: lets through only what's below Cutoff, so it sounds muffled, as through a wall or under a pause menu."
        }
        ClassName::HighPassSoundEffect => {
            "Inside a Sound or SoundGroup: lets through only what's above Cutoff, so it sounds thin, as through a radio."
        }
        ClassName::GraphicsVolume => {
            "A Part that changes the look while the camera is inside it, fading in over BlendDistance units outside it and out again on leaving. The effects inside it replace that part of the world's look: a ColorCorrectionEffect, an ExposureEffect, a FogEffect, an Atmosphere (the sky, the sun's color and height fog) or a BloomEffect; what it doesn't hold stays as it is. Where volumes overlap, the higher Priority wins. Invisible, anchored and walked through (CanCollide off) by default. Everything a Part has, and Enabled, BlendDistance and Priority."
        }
        ClassName::WeatherVolume => {
            "A Part that sets the weather inside its box by hand, wherever the camera is: whether rain and snow fall there (Precipitation), how much of the world's snow lies (Snow) and how wet surfaces are (Wetness), in place of the shelter the engine finds from roofs. As made it's a shelter, for an interior or under an overhang: no drops, dry and bare. Turn the three up to let the weather into an open shed or deepen a snowdrift. It does nothing without a Weather in Lighting. Where volumes overlap, the higher Priority wins; the 8 nearest the camera are drawn. Invisible, anchored and walked through (CanCollide off) by default. Everything a Part has, and Enabled, Precipitation, Snow, Wetness, BlendDistance and Priority."
        }
        ClassName::WaterVolume => {
            "A Part full of water to its top: drawn as water (WaterColor, the waves), and the water things float in and characters swim in, on every device and on the server. FluidDensity is the water's density in parts' units (1, fresh water's: Wood floats, Metal sinks, Plastic hovers), FluidDrag and FluidAngularDrag slow what moves in it, WaterCurrent makes it flow, Buoyancy and Swimmable switch floating and swimming off. Always a box, whatever its Shape; turned, it's full to its highest face. Where waters overlap the higher Priority wins (a Terrain's water is 0), then the higher surface. `workspace:GetWaterAt(position)` answers where the water is. Anchored and walked through (CanCollide off) by default. Everything a Part has, and the rest above."
        }
        ClassName::ExposureEffect => {
            "Inside a GraphicsVolume: the exposure while the camera is in the volume, in place of Lighting's Exposure."
        }
        ClassName::FogEffect => {
            "Inside a GraphicsVolume: distance fog from Start to End units in Color while the camera is in the volume, in place of the world's fog. With a Density above 0, dust or mist filling the volume's box instead, seen from anywhere and lit by the sun (shafts of light through windows and gaps); with Interior on, the volume clears the outdoor fog inside it."
        }
        ClassName::BloomEffect => {
            "Inside a GraphicsVolume: how bright light blooms while the camera is in the volume, in place of Lighting's BloomIntensity and BloomThreshold."
        }
        ClassName::ReverbZone => {
            "A Part the camera walks into: while the camera is inside it, its ReverbType blends onto every spatial Sound over FadeTime seconds, and out again on leaving. Where zones overlap, the smallest wins. Anchored, mostly see-through and walked through (CanCollide off) by default. Everything a Part has, and ReverbType and FadeTime."
        }
        ClassName::Team => {
            "A side players can be on, in Teams. Its players spawn on SpawnPoints of its TeamColor; players joining go on the AutoAssignable team with the fewest players. `GetPlayers` lists them."
        }
        ClassName::SpawnLocation => {
            "A Part characters spawn on: a player's character goes on top of an Enabled SpawnPoint of their team's TeamColor (or a Neutral one when the team has none), chosen at random. With none, it goes at the origin and Output warns. Anchored and 12 × 1 × 12 by default. Everything a Part has, and Enabled, Neutral, TeamColor and Duration."
        }
        ClassName::ForceField => {
            "Keeps the Health of the Model it's in from losing any: TakeDamage, DamageZones and falls do nothing. A SpawnPoint puts one in each character it spawns, for its Duration seconds."
        }
        ClassName::StarterPlayerScripts => {
            "Holds the ClientScripts (`scripts/*.client.lua`), which run on the player's side."
        }
        ClassName::Part => "A solid shape in the world.",
        ClassName::Seat => {
            "A Part that characters sit on. A character that touches it while it's empty and not Disabled sits down: it's welded to the seat (so it rides along on a moving cart), plays its Animator's `Sit` state if there is one, and ignores move keys. Jump stands it up in front of the seat. Everything a Part has, and Occupant, Disabled and SeatOffset."
        }
        ClassName::VehicleSeat => {
            "A Seat that drives the car it's welded into: the body made of every part welded to it, the chassis. While someone sits on it, the Move action sets Throttle and Steer, and the camera follows the car until they get out with Jump. The car rides on the VehicleWheels parented to its parts. Everything a Seat has, and MaxSpeed, Torque, TurnSpeed, SteerAngle, Throttle, Steer and HandBrake."
        }
        ClassName::FaceControls => {
            "The face of the MeshPart it's in: one number property per standard facial control, 0 to 1 (Blink_Left, Brow_Raise_Left, Mouth_Smile_Left, Jaw_Open …). After the Animator and before drawing, its face profile turns them into the model's blend shape weights and turns its eye and jaw bones. Scripts and TweenService animate a face by setting these properties."
        }
        ClassName::IKControl => {
            "Inverse kinematics during the game, for the skinned MeshPart it's in (or its Animator). After the Animator and before drawing, it turns the bones from ChainRoot down to EndEffector toward its Target, by its Type. Weight and Enabled fade in and out over SmoothTime."
        }
        ClassName::Ragdoll => {
            "A ragdoll for the skinned MeshPart it's in: a capsule Part per main bone, named after the bone, and a BallSocketConstraint per joint, which Build (in its Properties) makes from the skeleton with a humanoid preset's limits. While Enabled, physics moves the capsules and they pose the bones; otherwise they follow the animation and physics leaves them out."
        }
        ClassName::Health => {
            "How much a Model can take: Health out of MaxHealth, put in any Model. TakeDamage, DamageZones and falls (with FallDamage on) lower it; Heal and regeneration (RegenRate, after RegenDelay seconds without damage) raise it. At 0 it fires Died once and the Model is left for scripts to handle."
        }
        ClassName::ProximityPrompt => {
            "A prompt to do something, under a part or an Attachment. When the player character is within MaxActivationDistance (and, with RequiresLineOfSight, nothing solid is between them), the nearest prompt for its Action shows ActionText · ObjectText over it with the bound key or controller button, and holding that action for HoldDuration seconds fires Triggered. Styled in CSS as `InteractPrompt`, with `::key` and `::ring`."
        }
        ClassName::PromptStyle => {
            "How InteractPrompts look: a template to adjust in the Properties panel, no CSS needed. The first PromptStyle in the game styles every prompt that doesn't name its own in its PromptStyle property, floor plan doors' and windows' prompts included. Size scales the whole prompt, Placement and Offset set where it shows, ShowBackground and ShowObjectText what it shows, and the colours its box, text, key and hold ring. Put it anywhere, such as in StarterGui; a project's CSS (`InteractPrompt` rules) still wins over it."
        }
        ClassName::Fighter => {
            "Inside a character's Model: makes it fight hand to hand. ControlledBy Player: Primary attacks (hold it for a heavy attack) and Block holds the guard up. ControlledBy Computer: it fights by itself as an enemy, as well as its Skill says. Scripts call Attack, HeavyAttack and Block. Attacks play the Animator states of its Moveset over the state machine, turn to the nearest opponent ahead (AutoTarget) and land where the striking hand, foot or blade touches another character with a Health. A blow deals its damage (times DamageScale), holds both still for an instant and makes the other flinch, stagger or fall by its weight; a guard raised in time parries it. Fires AttackStarted, Hit, Blocked, Parried and KnockedOut."
        }
        ClassName::Mechanism => {
            "Inside a part or a Model: makes it a working door, drawer, lid, hatch, valve or shutter. It turns around (Motion Hinge) or slides along (Slide) its Pivot Attachment's X axis by OpenAmount while IsOpen, over OpenTime seconds, from where its parts were placed (closed, unless the editor left it open). IsLocked keeps it as it is (a player holding its KeyItem unlocks it), and one that NeedsPower only moves while IsPowered. With Interactive, players open and close it with its Prompt. The server moves the parts, so every player sees the same; scripts call Open, Close, Toggle, Lock and Unlock and hear Opened, Closed, StateChanged and Denied. Its parts should be Anchored."
        }
        ClassName::MovingPlatform => {
            "Inside a part: moves the part (and the parts welded to it) from where it stands to its End and back during Play, at Speed, waiting Wait seconds at each end. The server moves it, so every player sees the same, and characters standing on it ride along, even through a slow frame. The End part is hidden during Play. Insert > Moving Platform makes a platform and a see-through End to drag where it should go."
        }
        ClassName::Pickup => {
            "Inside a part: makes it something players collect by walking into it, such as a coin. The server decides who gets it, so two players can't take one: the first player whose character touches the part gets Amount added to their Stat (a number in their leaderstats, which the leaderboard shows), the part hides, its ParticleEmitters give off a sparkle and Collected fires. With a RespawnTime it comes back after that many seconds. A Counter on a Screen shows the count."
        }
        ClassName::TitleScreen => {
            "Inside a Screen: makes it the game's title screen. As the game starts each player sees it, with Title, Subtitle and a Start button (ButtonText), and with HoldPlayer they can't move and nothing hurts them until they press Start: a click or a tap on the button, Enter, or a controller's A or Start. Then it hides on their device and Started fires on the server with that Player. Scripts call Show and Hide on the player's device."
        }
        ClassName::GameResult => {
            "Inside a Screen: makes it the game's Win or Lose screen. The server decides: a player wins when WinWhen says (they knock out the enemies, a Counter's goal is reached by them, or they touch WinPart) and loses when their Health runs out (LoseWhen). The winner sees WinText, everyone else who won, a player who lost LoseText, and they're held still while it shows. Play again (a click, a tap, Enter, or a controller's A or Start) starts the whole game over once the round is over: everything in the Workspace as it started, the enemies fresh, coins back, counts at 0, and every player on a SpawnPoint. Scripts on the server call Win and Lose, and hear Won and Lost."
        }
        ClassName::Counter => {
            "A text label that counts a player stat, such as the Coins Pickups add to, as \"Coins 3 / 10\". The server works out its Total (every Pickup of its Stat, or GoalNumber) and who reaches it first (ReachedBy, firing GoalReached); each player's device shows their own count, then Message to the player who reached the goal and who did to everyone else. It's styled like a TextLabel."
        }
        ClassName::ClickDetector => {
            "Makes the part it's in clickable. Pointing at the part from within MaxActivationDistance fires MouseHoverEnter and shows CursorIcon; a left click fires MouseClick and a right click RightMouseClick. Clicks the game UI takes don't count."
        }
        ClassName::Tool => {
            "Something a character carries: a Model of parts with a Handle. Touching a dropped Tool puts it in the character's Inventory, if there's room; equipping it holds its Grip in the right hand (a skinned character's right hand bone, a part named RightHand, or beside the body). Activated fires on the Primary action while it's in hand. Drop with the Drop action (Backspace, or Y) or tool:Drop()."
        }
        ClassName::Inventory => {
            "The Tools a character carries, put in the character's Model: up to Capacity Tools as its children, in hotbar order, and Equipped, the one in hand. The default hotbar shows them; number keys, the mouse wheel (while one is in hand) and the controller bumpers pick one. Styled in CSS as `Inventory` (the bar), `Tool` (each slot, `Tool:checked` in hand) and `Tool::key` (its number). Save slots keep it with the world."
        }
        ClassName::ItemContainer => {
            "Holds items as records, not Instances (a player's backpack, a chest): up to Slots records and MaxWeight, of the category Accepts. Scripts change them with ItemService (Give, Take, Move, Split, Swap); both sides read them with ItemService:GetItems. Save slots keep them with the world."
        }
        ClassName::Humanoid => {
            "One front for a character, in its Model. It finds the Model's character controller, Health, Inventory and Animator, making each one that's missing during Play, and its WalkSpeed, RunSpeed, JumpHeight, Sit, PlatformStand, AutoRotate and MoveDirection are the controller's, and Health, MaxHealth, DisplayName and HealthDisplayDistance the Health's: there's one value, so the pieces work the same with or without it. It stores only BreakJointsOnDeath and RagdollOnDeath. Its Animator plays its Idle, Walk, Run, Jump and Fall states, if it has them."
        }
        ClassName::HumanoidDescription => {
            "A character's look as data: its base model, body and face values, what it wears and its material values. Data is the text of a character file (`*.character.json`, as Character Studio saves it) and Base its base model's ID. Avatar:ApplyDescription makes a character look like it. The one inside an Avatar is what that character has applied; it's applied again when the world is loaded or replicated, so every device builds the character's meshes itself."
        }
        ClassName::DamageZone => {
            "A Part that hurts: every Health whose Model has a part inside it loses DamagePerSecond a second, with the zone as the source. Anchored, half see-through and walked through (CanCollide off) by default. Everything a Part has, and DamagePerSecond."
        }
        ClassName::UnionOperation => {
            "Parts combined into one solid by Union or Intersect (Shape › Combine), or by `UnionAsync`, `SubtractAsync` or `IntersectAsync`. Drawn and collided as its model, which the editor saves as `<name>.union.glb` in `assets/models`; each face keeps the color and material of the part it came from unless UsePartColor is on. The editor keeps the parts it was made of inside it, hidden, so Separate can give them back."
        }
        ClassName::GroupedParts => {
            "The parts a MeshPart made by Group as Mesh (Shape › Combine) was made of, kept inside it for Ungroup Mesh. Like a UnionPart's parts, everything inside it is out of the world: not drawn, colliding or hit by raycasts. The Explorer lists them, dimmed, so they can be looked at."
        }
        ClassName::NegateOperation => {
            "A part made negative by Negate (Shape › Combine): shown pink and see-through, and when it's unioned with other parts it cuts itself out of them, as a doorway out of a wall. A Part, a MeshPart or a union can be negated (a MeshPart or union is cut as its model, MeshId, and kept inside it); negate it again to turn it back into what it was. Everything a Part has."
        }
        ClassName::Fracture => {
            "Breaks the Part or MeshPart it's in into pieces. Generate (in its Properties) cuts the part into Pieces convex pieces by Seed and Pattern and saves them as `<name>.fracture.glb`, with which pieces touch in `<name>.fracture.json`. During Play, something hitting the part faster than Threshold, or `Shatter`, replaces the part with its pieces, which fly from the point and fade out after DebrisLifetime. In Progressive DamageMode it breaks a little at a time instead: hits damage the pieces near them, and only what breaks off or loses its support falls."
        }
        ClassName::VehicleWheel => {
            "A wheel of the car whose part it's parented to: a spring and a ray to the ground, so no wheel collider touches it. Position and Orientation are relative to the part, as an Attachment's. Not drawn; its WheelPart is moved to it."
        }
        ClassName::MeshPart => {
            "A solid 3D model imported from a glTF or FBX file, drawn with the file's own materials (or its SurfaceAppearances'). It collides as the model's convex hull."
        }
        ClassName::Script => "Lua code that runs on the server, from a `.server.lua` file.",
        ClassName::LocalScript => {
            "Lua code that runs on the player's side (input, camera), from a `.client.lua` file."
        }
        ClassName::ModuleScript => {
            "Lua code that scripts load with `require`, from a `.module.lua` file. It runs once per side and returns one value."
        }
        ClassName::RemoteEvent => {
            "Carries messages between Scripts and ClientScripts. Keep it in SharedStorage."
        }
        ClassName::RemoteFunction => {
            "Asks the server and waits for the answer: a ClientScript's `InvokeServer(...)` pauses until the server's `OnServerInvoke` returns, and returns what it returned. An error there is raised in the ClientScript. Keep it in SharedStorage."
        }
        ClassName::BindableEvent => {
            "An event scripts on the same side fire for each other: `Fire(...)` fires `Event` with the same values. It doesn't cross between Scripts and ClientScripts."
        }
        ClassName::BindableFunction => {
            "A function scripts on the same side call for each other: `Invoke(...)` calls `OnInvoke` and returns what it returns. It doesn't cross between Scripts and ClientScripts."
        }
        ClassName::Player => "Someone playing the game, in Players. Made when they join.",
        ClassName::Model => "Groups the parts of one thing, such as a car or a house.",
        ClassName::Folder => "Groups Instances to keep the tree tidy. Has no effect on the game.",
        ClassName::SurfaceAppearance => {
            "Texture maps for a Part, or for one material of a MeshPart (named by MaterialName, in place of the file's own). Delete it to go back to the part's Color and Material, or the file's maps."
        }
        ClassName::ScreenGui => "The on-screen UI root, usually inside the World.",
        ClassName::Frame => "A rectangular UI element that can contain other UI elements.",
        ClassName::TextLabel => "A UI element that displays text.",
        ClassName::TextButton => {
            "A clickable UI element. Text and Image can each be empty; both filled shows an icon and a label. Fires Activated when clicked. The old name Button still loads."
        }
        ClassName::ImageLabel => {
            "A UI element that displays an image from the project. It is not clickable."
        }
        ClassName::TextBox => {
            "A box the player can type in. MultiLine off (the default): Enter finishes. MultiLine on: Enter is a new line and clicking away finishes. Fires FocusLost."
        }
        ClassName::PageLayout => {
            "Shows one child Panel at a time, chosen by CurrentPage (the Panel's Name). Other children, such as a title, stay visible."
        }
        ClassName::Table => {
            "Lays its children out as equal cells, left to right then top to bottom. Columns is how many cells share a row."
        }
        ClassName::ScrollingFrame => {
            "A Panel that scrolls: its children sit on a canvas (CanvasSize) bigger than the frame, moved by CanvasPosition with the wheel, its scroll bars or a drag. Only what's inside the frame shows and takes clicks."
        }
        ClassName::Slider => {
            "A track with a thumb: drag it, or click the track, to pick a number from MinValue to MaxValue (in Steps). Its parts are drawn, not child Instances, and styled with ::track, ::fill and ::thumb."
        }
        ClassName::Toggle => {
            "An on/off switch or checkbox: a click flips its Value. Its parts are drawn and styled with ::track, ::thumb and ::check, and :checked styles it while it's on."
        }
        ClassName::Dropdown => {
            "A box showing its chosen Value. A click opens a list of its Options, drawn over everything else, which scrolls when long; picking one sets Value, and a click outside closes it. Style the list with ::list and each row with ::option."
        }
        ClassName::ProgressBar => {
            "A bar filled as far as Value is from MinValue to MaxValue, for health, loading and the like. Display only; style the filled part with ::fill."
        }
        ClassName::ItemGrid => {
            "The slots of an ItemContainer, drawn from this device's item records: each record's icon (or name), count and durability, or an equipment container's named slots. Items are dragged between grids. Style a cell with ::slot (its border takes the --rarity-<rarity> color), the count with ::count and the durability bar with ::fill."
        }
        ClassName::BillboardGui => {
            "UI that floats in the world, parented to a Part or MeshPart and drawn on the screen UI overlay. Size is on-screen; UnitsOffset moves it in world units."
        }
        ClassName::Sound => {
            "A sound effect or music track that scripts can play. Spatial sounds sit on a part and get quieter with distance from the camera."
        }
        ClassName::PointLight => {
            "A light that shines in all directions from just above its parent part. Anywhere else (in the World, a Model or a Folder) it needs no part: it shines from its own Position, as in Unreal, and the editor shows it as an icon you can drag."
        }
        ClassName::SpotLight => {
            "A light that shines in a cone from just above its parent part. Anywhere else it needs no part: it shines from its own Position, its Direction turned by its Orientation, and the editor shows it as an icon you can drag."
        }
        ClassName::RectLight => {
            "A light that shines from a rectangle Width by Height units, out of its front only, like a window or a softbox: on the side of its parent part its Direction points out of, or anywhere else from its own Position, turned by its Orientation (the editor shows it as an icon you can drag)."
        }
        ClassName::ReflectionProbe => {
            "Inside a Part: shiny surfaces in the part's box reflect the world as the editor baked it from the part's middle (Lighting > Bake Probes), lined up with the box's walls, in place of the sky. Overlapping probes blend, the smaller one winning, and each fades into what's around it over its BlendDistance. Changing the world doesn't change a bake until it's baked again. Drawn at Medium reflection quality and above."
        }
        ClassName::LightProbeVolume => {
            "Inside a Part: a grid of light probes filling the part's box, baked in the editor (Lighting > Bake Probes) with the light from the sun, lamps and sky and what it bounces off. Everything in the box, still or moving, is lit by the probes around it in place of the sky's even light, so a part beside a red wall picks up its red. Overlapping volumes blend, the smaller one winning, and each fades into what's around it over its BlendDistance. Changing the world doesn't change a bake until it's baked again; the Explorer warns when it's out of date."
        }
        ClassName::Atmosphere => {
            "Inside Lighting: the sky is drawn as sunlight scattered by air in place of the sky colors: blue by day, red and orange toward sunset, dark and starry at night as ClockTime goes round. The air also colors the sun's light and lights and is reflected by parts. Far parts fade into its fog, the sky's color around the horizon, thickest low down; at Ultra graphics the fog shows the sun's shadows (sun shafts) and lamps' light. Lighting's own FogStart and FogEnd aren't used while it's there. A SkyImage is still drawn in its place, but the sun's light is colored by the air."
        }
        ClassName::Clouds => {
            "Inside Lighting: a layer of cloud high in the sky (800 to 1200 units up), lit by the sun and sky, whose shadows fall on the world beneath. They drift at their own Speed toward their Direction, and world.GlobalWind carries them too; their shadows move with them. The player's graphics settings choose how finely it's drawn (UserGameSettings.CloudQuality); at Low it's a flat sheet."
        }
        ClassName::Weather => {
            "Inside Lighting: rain or snow falling around the camera, and how wet and snow-covered surfaces are (parts, models and terrain). Wet surfaces are darker and glossier; snow covers the tops of things but not walls. world.GlobalWind blows the rain and snow. Every change eases in over TransitionTime. With Precipitation None and no Wetness or SnowCover it costs nothing."
        }
        ClassName::Season => {
            "Inside Lighting: the time of year. Through autumn a tree's leaves turn yellow, orange or red cluster by cluster and fall, until in winter only a few brown ones hang on; in spring they come in light and fresh. Low plants and grass dry to straw in late summer and autumn. Only trees with foliage data (Tree Studio's) drop their leaves; other leaves only change color, and evergreen ones (needles, ivy, holly) neither. The first in Lighting is used; without one, or in the middle of Summer, nothing changes. Ray traced shadows, AO and GI still see the leaves that have fallen."
        }
        ClassName::Climate => {
            "Inside Lighting: the climate. During Play it runs a calendar through Spring, Summer, Autumn and Winter (its Biome's, or a ClimateSeason's for each season that has one), a temperature that rises by day, falls by night and moves with passing cold and warm fronts, and seeded storms whose rain, sleet or snow follows the temperature. It drives Lighting's Weather and Season (making them if there are none), Lighting's ClockTime (DrivesClock), the Clouds (DrivesClouds) and the World's GlobalWind (DrivesWind). The same Seed gives the same year every time; 0 picks a new one each Play. The first in Lighting is used; it does nothing outside Play."
        }
        ClassName::ClimateSeason => {
            "Inside a Climate: one season's own length, temperatures and storms, in place of the Climate's Biome's for that season. Climate:ApplyBiome rewrites it with the biome's values."
        }
        ClassName::Weathering => {
            "Ages what it's in: moss and damp near the ground and on what faces up, rust on metal, peeling paint and grime streaked down walls. Put it in a Model, Folder, FloorPlan or part for that alone, or in Lighting for the whole world; the nearest one wins."
        }
        ClassName::ColorCorrectionEffect => {
            "Inside Lighting: changes the colors of the finished picture, after tone mapping. Brightness, Contrast, Saturation and TintColor come first, then the LookupTable, Posterize and the Palette. Several in Lighting add up (their tints multiply). Inside a GraphicsVolume, those in the volume replace Lighting's while the camera is there."
        }
        ClassName::DepthOfFieldEffect => {
            "Inside Lighting: blurs what's nearer or farther than the distance in focus, as a camera's lens does: sharp from FocusDistance - InFocusRadius to FocusDistance + InFocusRadius units away, blurring toward the camera by NearIntensity and away from it by FarIntensity. The first enabled one in Lighting is used. The player's graphics settings choose how finely it's drawn (UserGameSettings.DepthOfField); it's off at Low."
        }
        ClassName::VignetteEffect => {
            "Inside Lighting: darkens the picture toward its corners, or tints them with its Color. The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.Vignette)."
        }
        ClassName::FilmGrainEffect => {
            "Inside Lighting: moving noise over the picture, as on film, changing every frame. The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.FilmGrain)."
        }
        ClassName::ChromaticAberrationEffect => {
            "Inside Lighting: red and blue drift apart toward the picture's edges, as through a cheap lens. The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.ChromaticAberration)."
        }
        ClassName::SharpenEffect => {
            "Inside Lighting: makes the edges between colors crisper (useful with a render scale below 100%). The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.Sharpen)."
        }
        ClassName::SunRaysEffect => {
            "Inside Lighting: shafts of light streaming from the sun past whatever is in front of it, such as bright sky between leaves or a window, worked out on screen from what's drawn (so they show only while the sun is in or near the view). The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.SunRays)."
        }
        ClassName::LensFlareEffect => {
            "Inside Lighting: the sun and bright lamps leave a row of tinted ghosts and a halo ring mirrored across the middle of the picture, as light bouncing inside a camera's lens does, and can light up smudges on the lens (Dirt). Drawn from the bloom, so it shows only with bloom on and only around what's brighter than the bloom's threshold. The first enabled one in Lighting is used; off at Low graphics (UserGameSettings.LensFlare)."
        }
        ClassName::MotionBlurEffect => {
            "Inside Lighting: streaks what moves across the view along its motion, as a camera's shutter does: parts that move, posed characters, and everything when the camera moves (CameraBlur 0 streaks only what moves in the world). What moves with the camera stays sharp. The first enabled one in Lighting is used. The player's graphics settings choose how finely it's drawn (UserGameSettings.MotionBlur); it's off at Low."
        }
        ClassName::OutlineEffect => {
            "Inside Lighting: lines drawn along the edges of everything solid, around each silhouette and along creases where a surface turns sharply, found on screen from what's drawn, so no part needs any setup. A material file's outline draws a line around its own parts instead (see docs/rendering/stylized.md)."
        }
        ClassName::ParticleEmitter => {
            "Gives off particles (sparks, smoke, fire, stars...) from inside its parent part, shown in the editor and the game."
        }
        ClassName::Animator => {
            "Inside a Part, MeshPart, Model, Screen or UI element: plays animation on its parent while the game runs: its state machine, if it has one, and the AnimationTracks loaded with LoadAnimation."
        }
        ClassName::Animation => {
            "Points at a clip (`*.anim.json`). Load it with `animator:LoadAnimation(animation)` to play it, or tick AutoPlay to play it when the game starts."
        }
        ClassName::AnimationTrack => {
            "One Animation loaded on an Animator, from `animator:LoadAnimation(animation)`: play, stop and blend it over the state machine."
        }
        ClassName::Sequence => {
            "Plays a cutscene: a `*.sequence.json` file made in the editor's Sequencer tab, with camera cuts, keyed properties, clips on Animators, Sounds, events, fades, letterbox bars, subtitles from the string table and levels added for a while. Play, Pause and Stop it; EventReached fires as it passes each event and Completed once at its end. With Skippable, the Menu action jumps it to its end; with LockPlayerInput, the player can't move or use the game's input while it plays."
        }
        ClassName::Spline => {
            "A curve through its SplinePoint children, in order (and back to the first when Closed), for SplineFollowers to move parts along, NavigationAgents to patrol and the Sequencer's camera to ride. Measure it with Length, GetPositionAt, GetTransformAt and GetClosestDistance. Drawn in the editor, never in the game: click it with Select to edit its points."
        }
        ClassName::SplinePoint => {
            "One point of the Spline it's in: where the curve passes (Position), and how it bends there (TangentMode, InTangent and OutTangent)."
        }
        ClassName::Ability => {
            "Something a character can do, in its Model or its Player: a Fireball, a dash, a heal. Activating it (its ActivationKey, or Activate) spends CostAmount of its holder's CostAttribute and starts its Cooldown, unless its holder has one of BlockedByTags; while active it gives GrantsTags. It only activates on the server, which checks again whatever a player's device says. The ability bar shows the player's abilities with their cooldowns."
        }
        ClassName::Effect => {
            "A change to the Model it's in: to an attribute, or a Health or Avatar property. It's instant, lasts Duration seconds, or repeats every Period (poison, a heal over time); it adds or multiplies, stacks to MaxStacks, and gives GrantsTags while active. Removing it undoes a lasting change. Keep templates out of Models (in SharedStorage, ServerStorage or an Ability) and put copies on with `model:ApplyEffect(effect)`."
        }
        ClassName::SplineFollower => {
            "Moves the Part (with the parts welded to it) or the Model it's parented to along its Spline at Speed during Play: moving platforms, trains and gondolas. It starts at the point of the curve nearest where its parent is, and Loops, PingPongs or stops Once at the end, firing Reached. Characters standing on what it moves ride along."
        }
        ClassName::SplineMesh => {
            "Inside a Spline: bends the model MeshId names along the curve, repeated to fill it with no gaps, for roads, pipes, fences and rails. Its pieces are anchored MeshParts that collide as their bent shapes, made again whenever the spline or its settings change and when the game starts; they're its children, but never saved (Bake in the editor keeps them)."
        }
        ClassName::Hedge => {
            "Inside a Spline: a clipped hedge grown along the curve, Height tall and Width wide, its foot on the ground under it so it climbs a slope, full and closed at the spline's sharp corners and capped at its ends. Its pieces are anchored MeshParts about 10 units long with simpler copies for distance, made again whenever the spline, its settings or the ground change and when the game starts; they're its children, but never saved."
        }
        ClassName::SplineScatter => {
            "Inside a Spline: places the models Models names along the curve every Spacing units, or inside a Closed spline at Density, each turned, scaled and moved at random from Seed and stood on the surface below (none where it's steeper than MaxSlope). What it places is made again whenever the spline or its settings change and when the game starts; it's its children, but never saved (Bake in the editor keeps it)."
        }
        ClassName::Decal => {
            "Inside a part: a picture (Texture) on one of its faces (Face), tinted by Color and faded by Transparency. It's stretched across the face, or repeated every UnitsPerTileU by UnitsPerTileV units. It shows at every graphics quality."
        }
        ClassName::ProjectedDecal => {
            "A box that lays its picture (Texture) onto whatever solid surfaces are inside it, following their shape: bullet holes, puddles, road markings and dirt. The picture faces the box's front (its Transform's LookVector, -Z), and fades from surfaces turned away from it past half of FadeAngle. With IgnoreCharacters on, characters walking through it stay bare. It isn't drawn at the Low graphics quality, and higher qualities draw more of them, further away. world:SpawnDecal places ones that fade out."
        }
        ClassName::Terrain => {
            "A landscape: a heightfield shaped in the editor's Terrain Studio, drawn with its TerrainLayers and colliding as its ground. Position is the middle of its footprint at the bottom of its height range; Size is its width, height range and length."
        }
        ClassName::TerrainLayer => {
            "Inside a Terrain: one material it's painted with (a tint, texture maps and tiling), and an optional rule that lays it down by height and slope."
        }
        ClassName::SurfacePaint => {
            "Paint on the part it's inside: its PaintLayers (up to 7, such as brick, plaster or moss) blended over the part's own look wherever they're painted, with soft edges. In a floor plan wall (PlanWall) it paints the whole wall, every piece round its doors and windows, and stays as the plan makes them again. Paint it in the Scene view with the Paint Surfaces brush, or from a script with PaintAt, Fill and Clear. The paint is kept in units on the part's sides (Detail texels per unit), so even a plain wall gets fine detail, and resizing the part doesn't stretch it."
        }
        ClassName::PaintLayer => {
            "Inside a SurfacePaint: one material it paints with (a built-in Material, a material file or your own texture maps, with a tint and tiling). The first PaintLayer is layer 1, the next layer 2, and so on."
        }
        ClassName::ThirdPersonController => {
            "Walks, runs, jumps and crouches the character model it is parented to, kinematically, up slopes and steps within its limits, and owns the camera during Play: behind the character, zoomed with the mouse wheel. Movement is \"Walk\", \"Run\", \"Crouch\" or a custom mode that scripts move. It is not a physics body: tuning its speeds and limits does not change how other parts fall."
        }
        ClassName::FirstPersonController => {
            "Moves the character model it is parented to just like a ThirdPersonController, with the camera at the character's eyes during Play, looking where the player looks. A character has one controller or the other."
        }
        ClassName::NavigationAgent => {
            "Walks the Model or Part it is parented to during Play: along the navigation mesh to its Destination, round walls and gaps, or straight at its Velocity. It sees and hears every player's character within its SightRange, SightAngle and HearingRange, and fires PlayerSensed with the Player. Its BehaviorTree, if it has one, decides where it walks, and chases the nearest character it senses. It is not a physics body. View > Overlays > Agent Paths draws the path it is walking."
        }
        ClassName::IntValue => {
            "Holds one whole number in Value (other numbers are rounded). Its `Changed` fires with the new value."
        }
        ClassName::NumberValue => {
            "Holds one number in Value. Its `Changed` fires with the new value."
        }
        ClassName::StringValue => {
            "Holds one string in Value. Its `Changed` fires with the new value."
        }
        ClassName::BoolValue => {
            "Holds one boolean in Value. Its `Changed` fires with the new value."
        }
        ClassName::Vector3Value => {
            "Holds one Vector3 in Value. Its `Changed` fires with the new value."
        }
        ClassName::Color3Value => {
            "Holds one Color in Value. Its `Changed` fires with the new value."
        }
        ClassName::CFrameValue => {
            "Holds one Transform in Value. Its `Changed` fires with the new value."
        }
        ClassName::ObjectValue => {
            "Points at another Instance in Value, or nil. Its `Changed` fires with the new value. `Clone` points a copy at the same place inside the copy; saving keeps the path of names to it."
        }
        ClassName::Camera => {
            "A view of the world. `world.CurrentCamera` (ClientScripts only) is the one the player sees through: its `CameraType` says who moves it, and it turns screen points into rays and back. Camera objects placed in the world are named viewpoints (shown as icons in the editor, not drawn in the game): `world.CurrentCamera = world.Overlook` looks through one, following it as it moves or tweens, and `world.CurrentCamera = nil` comes back. Sequences cut between them."
        }
        ClassName::Attachment => {
            "A point and a direction on the part it's parented to, for things that need a spot on a part. `Position` and `Orientation` (and `Transform`) are relative to the part, so it moves with it; `WorldTransform`, `WorldPosition` and `WorldOrientation` are where it is in the world. `Axis` and `SecondaryAxis` are the ways its X and Y point on the part (`WorldAxis` and `WorldSecondaryAxis` in the world). Not drawn in the game; the editor shows it as a small gizmo."
        }
        ClassName::WeldConstraint => {
            "Holds `Part0` and `Part1` together where they were when it was made (or enabled). Parts welded together move as one body, an assembly: they fall and tumble together, and an anchored part anchors the whole assembly. `part:GetConnectedParts()` and `part:GetRootPart()` follow welds. Setting a welded part's Position or Transform moves that part alone, and the weld holds it where it lands."
        }
        ClassName::HingeConstraint => {
            "Joins two parts at their attachments so Attachment1's part turns around Attachment0's X axis (its `Axis`), like a door or a wheel. LimitsEnabled keeps it between LowerAngle and UpperAngle; ActuatorType Motor spins it at AngularVelocity, Servo turns it to TargetAngle and holds it, Spring pulls it back toward TargetAngle (a self-closing door); with no actuator, AngularFriction keeps it where it's left. `CurrentAngle` (read-only) is how far it's turned, in degrees."
        }
        ClassName::BallSocketConstraint => {
            "Holds two attachments together and lets them turn any way, like a shoulder or a pendulum. LimitsEnabled keeps Attachment1's axis within UpperAngle of Attachment0's, or SwingLimitsEnabled within an angle each way; TwistLimitsEnabled limits twisting around it, and AngularDamping slows its turning."
        }
        ClassName::PrismaticConstraint => {
            "Lets Attachment1's part slide along Attachment0's X axis only, like a drawer or a piston. LimitsEnabled keeps it between LowerLimit and UpperLimit; ActuatorType Motor slides it at Velocity, Servo to TargetPosition, Spring pulls it back toward TargetPosition; with no actuator, Friction keeps it where it's left. `CurrentPosition` (read-only) is how far along it is, in units. Visible draws a piston: a rod in a barrel as long as its travel."
        }
        ClassName::CylindricalConstraint => {
            "Lets Attachment1's part slide along and turn around Attachment0's X axis, like a drill or a screw. It has a prismatic constraint's limits and actuator for sliding and a hinge's (AngularLimitsEnabled, AngularActuatorType) for turning. `CurrentPosition` and `CurrentAngle` are read-only."
        }
        ClassName::SpringConstraint => {
            "Pulls or pushes its attachments toward FreeLength apart with Stiffness, slowed by Damping, never shorter than MinLength or longer than MaxLength. `CurrentLength` (read-only) is how far apart they are. Visible draws a coil."
        }
        ClassName::RopeConstraint => {
            "Keeps its attachments at most Length apart; closer, it's slack. With WinchEnabled, a winch reels it toward WinchTarget at WinchSpeed, lifting loads up to WinchForce. `CurrentLength` (read-only) is how far apart they are."
        }
        ClassName::Rope => {
            "A rope or cord that physics simulates along its length: it sags between Attachment0 and Attachment1 (or hangs from Attachment0 alone), swings, drapes over what it touches, blows in the GlobalWind and holds up the unanchored parts at its ends. Every device simulates its own, so it looks smooth everywhere; what it pulls is the part owner's. In the editor it's drawn hanging still, as it starts when Play begins. Unlike a RopeConstraint, which only stops its parts getting further apart, it has weight and shape."
        }
        ClassName::Cloth => {
            "A sheet of cloth that physics simulates: a flag, banner, curtain, cape or sheet hung by its top edge from Attachment0 to Attachment1. It hangs Height below that edge, drapes over and pushes against what it touches, flaps in the GlobalWind and follows the parts it hangs from as they move (put both Attachments on a character's back for a cape). On a pole that stands up it flies out the way Attachment0 faces. Every device simulates its own. In the editor it's drawn hanging flat, as it starts when Play begins."
        }
        ClassName::ClothSimulation => {
            "Put it inside a garment (a skinned MeshPart worn on a character, such as a skirt, coat or baggy trousers) to make the garment's loose cloth swing, trail and settle as the character moves, instead of only following the body, and fold where the body bends it. How far each bit may swing comes from how far it hangs off the body, so what fits stays put and what hangs loose moves. It's pushed out of the body, so it doesn't sink in. A character's tops and bottoms get one when they're put on (untick Enabled to turn it off). Every device simulates its own, for the 8 garments nearest the camera within 40 units; the others only follow the body. It moves only while the game runs."
        }
        ClassName::RodConstraint => {
            "Keeps its attachments exactly Length apart, letting them turn freely. `CurrentLength` (read-only) is how far apart they are."
        }
        ClassName::GearConstraint => {
            "Couples two joints so Joint1 moves Ratio times as far as Joint0: two gears on hinges (Ratio 2 turns the second twice for every turn of the first), a belt or chain (Direction Same), or a rack and pinion (a hinge and a PrismaticConstraint: Ratio is how many units the rack slides for each turn). It pushes both ways, so a motor on either joint drives the other, and holding one holds the other. Put it anywhere; it acts while both joints are Enabled and simulated."
        }
        ClassName::LinearVelocity => {
            "Keeps Attachment0's part (and everything welded to it) moving at VectorVelocity, pushing with at most MaxForce through its center of mass. It holds the part up against gravity too, so a zero VectorVelocity holds it still in the air."
        }
        ClassName::AngularVelocity => {
            "Keeps Attachment0's part spinning at AngularVelocity (radians a second), turning it with at most MaxTorque."
        }
        ClassName::VectorForce => {
            "Pushes Attachment0's part with a constant Force every physics step, at Attachment0 or (ApplyAtCenterOfMass) its center of mass. A force of its mass times `world.Gravity` upward makes it hover."
        }
        ClassName::Torque => "Turns Attachment0's part with a constant Torque every physics step.",
        ClassName::AlignPosition => {
            "Moves Attachment0's part so Attachment0 reaches Attachment1 (TwoAttachment Mode) or Position (OneAttachment), smoothly, closing most of the gap in about 1/Responsiveness seconds, with at most MaxForce and MaxVelocity. It holds the part up against gravity."
        }
        ClassName::AlignOrientation => {
            "Turns Attachment0's part so Attachment0 faces the way Attachment1 does (TwoAttachment Mode) or Transform's rotation (OneAttachment), smoothly, in about 1/Responsiveness seconds, with at most MaxTorque and MaxAngularVelocity. A level Transform keeps a drone level."
        }
        ClassName::Checkpoint => {
            "A place in the world to come back to. `SaveService:SetCheckpoint(checkpoint)` makes it the active one and captures the player data and world state there; `SaveService:RestoreCheckpoint()` puts them back and stands the player character at its Position. A save slot keeps the active checkpoint."
        }
    }
}
