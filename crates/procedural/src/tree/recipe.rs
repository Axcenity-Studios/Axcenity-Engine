//! A tree's recipe (`.axtree`, JSON): a hierarchy of generators in the
//! manner of SpeedTree's, Trunk > Branches > Twigs, each level a list entry
//! with its own settings and curves. Every field has a default, so a file
//! written by an older or newer engine reads (unknown fields are ignored).

use serde::{Deserialize, Serialize};

use super::looks::{BarkLook, LeafLook};

/// The format a recipe is written in. Bump it only for a change an older
/// engine would read wrongly.
pub const TREE_FORMAT: u32 = 1;

/// The most branch levels under the trunk (branches, twigs and two more).
pub const MAX_LEVELS: usize = 4;

/// A tree: its trunk, its levels of branches and how its mesh is made.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TreeRecipe {
    pub format: u32,
    pub name: String,
    /// With the variant number ([`super::generate`]), picks every random
    /// choice: the same seed and variant give the same tree.
    pub seed: u64,
    pub trunk: Trunk,
    /// The levels grown off the trunk, then off each other, in order: the
    /// first grows on the trunk, the second on the first's branches. At most
    /// [`MAX_LEVELS`] are used.
    pub levels: Vec<BranchLevel>,
    /// 0 to 1: how far each limb is thickened so its cross-section holds
    /// those of the limbs beyond it (the "pipe model": a fork's two arms
    /// together are as thick as the limb they grow from), so the trunk
    /// widens under its crown. 0 keeps each limb's own taper.
    pub pipe: f32,
    /// How the limbs grow: in [`BranchLevel`]s (a conifer's regular
    /// whorls) or by competing for room in the crown ([`Growth`]), which
    /// gives a broadleaf its forks, gnarls and own outline. Older recipes
    /// grow in levels.
    #[serde(default)]
    pub growth: Growth,
    pub mesh: MeshDetail,
    pub bark: Bark,
    pub leaves: Leaves,
    /// A palm's or a tree fern's great leaves, in a crown at the tip of
    /// every limb that bears no other (the trunk's top, on a palm), in
    /// its own `Fronds` material; none when `None`.
    pub fronds: Option<Fronds>,
}

/// The shape of a palm's leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FrondKind {
    /// Feather-shaped (a coconut palm's, a tree fern's): leaflets in two
    /// rows along an arching midrib.
    Feather,
    /// Fan-shaped (a fan palm's): a stalk ending in a pleated fan.
    Fan,
    /// Stiff, narrow blades in a ball (a Joshua tree's or a yucca's
    /// rosette); `width` is a blade's, as a share of its length.
    Blades,
}

/// A crown of fronds at the top of the trunk ([`TreeRecipe::fronds`]),
/// made of real triangles (no texture), coloured as
/// [`Leaves::color`] says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fronds {
    pub kind: FrondKind,
    pub count: u32,
    /// The longest frond's length, in units (the youngest, at the top,
    /// are shorter).
    pub length: f32,
    /// Degrees above level the youngest fronds, at the top, stand.
    pub rise: f32,
    /// 0 to 1: how far the old, low fronds hang and every frond's tip
    /// arches down.
    pub droop: f32,
    /// A leaflet's length, or a fan's radius, as a share of the frond's.
    pub width: f32,
    /// Leaflets along each side of a feather frond, or segments in a fan.
    pub leaflets: u32,
}

impl Default for Fronds {
    fn default() -> Self {
        Self {
            kind: FrondKind::Feather,
            count: 18,
            length: 6.0,
            rise: 65.0,
            droop: 0.6,
            width: 0.18,
            leaflets: 40,
        }
    }
}

impl Default for TreeRecipe {
    /// The Oak as it was before it grew to its real height: what a saved
    /// recipe that leaves a setting out has for it, so those don't change.
    fn default() -> Self {
        Self::built(Preset::Oak, true)
    }
}

/// The trunk: one limb from the ground up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trunk {
    /// Units from the ground to its tip.
    pub length: f32,
    /// Units, at the ground before the flare.
    pub radius: f32,
    /// Its radius at the tip, as a share of `radius`.
    pub tip_radius: f32,
    /// How much wider it is right at the ground (root flare), as a share of
    /// `radius`, fading out over `flare_height` units.
    pub flare: f32,
    pub flare_height: f32,
    /// Degrees it leans from upright, toward a random side.
    pub lean: f32,
    /// How far it wanders sideways (units) and over how many units of height
    /// one wave runs.
    pub wobble: f32,
    pub wobble_length: f32,
    /// Units it starts under the ground, so it meets a slope without a gap.
    pub sink: f32,
    /// Root buttresses: how far each lobe stands out at the ground, as a
    /// share of the radius there, how many go round, and over how many
    /// units of height they sink into the trunk. Only the trunk's base
    /// ([`MeshDetail::base_height`]) has them.
    pub buttress: f32,
    pub buttress_count: u32,
    pub buttress_height: f32,
    /// The bark's relief at the base: how deep its ridges are, as a share
    /// of the radius, and how many go round. Only the most detailed copy
    /// has it; the bark's normal map carries the rest.
    pub relief: f32,
    pub relief_ridges: u32,
    /// How much wider the trunk spreads under the ground, as a share of its
    /// radius at the ground, reached at the sunk foot: a skirt of root
    /// tendrils (the buttresses run on into it, narrower), so a tree on a
    /// slope shows no edge on its downhill side.
    pub root_spread: f32,
    /// Its top snapped off: splinters instead of a point (dead trees).
    pub broken: bool,
}

impl Default for Trunk {
    fn default() -> Self {
        Self {
            length: 30.0,
            radius: 1.1,
            tip_radius: 0.15,
            flare: 0.5,
            flare_height: 1.5,
            lean: 3.0,
            wobble: 0.6,
            wobble_length: 14.0,
            sink: 0.5,
            buttress: 0.4,
            buttress_count: 5,
            buttress_height: 1.6,
            relief: 0.035,
            relief_ridges: 14,
            root_spread: 0.4,
            broken: false,
        }
    }
}

/// One level of limbs, grown on each limb of the level before it (the first
/// level on the trunk).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BranchLevel {
    /// What the level is called in the editor ("Branches", "Twigs").
    pub name: String,
    /// How many grow on each parent limb.
    pub count: u32,
    /// Where along its parent they grow, from 0 (its base) to 1 (its tip).
    pub start: f32,
    pub end: f32,
    /// Degrees between a limb and its parent where it starts, give or take
    /// `angle_spread`.
    pub angle: f32,
    pub angle_spread: f32,
    /// Degrees each limb is turned round its parent from the one before:
    /// 137.5 (the golden angle) spreads them evenly, as many plants do.
    pub roll: f32,
    /// Its length, as a share of its parent's whole length, times
    /// `length_along` at the place it grows (shorter limbs higher up make a
    /// cone; longer ones a dome).
    pub length: f32,
    pub length_along: Curve,
    /// Its radius where it starts, as a share of its parent's there (never
    /// more than nine tenths of it), and at its tip as a share of its own
    /// start.
    pub radius: f32,
    pub tip_radius: f32,
    /// How much it bends down under its weight, and up toward the light,
    /// over its length (0 to about 2).
    pub gravity: f32,
    pub upward: f32,
    /// 0 to 1: how much it wanders as it grows.
    pub randomness: f32,
    /// Whether one of its limbs also grows from each parent's tip, carrying
    /// it on, so no limb ends bare in the air.
    pub terminal: bool,
    /// 0 to 1: the share of its limbs snapped off short, ending in
    /// splinters (snags on a dead tree).
    pub broken: f32,
    /// Grows its limbs in this many tiers (whorls) round the parent, each
    /// tier's limbs evenly round it, with bare trunk between; 0 spreads
    /// them one by one.
    pub whorls: u32,
    /// How much those tiers crowd closer together toward the level's end,
    /// as a spruce's short top whorls do: 0 evenly spaced, 1 each gap
    /// shrinking until the last is a fraction of the first.
    pub crowding: f32,
    /// Limbs growing below this place on their parent (0 to 1) are dead
    /// stubs, snapped off short with nothing growing on them (a conifer's
    /// shaded-out lower limbs).
    pub bare_below: f32,
}

impl Default for BranchLevel {
    fn default() -> Self {
        Self {
            name: "Branches".to_owned(),
            count: 10,
            start: 0.3,
            end: 0.95,
            angle: 55.0,
            angle_spread: 10.0,
            roll: 137.5,
            length: 0.45,
            length_along: Curve::new(&[[0.0, 1.0], [1.0, 0.35]]),
            radius: 0.55,
            tip_radius: 0.2,
            gravity: 0.3,
            upward: 0.2,
            randomness: 0.25,
            terminal: false,
            broken: 0.0,
            whorls: 0,
            crowding: 0.0,
            bare_below: 0.0,
        }
    }
}

/// How a tree's limbs are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GrowthMethod {
    /// Level by level, each limb's place and angle set by the recipe's
    /// [`BranchLevel`]s: regular, as a conifer's whorls are.
    #[default]
    Levels,
    /// Grown: buds scattered through the crown's shape draw the nearest
    /// shoots toward them, so limbs fork where there's room, crowd out
    /// their neighbours and are shed in the shade (space colonization,
    /// after Runions, Lane and Prusinkiewicz 2007). The levels are not
    /// used.
    Grown,
}

/// A grown tree's crown and how its limbs compete for it
/// ([`GrowthMethod::Grown`]). Its lengths are shares of the trunk's
/// length, so a taller tree of the same recipe is the same tree, bigger.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Growth {
    pub method: GrowthMethod,
    /// Where the crown starts, as a share of the trunk's length: bare
    /// trunk below it.
    pub crown_base: f32,
    /// The crown's widest half-width, as a share of the trunk's length.
    pub crown_width: f32,
    /// Where the crown is widest, from 0 (its bottom) to 1 (its top): low
    /// for a cone, high for a vase.
    pub widest: f32,
    /// How full its outline is: 1 a pointed diamond, 2 an ellipse, 4 a
    /// boxy column or dome.
    pub fullness: f32,
    /// 0 to 1: how lumpy the outline is, in lobes about `lobe_size` across
    /// (a share of the trunk's length).
    pub lobes: f32,
    pub lobe_size: f32,
    /// 0 to 1: how much of the crown is left as open gaps between limbs.
    pub gaps: f32,
    /// Grows the crown in this many flat tiers up the trunk, with open
    /// air between them: a conifer's whorls of boughs, each sagging by
    /// `droop` on its way out and turned up by `up` at its end, and as
    /// uneven as `lobes`. 0 fills the crown evenly.
    pub tiers: u32,
    /// How many dead stubs are left on the bare trunk under the crown:
    /// the boughs the tree shed as it grew up.
    pub stubs: u32,
    /// How many main limbs leave the trunk under its top, each where it
    /// will (an oak's few great scaffold limbs, that fork on out); 0 lets
    /// a shoot grow from anywhere on the trunk in the crown (a conifer's).
    pub scaffolds: u32,
    /// How many steps a shoot keeps putting out side shoots after it
    /// grew: a few for a tree whose limbs fork on out near their ends, so
    /// old limbs don't sprout long thin shoots deep in the crown; 0 lets
    /// every shoot sprout as long as buds are near.
    pub sprouting: u32,
    /// 0 to 1: how much each seed's tree differs from the next in its
    /// build: trunk length against its crown, where the crown starts and
    /// how far the trunk leans, so a grove of the same kind isn't a row
    /// of copies.
    pub variety: f32,
    /// How many buds the limbs grow toward: more make denser, finer
    /// branching.
    pub buds: u32,
    /// How far a shoot senses a bud, how close it grows before the bud is
    /// taken, and how far it grows in one step (shares of the trunk's
    /// length). A shorter step makes finer, more winding limbs, and more
    /// of them.
    pub reach: f32,
    pub kill: f32,
    pub step: f32,
    /// How far up the trunk carries on as one leader before the crown
    /// takes over, as a share of the crown's height: 1 for a conifer-like
    /// spire, 0 for an oak's spreading forks.
    pub leader: f32,
    /// How much shoots turn up toward the light, keep their own way, and
    /// hang (more the farther out they are: a weeping tree).
    pub up: f32,
    pub straightness: f32,
    pub droop: f32,
    /// How far every shoot is pushed out from the crown's middle as it
    /// grows, 0 to about 1: a shrub's stems fan out from the ground
    /// rather than run up together as one trunk.
    pub fan: f32,
    /// How many stems a shrub sends up from the ground, about (one more or
    /// fewer, plant by plant), in place of a tree's few forks at its
    /// trunk's top; 0 for a tree.
    pub stems: u32,
    /// How wide a patch of ground a shrub's [`Growth::stems`] leave, as a
    /// share of its crown's width: about 0.2 for a clump of stems coming
    /// up a hand's width apart, 0 for every stem from one point.
    pub clump: f32,
    /// 0 to 1: how crooked the limbs are, bent this way and that as they
    /// grow (an old oak's), where 0 leaves them the smooth arcs their buds
    /// draw.
    pub crooked: f32,
    /// The pipe model's power (Leonardo's rule): a limb's radius to it is
    /// the sum of its forks' radii to it. 2 keeps limbs thick out to the
    /// twigs; 3 thins them quickly.
    pub exponent: f32,
    /// 0 to 1: how many small side shoots deep in the crown are shed, so
    /// the big limbs stand clean and the twigs are at the outside.
    pub prune: f32,
    /// Fine twigs on the outer shoots, per unit of their length, how long
    /// each is in units, and how far they hang (a willow's whips).
    pub twigs: f32,
    pub twig_length: f32,
    pub twig_droop: f32,
    /// Leaves grow on limbs thinner than this many times the thinnest
    /// shoot.
    pub leafy_below: f32,
}

impl Default for Growth {
    fn default() -> Self {
        Self {
            method: GrowthMethod::Levels,
            crown_base: 0.3,
            crown_width: 0.38,
            widest: 0.4,
            fullness: 2.0,
            lobes: 0.35,
            lobe_size: 0.25,
            gaps: 0.15,
            tiers: 0,
            stubs: 0,
            scaffolds: 0,
            sprouting: 0,
            variety: 0.0,
            buds: 2600,
            reach: 0.2,
            kill: 0.055,
            step: 0.022,
            leader: 0.2,
            up: 0.25,
            straightness: 0.6,
            droop: 0.0,
            fan: 0.0,
            stems: 0,
            clump: 0.0,
            crooked: 0.3,
            exponent: 2.4,
            prune: 0.5,
            twigs: 1.2,
            twig_length: 1.1,
            twig_droop: 0.1,
            leafy_below: 3.0,
        }
    }
}

impl Growth {
    /// Whether the tree is grown ([`GrowthMethod::Grown`]).
    pub fn grown(&self) -> bool {
        self.method == GrowthMethod::Grown
    }
}

/// How finely limbs are meshed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MeshDetail {
    /// Units between the rings along a limb (each limb has at least 3 and
    /// at most 32 segments).
    pub segment_length: f32,
    /// Corners around a ring per unit of its circumference, kept between
    /// `radial_min` and `radial_max`.
    pub radial_per_stud: f32,
    pub radial_min: u32,
    pub radial_max: u32,
    /// Limbs thinner than this (units, at their start) aren't made, nor
    /// anything that would grow on them.
    pub min_radius: f32,
    /// How much wider a limb is where it leaves its parent (a collar), as a
    /// share of its radius, fading out over about one and a half radii.
    pub collar: f32,
    /// Units of the trunk above the ground meshed finely, as its own
    /// primitive (`TrunkBase`): rings every `base_ring_spacing` units and
    /// `base_radial` times the trunk's corners, for the buttresses and
    /// relief the eye sees up close. 0 meshes the base as the rest.
    pub base_height: f32,
    pub base_ring_spacing: f32,
    pub base_radial: u32,
    /// The most triangles the most detailed copy may have: thinner limbs
    /// are left out until it fits.
    pub triangles: u32,
    /// The simpler copies drawn farther away, each coarser than the one
    /// before (the renderer draws at most three).
    pub lods: Vec<LodDetail>,
    /// The stand-in for far shadows and ray tracing (the model's
    /// `Tree_PROXY`): only the thick limbs and a few big crossed cards on
    /// the crown's shell, cut out as the leaves are. `None` makes none.
    pub proxy: Option<LodDetail>,
}

impl Default for MeshDetail {
    fn default() -> Self {
        Self {
            segment_length: 1.0,
            radial_per_stud: 3.0,
            radial_min: 3,
            radial_max: 16,
            min_radius: 0.02,
            collar: 0.35,
            base_height: 8.0,
            base_ring_spacing: 0.3,
            base_radial: 4,
            triangles: 60_000,
            lods: vec![
                LodDetail {
                    segment_scale: 1.5,
                    radial_scale: 0.6,
                    min_radius: 0.03,
                    base_radial: 2,
                    triangles: 25_000,
                    leaves: 0.5,
                    shell: 0.45,
                    growth: super::leaves::MAX_GROWTH,
                },
                LodDetail {
                    segment_scale: 2.5,
                    radial_scale: 0.4,
                    min_radius: 0.07,
                    base_radial: 1,
                    triangles: 8_000,
                    leaves: 0.25,
                    shell: 0.65,
                    growth: super::leaves::MAX_GROWTH,
                },
                LodDetail {
                    segment_scale: 4.0,
                    radial_scale: 0.25,
                    min_radius: 0.18,
                    base_radial: 1,
                    triangles: 2_000,
                    leaves: 0.1,
                    shell: 0.75,
                    growth: super::leaves::MAX_GROWTH,
                },
            ],
            proxy: Some(LodDetail {
                segment_scale: 4.0,
                radial_scale: 0.25,
                min_radius: 0.25,
                base_radial: 1,
                triangles: 1_200,
                leaves: 0.25,
                shell: 0.7,
                growth: super::leaves::MAX_GROWTH,
            }),
        }
    }
}

/// One simpler copy of the tree: the same limbs (none move, so nothing
/// jumps at the switch), with fewer rings and corners and the thin ones
/// left out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LodDetail {
    /// Its rings are at least this many times [`MeshDetail::segment_length`]
    /// apart, and its rings have this share of the corners.
    pub segment_scale: f32,
    pub radial_scale: f32,
    /// Limbs thinner than this (units, at their start) are left out, with
    /// what grows on them.
    pub min_radius: f32,
    /// The trunk base's corners as a multiple of the trunk's (1: no
    /// buttresses); the relief is only on the most detailed copy.
    pub base_radial: u32,
    /// The most triangles it may have, leaves included.
    pub triangles: u32,
    /// The share of the leaf clusters it keeps (spread evenly over the
    /// crown, the kept ones grown to cover about as much), each leaf of two
    /// triangles instead of four.
    pub leaves: f32,
    /// 0 to 1: clusters deeper in the crown than this (0 its middle, 1 its
    /// outline) are left out, as the shell hides them; fewer layers of
    /// cut-out cards to draw, shadow and trace.
    pub shell: f32,
    /// The most each kept cluster grows to cover about what the left-out
    /// ones did. More keeps a far crown of small leaves (a birch's) as
    /// full as it is up close: a few bigger cards hold their outline in
    /// the distance, where many tiny ones thin to nothing.
    pub growth: f32,
}

impl Default for LodDetail {
    fn default() -> Self {
        Self {
            segment_scale: 2.0,
            radial_scale: 0.5,
            min_radius: 0.1,
            base_radial: 1,
            triangles: 25_000,
            leaves: 0.5,
            shell: 0.0,
            growth: super::leaves::MAX_GROWTH,
        }
    }
}

/// The leaves: clusters of a few leaves each along the outer parts of the
/// finest limbs, fewer where the crown shades itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Leaves {
    pub enabled: bool,
    /// Clusters per place on a limb (one place per ring of its outer part),
    /// on average.
    pub clusters: f32,
    /// Leaves in each cluster, fanned round its stalk.
    pub per_cluster: u32,
    /// A leaf's length in units, give or take `size_jitter` (a share), and
    /// its width as a share of its length.
    pub size: f32,
    pub size_jitter: f32,
    pub width: f32,
    /// Degrees each leaf leans out from its cluster's stalk.
    pub spread: f32,
    /// How far a leaf's tip hangs down and its halves fold up along the
    /// middle, as shares of its length and width.
    pub droop: f32,
    pub fold: f32,
    /// 0 to 1: how far each cluster turns to face out of the crown.
    pub face_out: f32,
    /// Where leaves start along the finest limbs, and along the limbs
    /// those grow on, from 0 (their base) to 1 (their tip).
    pub twig_start: f32,
    pub limb_start: f32,
    /// 0 to 1: the share of each cluster's leaves set crosswise to the one
    /// before (the pair an X seen down the leaf), so a cluster has depth
    /// from every side.
    pub crossed: f32,
    /// 0 to 1: how much of the crown's inside is left as air pockets, and
    /// about how big each is in units.
    pub pockets: f32,
    pub pocket_size: f32,
    /// Toward the top of the crown: how big the clusters are there (a
    /// share of their size) and how far they turn up (0 to 1), as at a
    /// conifer's leader.
    pub top_scale: f32,
    pub top_lift: f32,
    /// 0 to 1: how many clusters deep in the crown's own shade are left
    /// out (where little light reaches, a real tree grows few leaves).
    pub shade_thinning: f32,
    /// Linear color.
    pub color: [f32; 3],
    pub roughness: f32,
    /// How much light passes through a leaf from behind.
    pub translucency: f32,
    /// How far (units) each leaf shivers in the wind.
    pub flutter: f32,
    /// Whether it keeps its leaves all year (needles, holly): the Season
    /// neither turns nor drops them. A needle look keeps them whatever
    /// this says ([`Leaves::keeps_leaves`]), so recipes saved before it
    /// existed do too.
    pub evergreen: bool,
    /// A picture of leaves each leaf is drawn with, cut out by its alpha,
    /// and its normal map (OpenGL-style), relative to the recipe's folder;
    /// empty draws plain green blades.
    pub texture: String,
    pub normal_map: String,
    /// Its occlusion, roughness and metalness map (glTF's packing: red,
    /// green and blue), relative to the recipe's folder; empty for none.
    /// The roughness above multiplies the map's.
    pub orm_map: String,
    /// Where each leaf is in `texture`, as `[u0, v0, u1, v1]` (0 to 1, V
    /// down), its stem at the bottom (or at the right, `stem_right`). Each
    /// leaf picks one.
    pub cells: Vec<[f32; 4]>,
    pub stem_right: bool,
    /// Whether a built-in picture's cards are trimmed to its leaves
    /// (`outlines.rs`): each card only as big as its twig, with as many
    /// corners, so rays through the crown and the depth and shadow passes
    /// test far fewer clear texels. Pictures of your own keep whole cells.
    pub trim_cards: bool,
    /// 0 to 1: how far each leaf's light follows the crown's own shape
    /// rather than the card's, so a dense crown (a spruce's needles)
    /// shades as soft layers the sun picks out instead of a dark mass.
    pub soft_normals: f32,
    /// 0 to 1: how far each card lies flat along its limb, face up, rather
    /// than in a ball round its stalk, so a conifer's boughs are layered
    /// shelves of needles (a spruce's tiers, a cypress's pads).
    pub flat: f32,
    /// Flowers or berries among the leaves (a bramble's, an elder's);
    /// none when `None`.
    pub blossoms: Option<Blossoms>,
}

/// What blooms or fruits among a plant's leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlossomKind {
    /// Open five-petalled flowers facing out of the crown.
    Flowers,
    /// Round berries hanging in bunches.
    Berries,
}

/// Flowers or berries on some of the leaf clusters ([`Leaves::blossoms`]),
/// made of their own small shapes (no texture) in their own material,
/// "Blossoms".
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Blossoms {
    pub kind: BlossomKind,
    /// 0 to 1: the share of leaf clusters that carry some.
    pub share: f32,
    /// How many flowers, or berries in a bunch, each such cluster has.
    pub count: u32,
    /// A flower's width or a berry's, in units.
    pub size: f32,
    /// Linear color.
    pub color: [f32; 3],
    pub roughness: f32,
}

impl Default for Blossoms {
    fn default() -> Self {
        Self {
            kind: BlossomKind::Flowers,
            share: 0.15,
            count: 2,
            size: 0.2,
            color: [1.0, 0.8, 0.85],
            roughness: 0.7,
        }
    }
}

impl Default for Leaves {
    fn default() -> Self {
        Self {
            enabled: true,
            clusters: 3.5,
            per_cluster: 6,
            size: 1.0,
            size_jitter: 0.25,
            width: 0.5,
            spread: 55.0,
            droop: 0.15,
            fold: 0.2,
            face_out: 0.5,
            twig_start: 0.35,
            limb_start: 0.7,
            crossed: 0.5,
            pockets: 0.0,
            pocket_size: 3.0,
            top_scale: 1.0,
            top_lift: 0.0,
            shade_thinning: 0.6,
            color: [0.09, 0.2, 0.045],
            roughness: 0.6,
            translucency: 0.42,
            flutter: 0.06,
            evergreen: false,
            texture: String::new(),
            normal_map: String::new(),
            orm_map: String::new(),
            cells: Vec::new(),
            stem_right: false,
            trim_cards: true,
            soft_normals: 0.0,
            flat: 0.0,
            blossoms: None,
        }
    }
}

impl Leaves {
    /// The cells of a picture of `columns` × `rows` leaves.
    pub fn grid(columns: u32, rows: u32) -> Vec<[f32; 4]> {
        let (columns, rows) = (columns.max(1), rows.max(1));
        (0..rows)
            .flat_map(|row| {
                (0..columns).map(move |column| {
                    let (w, h) = (1.0 / columns as f32, 1.0 / rows as f32);
                    [
                        column as f32 * w,
                        row as f32 * h,
                        (column + 1) as f32 * w,
                        (row + 1) as f32 * h,
                    ]
                })
            })
            .collect()
    }

    /// Whether leaves are cut out of a picture.
    pub fn textured(&self) -> bool {
        !self.texture.is_empty() && !self.cells.is_empty()
    }

    /// Whether they stay on all year: [`Leaves::evergreen`], or a needle
    /// look's picture.
    pub fn keeps_leaves(&self) -> bool {
        self.evergreen
            || super::looks::LeafLook::of(self)
                .is_some_and(|look| super::looks::LEAF_LOOKS[look].evergreen)
    }

    /// How much earlier or later the species turns: its look's.
    pub fn season_shift(&self) -> f32 {
        super::looks::LeafLook::of(self)
            .map_or(0.0, |look| super::looks::LEAF_LOOKS[look].season_shift)
    }
}

/// The pictures that come with the engine for the presets, beside a
/// recipe in `textures/` (CC0, from ambientCG; baked by
/// `assets/trees/textures/bake.py`): each bark and leaf set has a colour
/// map, an OpenGL normal map and an ORM map (occlusion, roughness,
/// metalness).
pub mod textures {
    pub const OAK_BARK: &str = "textures/bark_oak_color.jpg";
    pub const OAK_BARK_NORMAL: &str = "textures/bark_oak_normal.jpg";
    pub const OAK_BARK_ORM: &str = "textures/bark_oak_orm.jpg";
    pub const PINE_BARK: &str = "textures/bark_pine_color.jpg";
    pub const PINE_BARK_NORMAL: &str = "textures/bark_pine_normal.jpg";
    pub const PINE_BARK_ORM: &str = "textures/bark_pine_orm.jpg";
    pub const BIRCH_BARK: &str = "textures/bark_birch_color.jpg";
    pub const BIRCH_BARK_NORMAL: &str = "textures/bark_birch_normal.jpg";
    pub const BIRCH_BARK_ORM: &str = "textures/bark_birch_orm.jpg";
    pub const MOSSY_BARK: &str = "textures/bark_mossy_color.jpg";
    pub const MOSSY_BARK_NORMAL: &str = "textures/bark_mossy_normal.jpg";
    pub const MOSSY_BARK_ORM: &str = "textures/bark_mossy_orm.jpg";
    pub const SMOOTH_BARK: &str = "textures/bark_smooth_color.jpg";
    pub const SMOOTH_BARK_NORMAL: &str = "textures/bark_smooth_normal.jpg";
    pub const SMOOTH_BARK_ORM: &str = "textures/bark_smooth_orm.jpg";

    /// Twigs of broad leaves at their real size (a beech's), eight sprays
    /// ([`SPRAY_CELLS`]), and the same in greys for any colour.
    pub const BROAD_SPRAYS: &str = "textures/leaves_broad_sprays.png";
    pub const BROAD_SPRAYS_NORMAL: &str = "textures/leaves_broad_sprays_normal.jpg";
    pub const BROAD_SPRAYS_ORM: &str = "textures/leaves_broad_sprays_orm.jpg";
    pub const BROAD_SPRAYS_PAINT: &str = "textures/leaves_broad_sprays_paint.png";
    /// Finer twigs of smaller, lighter leaves (birch, poplar, shrubs), and
    /// the same in greys for any colour.
    /// An English oak's 60 cm shoots of lobed leaves.
    pub const OAK_SHOOTS: &str = "textures/leaves_oak_shoots.png";
    pub const OAK_SHOOTS_NORMAL: &str = "textures/leaves_oak_shoots_normal.jpg";
    pub const OAK_SHOOTS_ORM: &str = "textures/leaves_oak_shoots_orm.jpg";
    pub const OAK_SHOOTS_PAINT: &str = "textures/leaves_oak_shoots_paint.png";
    /// A birch's hanging 50 cm shoots of small, pointed leaves.
    pub const BIRCH_SHOOTS: &str = "textures/leaves_birch_shoots.png";
    pub const BIRCH_SHOOTS_NORMAL: &str = "textures/leaves_birch_shoots_normal.jpg";
    pub const BIRCH_SHOOTS_ORM: &str = "textures/leaves_birch_shoots_orm.jpg";
    pub const BIRCH_SHOOTS_PAINT: &str = "textures/leaves_birch_shoots_paint.png";
    pub const MAPLE_SPRAYS: &str = "textures/leaves_maple_sprays.png";
    pub const MAPLE_SPRAYS_NORMAL: &str = "textures/leaves_maple_sprays_normal.jpg";
    pub const MAPLE_SPRAYS_ORM: &str = "textures/leaves_maple_sprays_orm.jpg";
    pub const MAPLE_SPRAYS_PAINT: &str = "textures/leaves_maple_sprays_paint.png";
    pub const SHRUB_SHOOTS: &str = "textures/leaves_shrub_shoots.png";
    pub const SHRUB_SHOOTS_NORMAL: &str = "textures/leaves_shrub_shoots_normal.jpg";
    pub const SHRUB_SHOOTS_ORM: &str = "textures/leaves_shrub_shoots_orm.jpg";
    pub const SHRUB_SHOOTS_PAINT: &str = "textures/leaves_shrub_shoots_paint.png";
    pub const SMALL_SPRAYS: &str = "textures/leaves_small_sprays.png";
    pub const SMALL_SPRAYS_NORMAL: &str = "textures/leaves_small_sprays_normal.jpg";
    pub const SMALL_SPRAYS_ORM: &str = "textures/leaves_small_sprays_orm.jpg";
    pub const SMALL_SPRAYS_PAINT: &str = "textures/leaves_small_sprays_paint.png";
    /// Long, narrow grey-green leaves along hanging shoots, and the same in
    /// greys for any colour.
    pub const WILLOW_SPRAYS: &str = "textures/leaves_willow_sprays.png";
    pub const WILLOW_SPRAYS_NORMAL: &str = "textures/leaves_willow_sprays_normal.jpg";
    pub const WILLOW_SPRAYS_ORM: &str = "textures/leaves_willow_sprays_orm.jpg";
    pub const WILLOW_SPRAYS_PAINT: &str = "textures/leaves_willow_sprays_paint.png";
    /// Twigs of dry oak leaves, rust to gold.
    pub const AUTUMN_SPRAYS: &str = "textures/leaves_autumn_sprays.png";
    pub const AUTUMN_SPRAYS_NORMAL: &str = "textures/leaves_autumn_sprays_normal.jpg";
    pub const AUTUMN_SPRAYS_ORM: &str = "textures/leaves_autumn_sprays_orm.jpg";
    /// A pine's brushes of long needles, and the same in greys for any
    /// colour.
    pub const PINE_NEEDLES: &str = "textures/needles_pine.png";
    pub const PINE_NEEDLES_NORMAL: &str = "textures/needles_pine_normal.jpg";
    pub const PINE_NEEDLES_ORM: &str = "textures/needles_pine_orm.jpg";
    pub const PINE_NEEDLES_PAINT: &str = "textures/needles_pine_paint.png";
    /// A white pine's short shoots of long, thin needles in bundles, sky
    /// between them, and the same in greys for any colour.
    pub const LONG_PINE_NEEDLES: &str = "textures/needles_pine_long.png";
    pub const LONG_PINE_NEEDLES_NORMAL: &str = "textures/needles_pine_long_normal.jpg";
    pub const LONG_PINE_NEEDLES_ORM: &str = "textures/needles_pine_long_orm.jpg";
    pub const LONG_PINE_NEEDLES_PAINT: &str = "textures/needles_pine_long_paint.png";
    /// A spruce's flat, branching sprays of short needles, and the same
    /// in greys for any colour.
    pub const SPRUCE_NEEDLES: &str = "textures/needles_spruce.png";
    pub const SPRUCE_NEEDLES_NORMAL: &str = "textures/needles_spruce_normal.jpg";
    pub const SPRUCE_NEEDLES_ORM: &str = "textures/needles_spruce_orm.jpg";
    pub const SPRUCE_NEEDLES_PAINT: &str = "textures/needles_spruce_paint.png";

    /// The eight sprays of every spray picture above: four across, two
    /// down, each stem at the bottom middle of its cell.
    pub fn spray_cells() -> Vec<[f32; 4]> {
        super::Leaves::grid(4, 2)
    }
}

/// The bark's look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bark {
    /// Linear color, multiplied with the texture when there is one.
    pub color: [f32; 3],
    pub roughness: f32,
    /// Units one copy of the bark's textures covers around a limb and along
    /// it.
    pub uv_tile: [f32; 2],
    /// The bark's color and normal maps (OpenGL-style, green up), relative
    /// to the recipe's folder; empty for none.
    pub texture: String,
    pub normal_map: String,
    /// Its occlusion, roughness and metalness map (glTF's packing: red,
    /// green and blue), relative to the recipe's folder; empty for none.
    /// The roughness above multiplies the map's.
    pub orm_map: String,
    /// Degrees the bark's grain turns round a limb per unit along it (a
    /// spiral), continuous along each limb.
    pub twist: f32,
    /// 0 to 1: how weathered (grey, stripped) the bark is on the highest,
    /// thinnest limbs, fading to none below `weathering_from` (a share of
    /// the tree's height). Carried per corner for the renderer.
    pub weathering: f32,
    pub weathering_from: f32,
    /// Bark of another look higher up the tree, as a Scots pine's thin
    /// orange bark above its dark plated foot; `None` for one bark all
    /// the way up.
    pub upper: Option<UpperBark>,
}

/// The bark a tree has from part way up ([`Bark::upper`]): its own
/// pictures and colour, at the lower bark's tiling.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpperBark {
    /// Linear color, multiplied with the texture when there is one.
    pub color: [f32; 3],
    pub roughness: f32,
    pub texture: String,
    pub normal_map: String,
    pub orm_map: String,
    /// Where it starts, a share of the tree's height, and how ragged the
    /// line where it does is: 0 level, 1 wandering up and down 15% of
    /// the tree's height round the trunk.
    pub from: f32,
    pub ragged: f32,
    /// How far either side of that line, a share of the tree's height,
    /// the two barks mix in narrow tongues (a Scots pine's orange showing
    /// through patches of grey plates): 0 a clean line.
    pub blend: f32,
}

impl Default for UpperBark {
    fn default() -> Self {
        Self {
            color: [1.0, 1.0, 1.0],
            roughness: 0.9,
            texture: String::new(),
            normal_map: String::new(),
            orm_map: String::new(),
            from: 0.5,
            ragged: 0.5,
            blend: 0.0,
        }
    }
}

impl Default for Bark {
    fn default() -> Self {
        Self {
            color: [0.24, 0.17, 0.11],
            roughness: 0.9,
            uv_tile: [4.0, 6.0],
            texture: String::new(),
            normal_map: String::new(),
            orm_map: String::new(),
            twist: 0.0,
            weathering: 0.0,
            weathering_from: 0.5,
            upper: None,
        }
    }
}

/// A value over 0 to 1, through points joined by straight lines: SpeedTree
/// and Unity call these curves. Before the first point and after the last
/// it holds their values; with no points it is 1 everywhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct Curve {
    /// `[x, value]` pairs, sorted by `x` when read.
    pub points: Vec<[f32; 2]>,
}

impl Curve {
    pub fn new(points: &[[f32; 2]]) -> Self {
        Self {
            points: points.to_vec(),
        }
    }

    pub fn at(&self, x: f32) -> f32 {
        let mut points: Vec<[f32; 2]> = self
            .points
            .iter()
            .copied()
            .filter(|[x, y]| x.is_finite() && y.is_finite())
            .collect();
        points.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return 1.0;
        };
        if x <= first[0] {
            return first[1];
        }
        if x >= last[0] {
            return last[1];
        }
        for pair in points.windows(2) {
            let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
            if x <= x1 {
                let t = if x1 > x0 { (x - x0) / (x1 - x0) } else { 1.0 };
                return y0 + (y1 - y0) * t;
            }
        }
        last[1]
    }
}

/// The recipes the editor starts from (its species).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Preset {
    /// A broad deciduous tree: a short trunk, long spreading limbs.
    Oak,
    /// A round-crowned broadleaf: limbs reaching up into a dome.
    Maple,
    /// A slender tree with fine, drooping twigs.
    Birch,
    /// Long whips hanging from arching limbs.
    Willow,
    /// A tall, narrow column of upswept limbs.
    Poplar,
    /// A Scots pine: a tall trunk, orange higher up, under a crooked,
    /// open crown of needle clumps.
    Pine,
    /// An eastern white pine: a straight leader through flat, layered
    /// tiers of soft blue-green needles.
    WhitePine,
    /// A Norway spruce: a narrow cone of hanging needle sprays down to
    /// the ground.
    Spruce,
    /// A Colorado blue spruce: a stiffer, broader cone of silver-blue
    /// needles.
    BlueSpruce,
    /// A shrub: many stems from the ground, leafy all over.
    Bush,
    /// A rounded boxwood: a dense ball of tiny leaves.
    Boxwood,
    /// A spreading juniper: a low, wide shrub of needle sprays.
    Juniper,
    /// A young pine a few units tall, in whorls.
    PineSapling,
    /// A wild bramble: arching canes in pink-white flower.
    Bramble,
    /// A berry shrub (an elder): an open bush with bunches of dark berries.
    BerryShrub,
    /// A swamp's bald cypress: a narrow, ragged crown of soft needles on a flared, fluted foot.
    BaldCypress,
    /// A swamp tupelo: a rounded crown on a trunk swollen at its foot.
    SwampTupelo,
    /// A coastal Monterey cypress: a windswept, flat-topped crown of dark needles.
    MontereyCypress,
    /// A sea grape: a small, leaning seaside tree of big round leaves.
    SeaGrape,
    /// A coastal banksia: a small, stiff grey-green tree with yellow flowers.
    Banksia,
    /// A coconut palm: a slender, curving trunk under a crown of long,
    /// arching feather fronds.
    CoconutPalm,
    /// A fan palm: a stout trunk under a round crown of stiff fans.
    FanPalm,
    /// A tree fern: a short, thick trunk under a wide, flat crown of lacy
    /// fronds.
    TreeFern,
    /// A Joshua tree: a shaggy trunk forking into a few stout arms, each
    /// ending in a ball of spiky blades.
    JoshuaTree,
    /// A bare, broken tree.
    Dead,
}

impl Preset {
    pub const ALL: [Preset; 25] = [
        Preset::Oak,
        Preset::Maple,
        Preset::Birch,
        Preset::Willow,
        Preset::Poplar,
        Preset::Pine,
        Preset::WhitePine,
        Preset::Spruce,
        Preset::BlueSpruce,
        Preset::Bush,
        Preset::Boxwood,
        Preset::Juniper,
        Preset::PineSapling,
        Preset::Bramble,
        Preset::BerryShrub,
        Preset::BaldCypress,
        Preset::SwampTupelo,
        Preset::MontereyCypress,
        Preset::SeaGrape,
        Preset::Banksia,
        Preset::CoconutPalm,
        Preset::FanPalm,
        Preset::TreeFern,
        Preset::JoshuaTree,
        Preset::Dead,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Oak => "Oak",
            Preset::Maple => "Maple",
            Preset::Birch => "Birch",
            Preset::Willow => "Willow",
            Preset::Poplar => "Poplar",
            Preset::Pine => "Pine",
            Preset::WhitePine => "White Pine",
            Preset::Spruce => "Spruce",
            Preset::BlueSpruce => "Blue Spruce",
            Preset::Bush => "Bush",
            Preset::Boxwood => "Boxwood",
            Preset::Juniper => "Juniper",
            Preset::PineSapling => "Pine Sapling",
            Preset::Bramble => "Bramble",
            Preset::BerryShrub => "Berry Shrub",
            Preset::BaldCypress => "Bald Cypress",
            Preset::SwampTupelo => "Swamp Tupelo",
            Preset::MontereyCypress => "Monterey Cypress",
            Preset::SeaGrape => "Sea Grape",
            Preset::Banksia => "Banksia",
            Preset::CoconutPalm => "Coconut Palm",
            Preset::FanPalm => "Fan Palm",
            Preset::TreeFern => "Tree Fern",
            Preset::JoshuaTree => "Joshua Tree",
            Preset::Dead => "Dead Tree",
        }
    }

    /// What it looks like, in a sentence (the editor's hints).
    pub fn description(self) -> &'static str {
        match self {
            Preset::Oak => "A broad, spreading tree on a stout trunk.",
            Preset::Maple => "An open, rounded crown of leaf masses on limbs reaching up.",
            Preset::Birch => "A slender pale trunk with fine, drooping twigs.",
            Preset::Willow => "Long leafy whips hanging from arching limbs.",
            Preset::Poplar => "A tall, narrow column of upswept limbs.",
            Preset::Pine => {
                "A Scots pine: a tall trunk, orange higher up, under a crooked, open crown."
            }
            Preset::Spruce => "A dark cone of drooping boughs down to the ground.",
            Preset::WhitePine => "A white pine: flat, layered tiers of soft grey-green needles.",
            Preset::BlueSpruce => "A blue spruce: a stiff, broad cone of silver-blue needles.",
            Preset::Bush => "A low shrub of many stems, leafy all over.",
            Preset::Boxwood => "A rounded boxwood: a dense ball of tiny leaves.",
            Preset::Juniper => "A spreading juniper: a low, wide shrub of needle sprays.",
            Preset::PineSapling => "A young pine, a few units tall, in whorls of needles.",
            Preset::Bramble => "A wild bramble: arching canes in pink-white flower.",
            Preset::BerryShrub => "A berry shrub: an open bush with bunches of dark berries.",
            Preset::BaldCypress => {
                "A bald cypress: a narrow crown of feathery needles over a flared, fluted foot."
            }
            Preset::SwampTupelo => {
                "A swamp tupelo: a rounded crown on a trunk swollen at its foot."
            }
            Preset::MontereyCypress => {
                "A Monterey cypress: a windswept, flat-topped crown of dark needles."
            }
            Preset::SeaGrape => "A sea grape: a small, leaning seaside tree of big round leaves.",
            Preset::Banksia => {
                "A coastal banksia: a small, stiff grey-green tree with yellow flowers."
            }
            Preset::CoconutPalm => {
                "A coconut palm: a slender, curving trunk under long, arching fronds."
            }
            Preset::FanPalm => "A fan palm: a stout trunk under a round crown of stiff fans.",
            Preset::TreeFern => "A tree fern: a short, thick trunk under wide, lacy fronds.",
            Preset::JoshuaTree => {
                "A Joshua tree: a shaggy trunk forking into stout arms tipped with spiky balls."
            }
            Preset::Dead => "A bare, broken, weathered tree.",
        }
    }

    /// The name of its recipe and model files (no spaces).
    pub fn file_stem(self) -> String {
        self.name().replace(' ', "")
    }
}

impl TreeRecipe {
    /// A palm or tree fern of `preset`: an unbranched `trunk` of smooth
    /// `bark` colour under a crown of `fronds` of `color`. Its leaves are
    /// its fronds, so it has no leaf clusters.
    fn palm(preset: Preset, trunk: Trunk, bark: [f32; 3], fronds: Fronds, color: [f32; 3]) -> Self {
        let mut recipe = TreeRecipe::preset(Preset::Dead);
        recipe.name = preset.name().to_owned();
        recipe.levels.clear();
        recipe.growth = Growth::default();
        recipe.trunk = Trunk {
            buttress: 0.0,
            relief: 0.03,
            relief_ridges: 16,
            root_spread: 0.4,
            ..trunk
        };
        recipe.bark = Bark {
            color: bark,
            ..BarkLook::named("Smooth").bark()
        };
        LeafLook::named("Plain blades").apply(&mut recipe.leaves);
        recipe.leaves.enabled = false;
        recipe.leaves.color = color;
        // Big flat blades mirror the sky less when rough.
        recipe.leaves.roughness = 0.75;
        recipe.fronds = Some(fronds);
        recipe
    }

    pub fn preset(preset: Preset) -> Self {
        Self::built(preset, false)
    }

    /// `preset`'s recipe; with `as_passed`, the species as it passed its
    /// reviews before it grew to its real height (the Oak 2026-12-29, the
    /// Poplar, Willow, pines and spruces 2026-12-31), which the default
    /// recipe and the trees grown from them keep (the Monterey Cypress, Sea
    /// Grape and Banksia from the Oak, the Bald Cypress from the Spruce, the
    /// Pine Sapling from the White Pine).
    fn built(preset: Preset, as_passed: bool) -> Self {
        let recipe = Self::built_as_passed(preset, as_passed);
        if as_passed {
            recipe
        } else {
            recipe.at_real_height(preset)
        }
    }

    /// [`Self::built`], before the species that grew to their real heights
    /// on 2026-12-31 do ([`Self::at_real_height`]).
    fn built_as_passed(preset: Preset, old_oak: bool) -> Self {
        let level = BranchLevel::default();
        let twigs = BranchLevel {
            name: "Twigs".to_owned(),
            count: 7,
            start: 0.2,
            end: 1.0,
            angle: 45.0,
            angle_spread: 15.0,
            length: 0.35,
            length_along: Curve::new(&[[0.0, 1.0], [1.0, 0.5]]),
            radius: 0.5,
            tip_radius: 0.3,
            gravity: 0.15,
            upward: 0.25,
            randomness: 0.4,
            ..level.clone()
        };
        let base = TreeRecipe {
            format: TREE_FORMAT,
            name: preset.name().to_owned(),
            seed: 1,
            trunk: Trunk::default(),
            levels: Vec::new(),
            pipe: 0.6,
            growth: Growth::default(),
            mesh: MeshDetail::default(),
            bark: Bark::default(),
            leaves: Leaves::default(),
            fronds: None,
        };
        match preset {
            Preset::Oak => {
                let recipe = Self::oak_as_it_passed(base, &level, &twigs);
                if old_oak { recipe } else { recipe.real_oak() }
            }
            Preset::Pine => TreeRecipe {
                trunk: Trunk {
                    length: 38.0,
                    radius: 0.72,
                    tip_radius: 0.05,
                    // Flared into its roots, not a cut pipe.
                    flare: 0.8,
                    lean: 4.0,
                    wobble: 0.5,
                    buttress: 0.3,
                    // Deep, rough plates low down.
                    relief: 0.1,
                    relief_ridges: 18,
                    ..Trunk::default()
                },
                levels: vec![
                    // Boughs in eight loose, uneven whorls up the top three
                    // quarters, the lowest dead stubs; thick at the trunk,
                    // they dip a little and curve up, the middle ones
                    // longest, the top ones short, so the crown is widest
                    // half way up under a rounded top.
                    BranchLevel {
                        count: 36,
                        whorls: 8,
                        bare_below: 0.32,
                        start: 0.22,
                        end: 1.06,
                        angle: 80.0,
                        angle_spread: 15.0,
                        length: 0.33,
                        length_along: Curve::new(&[
                            [0.0, 0.65],
                            [0.4, 0.85],
                            [0.6, 1.0],
                            [0.85, 0.5],
                            [1.0, 0.15],
                        ]),
                        radius: 0.55,
                        gravity: 0.2,
                        upward: 0.3,
                        randomness: 0.6,
                        ..level.clone()
                    },
                    // Short side twigs out level to each side of a bough's
                    // outer two thirds (turned half round each time, so in
                    // one plane), each with its own small tufts: a pad of
                    // many overlapping tufts with ragged edges, turned up
                    // a little at the tips so they round off.
                    BranchLevel {
                        count: 22,
                        // On the boughs' outer parts, so each tier is a
                        // shelf with shade under it.
                        start: 0.35,
                        angle: 60.0,
                        roll: 180.0,
                        length: 0.3,
                        gravity: 0.0,
                        upward: 0.5,
                        terminal: true,
                        ..twigs.clone()
                    },
                ],
                pipe: 0.3,
                bark: Bark {
                    twist: 2.0,
                    // A Scots pine: dark grey-brown plates low on the trunk, thin
                    // flaking orange bark from about half way up (Paul's
                    // reference sheet).
                    color: [0.85, 0.8, 0.76],
                    upper: Some(UpperBark {
                        // Above 1 in green and red: the smooth bark's
                        // picture is pale grey, a Scots pine's top is orange.
                        color: [1.6, 0.75, 0.35],
                        roughness: 0.85,
                        texture: textures::SMOOTH_BARK.to_owned(),
                        normal_map: textures::SMOOTH_BARK_NORMAL.to_owned(),
                        orm_map: textures::SMOOTH_BARK_ORM.to_owned(),
                        from: 0.22,
                        ragged: 0.3,
                        // Mixed in tongues a hand wide over about four metres,
                        // ever more orange going up, so the bare trunk turns
                        // from grey-brown to orange gradually.
                        blend: 0.15,
                    }),
                    ..BarkLook::named("Plated (pine)").bark()
                },
                // Tufts: each four cards of shoots (needles 5 to 7 cm, as a
                // Scots pine's, on cards about 40 cm high, give or take a
                // third) fanned round its twig, so it stays spiky from every
                // side and in the farther copies (wide cards of needles
                // melted into leaf-shaped blobs, 2026-12-25), all along the
                // twigs and the boughs' outer two thirds; light that follows
                // the crown a little, so it is one green.
                leaves: Leaves {
                    clusters: 5.5,
                    per_cluster: 4,
                    size: 1.2,
                    size_jitter: 0.2,
                    spread: 60.0,
                    droop: 0.0,
                    fold: 0.0,
                    face_out: 0.1,
                    twig_start: 0.0,
                    limb_start: 0.4,
                    // Up the top the tufts turn up along the leader, a
                    // pointed shoot rather than a ball.
                    top_scale: 0.8,
                    top_lift: 0.6,
                    crossed: 0.0,
                    // Gaps in the crown, where its orange limbs show.
                    pockets: 0.3,
                    pocket_size: 6.0,
                    shade_thinning: 0.6,
                    translucency: 0.55,
                    color: [0.29, 0.4, 0.18],
                    // Lying half flat along the twigs, face up, so each tier
                    // is a pad lit on top and shaded under (the light
                    // following each card more than the crown).
                    flat: 0.5,
                    soft_normals: 0.4,
                    ..LeafLook::named("Pine needles (any color)").leaves()
                },
                // Grown, its limbs looped and its crown came out a round
                // broadleaf's: placed level by level.
                growth: Growth {
                    method: GrowthMethod::Levels,
                    crown_base: 0.4,
                    crown_width: 0.34,
                    widest: 0.62,
                    fullness: 2.8,
                    lobes: 1.0,
                    lobe_size: 0.2,
                    gaps: 0.6,
                    tiers: 0,
                    stubs: 6,
                    buds: 700,
                    reach: 0.13,
                    kill: 0.035,
                    step: 0.014,
                    leader: 0.7,
                    up: 0.16,
                    straightness: 0.5,
                    droop: 0.12,
                    fan: 0.0,
                    stems: 0,
                    clump: 0.0,
                    crooked: 0.7,
                    exponent: 2.3,
                    prune: 0.7,
                    twigs: 1.2,
                    twig_length: 0.9,
                    twig_droop: 0.2,
                    variety: 0.5,
                    scaffolds: 5,
                    sprouting: 4,
                    leafy_below: 1.5,
                },
                mesh: MeshDetail {
                    // Its tufts stand out on short stalks: shallower shells.
                    lods: MeshDetail::default()
                        .lods
                        .into_iter()
                        .zip([0.45, 0.5, 0.6])
                        .map(|(lod, shell)| LodDetail { shell, ..lod })
                        .collect(),
                    // Its tufts of many narrow cards (about 100,000).
                    triangles: 110_000,
                    ..MeshDetail::default()
                },
                ..base
            },
            Preset::Birch => {
                let mut recipe = TreeRecipe {
                    trunk: Trunk {
                        length: 30.0,
                        // A slim trunk with a slight flare at its foot (2026-12-28
                        // review).
                        radius: 0.35,
                        tip_radius: 0.08,
                        flare: 0.5,
                        lean: 5.0,
                        wobble: 0.4,
                        buttress: 0.05,
                        relief: 0.015,
                        ..Trunk::default()
                    },
                    levels: vec![
                        BranchLevel {
                            count: 12,
                            start: 0.35,
                            angle: 40.0,
                            length: 0.4,
                            radius: 0.45,
                            gravity: 0.2,
                            upward: 0.35,
                            ..level.clone()
                        },
                        BranchLevel {
                            count: 8,
                            gravity: 0.9,
                            upward: 0.0,
                            ..twigs.clone()
                        },
                        BranchLevel {
                            name: "Fine twigs".to_owned(),
                            count: 6,
                            start: 0.3,
                            angle: 35.0,
                            length: 0.35,
                            gravity: 1.2,
                            upward: 0.0,
                            terminal: true,
                            ..twigs.clone()
                        },
                    ],
                    // A silver birch: white papery bark, its foot rough, dark
                    // and fissured (Paul's reference sheet).
                    bark: Bark {
                        color: [0.5, 0.48, 0.46],
                        upper: Some(UpperBark {
                            color: [1.0, 1.0, 1.0],
                            roughness: 0.8,
                            texture: textures::BIRCH_BARK.to_owned(),
                            normal_map: textures::BIRCH_BARK_NORMAL.to_owned(),
                            orm_map: textures::BIRCH_BARK_ORM.to_owned(),
                            from: 0.05,
                            // Only the foot is solid dark; above it the dark
                            // breaks into patches and tongues with white
                            // between, thinning out upward (2026-12-29 review
                            // against the reference trunk).
                            ragged: 0.3,
                            blend: 0.12,
                        }),
                        ..BarkLook::named("Rough (oak)").bark()
                    },
                    leaves: Leaves {
                        // Many small leaves, the crown dense inside with gaps only
                        // between its curtains (2026-12-28 review).
                        clusters: 4.0,
                        per_cluster: 7,
                        size: 0.28,
                        size_jitter: 0.25,
                        spread: 45.0,
                        droop: 0.55,
                        fold: 0.03,
                        face_out: 0.4,
                        twig_start: 0.1,
                        limb_start: 0.35,
                        pockets: 0.1,
                        pocket_size: 3.0,
                        flutter: 0.09,
                        top_scale: 1.35,
                        shade_thinning: 0.4,
                        color: sunlit([0.3, 0.38, 0.18]),
                        translucency: SUNLIT_TRANSLUCENCY,
                        ..LeafLook::named("Small (any color)").leaves()
                    },
                    mesh: MeshDetail {
                        lods: MeshDetail::default()
                            .lods
                            .into_iter()
                            // (few of its many small clusters, grown up to 2.4 to
                            // 2.6 times: fewer, bigger cards keep its far crown's
                            // cover where tiny ones thinned to nothing at 40 m;
                            // the farther copies with more room, as its leaves
                            // are small)
                            .zip([(0.15, 1.0, 2.4), (0.09, 1.9, 2.6), (0.06, 2.2, 2.6)])
                            .map(|(lod, (leaves, room, growth))| LodDetail {
                                leaves,
                                triangles: (lod.triangles as f32 * room) as u32,
                                growth,
                                ..lod
                            })
                            .collect(),
                        proxy: MeshDetail::default().proxy.map(|proxy| LodDetail {
                            triangles: 1_700,
                            ..proxy
                        }),
                        min_radius: 0.012,
                        // A full crown of smaller leaves (2026-12-25 review).
                        triangles: 100_000,
                        ..MeshDetail::default()
                    },
                    growth: Growth {
                        method: GrowthMethod::Grown,
                        // One leader above a narrow, uneven top, the crown widest in
                        // its lower part, and limbs of mixed lengths whose hanging
                        // curtains stand apart with sky between (2026-12-28).
                        crown_base: 0.25,
                        crown_width: 0.22,
                        widest: 0.28,
                        fullness: 1.8,
                        lobes: 0.9,
                        buds: 1400,
                        leader: 0.7,
                        // (its lowest limbs climbing steeply)
                        up: 0.8,
                        scaffolds: 5,
                        straightness: 0.7,
                        droop: 0.9,
                        exponent: 2.6,
                        prune: 0.5,
                        twigs: 2.0,
                        twig_length: 3.0,
                        twig_droop: 2.6,
                        reach: 0.15,
                        kill: 0.037,
                        step: 0.015,
                        lobe_size: 0.2,
                        crooked: 0.25,
                        variety: 1.5,
                        gaps: 0.7,
                        ..Growth::default()
                    },
                    ..base
                };
                // A silver birch at its real height, about 17 m (it was
                // 10.5 m, 2026-12-29 review): its limbs rising steeply and
                // only their fine outer twigs hanging, 1 to 2 m, in an uneven
                // oval crown widest in its lower third from about a quarter
                // of its height, full enough inside to hide the trunk's upper
                // half (the next review: it read as a weeping willow), in
                // 50 cm hanging shoots of real-size leaves (`bake.py`
                // `bake_birch`), on a trunk about 35 cm through.
                let sink = recipe.trunk.sink;
                recipe.set_height(BIRCH_HEIGHT);
                (recipe.trunk.sink, recipe.trunk.radius, recipe.trunk.flare) = (sink, 0.5, 0.3);
                let growth = &mut recipe.growth;
                // (narrowing to a soft point: its limbs leave the leader all the way
                // up, the low and middle ones longest, rising from the start)
                (growth.leader, growth.fullness, growth.widest) = (0.95, 1.0, 0.2);
                growth.scaffolds = 0;
                (growth.crown_base, growth.crown_width) = (0.27, 0.26);
                (growth.droop, growth.up, growth.gaps, growth.lobes) = (0.15, 0.9, 0.65, 1.0);
                growth.twig_length = 3.5;
                let leaves = &mut recipe.leaves;
                *leaves = Leaves {
                    size: BIRCH_SHOOT,
                    size_jitter: 0.4,
                    clusters: 3.4,
                    per_cluster: 3,
                    // (shoots every way under the crown, not in stripes)
                    droop: 0.6,
                    spread: 50.0,
                    limb_start: 0.15,
                    // (the trunk showing through here and there: a
                    // fuller crown read as a solid ball)
                    shade_thinning: 0.45,
                    pockets: 0.35,
                    pocket_size: 4.0,
                    ..leaves.clone()
                };
                LeafLook::named("Birch (any color)").apply(leaves);
                leaves.color = sunlit([0.3, 0.38, 0.18]);
                leaves.translucency = SUNLIT_TRANSLUCENCY;
                recipe.mesh.triangles = 100_000;
                for (lod, triangles) in recipe.mesh.lods.iter_mut().zip([12_000, 5_000, 1_500]) {
                    lod.triangles = triangles;
                }
                recipe
            }
            // An open-grown sugar maple at its real height, about 20 m: a
            // short trunk forking low into five strong limbs rising into a
            // crown about as wide as tall, in layered leaf masses. Its
            // leaves are real-sized, 10 to 15 cm, so each card is a whole
            // 90 cm shoot of about 35 of them ("Maple" look); a card per
            // leaf took more than the nearest copy's 100,000 triangles to
            // cover a crown that big and still read half bare (2026-12-29
            // review, beside a photo of a sugar maple).
            Preset::Maple => {
                let mut recipe = Self::maple_as_it_passed(base, &level, &twigs);
                // Sunk as deep as before: the foot of a big tree goes no
                // deeper into the ground than a small one's.
                let sink = recipe.trunk.sink;
                recipe.set_height(MAPLE_HEIGHT);
                recipe.trunk.sink = sink;
                // About 0.73 m across at chest height and 1.1 m at the
                // ground, as a 20 m street sugar maple is (0.6 to 0.8 m; the
                // forest's 27 to 37 m ones are 0.8 to 0.9, Silvics of North
                // America): it was 1.2 m, reading as a baobab beside a road
                // (the street review, 2026-12-30).
                recipe.trunk.radius = 0.95;
                // Its foot swells modestly, over a couple of metres, not
                // just where it meets the ground.
                (recipe.trunk.flare, recipe.trunk.flare_height) = (0.4, 5.0);
                // Four strong limbs (a steeper pipe rule keeps them thick)
                // leaving the trunk a metre or so apart from about 3 m up,
                // rather than all from one point (the review after).
                let growth = &mut recipe.growth;
                (growth.crown_base, growth.crown_width, growth.widest) = (0.14, 0.45, 0.5);
                (growth.lobes, growth.lobe_size, growth.gaps) = (1.0, 0.25, 0.45);
                (growth.scaffolds, growth.leader, growth.up) = (4, 0.2, 0.6);
                growth.exponent = 2.8;
                // A sugar maple's grey-brown, furrowed bark, at its own size
                // whatever the tree's (the pine's plates read near black),
                // the oak's picture lightened: it is under a deep crown,
                // in shade nearly all day.
                recipe.bark = Bark {
                    color: [1.3, 1.2, 1.05],
                    twist: 0.3,
                    weathering: 0.15,
                    ..BarkLook::named("Rough (oak)").bark()
                };
                (recipe.leaves.size, recipe.leaves.clusters) = (MAPLE_SHOOT, 6.0);
                // A little darker and cooler than the passed Maple's, nearer
                // the photograph's (each shoot is lighter at its tip).
                recipe.leaves.color = sunlit([0.135, 0.205, 0.065]);
                // 100,000 triangles near, but its farther copies no more
                // than the old Maple's per crown of the same width: spaced
                // by its crown, a forest of them is about as many
                // triangles within 200 m as the old one, fewer past it.
                recipe.mesh.triangles = 100_000;
                for (lod, triangles) in recipe.mesh.lods.iter_mut().zip([12_000, 4_000, 1_200]) {
                    lod.triangles = triangles;
                }
                // Its second copy's clusters grown to cover for the ones it
                // leaves out, so it casts the sun's farther cascades' shadow
                // as dark as the first copy for three quarters of its card
                // area (`PLANT_SHADOW_LEVELS` in the renderer), and is a
                // fuller crown far off.
                recipe.mesh.lods[1].growth = 2.6;
                recipe
            }
            Preset::Willow => TreeRecipe {
                trunk: Trunk {
                    length: 21.0,
                    radius: 1.0,
                    tip_radius: 0.25,
                    lean: 6.0,
                    wobble: 0.9,
                    wobble_length: 10.0,
                    buttress: 0.45,
                    flare: 0.35,
                    ..Trunk::default()
                },
                levels: vec![
                    // Arching limbs from low on the trunk.
                    BranchLevel {
                        count: 9,
                        start: 0.35,
                        angle: 50.0,
                        angle_spread: 12.0,
                        length: 0.7,
                        length_along: Curve::new(&[[0.0, 1.0], [1.0, 0.6]]),
                        gravity: 0.5,
                        upward: 0.55,
                        randomness: 0.3,
                        ..level.clone()
                    },
                    BranchLevel {
                        name: "Limbs".to_owned(),
                        count: 5,
                        start: 0.3,
                        angle: 40.0,
                        length: 0.45,
                        gravity: 0.6,
                        upward: 0.2,
                        ..twigs.clone()
                    },
                    // The whips: long, thin and hanging straight down.
                    BranchLevel {
                        name: "Whips".to_owned(),
                        count: 6,
                        start: 0.2,
                        angle: 30.0,
                        angle_spread: 10.0,
                        length: 1.6,
                        length_along: Curve::new(&[[0.0, 1.0], [1.0, 0.7]]),
                        radius: 0.4,
                        tip_radius: 0.35,
                        gravity: 3.0,
                        upward: 0.0,
                        randomness: 0.1,
                        terminal: true,
                        ..twigs.clone()
                    },
                ],
                bark: Bark {
                    twist: 2.0,
                    weathering: 0.1,
                    color: [0.95, 0.86, 0.74],
                    ..BarkLook::named("Rough (oak)").bark()
                },
                leaves: Leaves {
                    clusters: 3.5,
                    per_cluster: 5,
                    size: 0.7,
                    size_jitter: 0.2,
                    spread: 15.0,
                    droop: 0.6,
                    fold: 0.02,
                    face_out: 0.15,
                    twig_start: 0.05,
                    limb_start: 0.7,
                    flutter: 0.1,
                    pockets: 0.4,
                    pocket_size: 4.0,
                    shade_thinning: 0.8,
                    color: sunlit([0.3, 0.37, 0.16]),
                    translucency: SUNLIT_TRANSLUCENCY,
                    ..LeafLook::named("Narrow (any color)").leaves()
                },
                mesh: MeshDetail {
                    min_radius: 0.012,
                    // The whips hang on the crown's outside, where no
                    // shell hides them, so the farther copies keep fewer.
                    lods: MeshDetail::default()
                        .lods
                        .into_iter()
                        .zip([0.25, 0.14, 0.07])
                        .map(|(lod, leaves)| LodDetail { leaves, ..lod })
                        .collect(),
                    // A full crown of smaller leaves (2026-12-25 review).
                    triangles: 100_000,
                    ..MeshDetail::default()
                },
                growth: Growth {
                    method: GrowthMethod::Grown,
                    crown_base: 0.28,
                    crown_width: 0.45,
                    widest: 0.6,
                    fullness: 2.0,
                    lobes: 0.3,
                    buds: 2600,
                    leader: 0.4,
                    up: 0.45,
                    straightness: 0.55,
                    droop: 0.6,
                    twigs: 2.5,
                    twig_length: 5.0,
                    twig_droop: 2.2,
                    reach: 0.28,
                    kill: 0.072,
                    step: 0.028,
                    lobe_size: 0.33,
                    crooked: 0.4,
                    scaffolds: 4,
                    sprouting: 8,
                    gaps: 0.4,
                    ..Growth::default()
                },
                ..base
            },
            Preset::Poplar => TreeRecipe {
                trunk: Trunk {
                    length: 36.0,
                    radius: 0.65,
                    tip_radius: 0.08,
                    flare: 0.35,
                    lean: 1.5,
                    wobble: 0.3,
                    buttress: 0.2,
                    ..Trunk::default()
                },
                levels: vec![
                    BranchLevel {
                        count: 20,
                        start: 0.15,
                        end: 0.97,
                        angle: 22.0,
                        angle_spread: 6.0,
                        length: 0.26,
                        length_along: Curve::new(&[[0.0, 0.7], [0.35, 1.0], [1.0, 0.35]]),
                        radius: 0.4,
                        gravity: 0.05,
                        upward: 0.5,
                        randomness: 0.15,
                        ..level.clone()
                    },
                    BranchLevel {
                        count: 10,
                        angle: 28.0,
                        length: 0.45,
                        gravity: 0.1,
                        upward: 0.4,
                        terminal: true,
                        ..twigs.clone()
                    },
                ],
                bark: Bark {
                    weathering: 0.1,
                    ..BarkLook::named("Smooth").bark()
                },
                leaves: Leaves {
                    clusters: 2.8,
                    per_cluster: 6,
                    size: 0.5,
                    size_jitter: 0.2,
                    spread: 40.0,
                    droop: 0.08,
                    fold: 0.03,
                    twig_start: 0.15,
                    limb_start: 0.3,
                    face_out: 0.45,
                    flutter: 0.12,
                    pockets: 0.3,
                    pocket_size: 2.5,
                    color: sunlit([0.26, 0.33, 0.15]),
                    translucency: SUNLIT_TRANSLUCENCY,
                    ..LeafLook::named("Small (any color)").leaves()
                },
                // A narrow crown is all shell: the farther copies leave
                // out a little less of its inside.
                mesh: MeshDetail {
                    lods: MeshDetail::default()
                        .lods
                        .into_iter()
                        .zip([0.4, 0.55, 0.65])
                        .map(|(lod, shell)| LodDetail { shell, ..lod })
                        .collect(),
                    // A full crown of smaller leaves (2026-12-25 review).
                    triangles: 100_000,
                    ..MeshDetail::default()
                },
                growth: Growth {
                    method: GrowthMethod::Grown,
                    crown_base: 0.15,
                    crown_width: 0.12,
                    widest: 0.32,
                    fullness: 1.7,
                    lobes: 0.6,
                    buds: 2600,
                    leader: 0.9,
                    up: 1.6,
                    straightness: 0.7,
                    twigs: 1.4,
                    twig_length: 0.8,
                    reach: 0.11,
                    kill: 0.03,
                    step: 0.014,
                    lobe_size: 0.07,
                    crooked: 0.15,
                    gaps: 0.45,
                    variety: 1.0,
                    ..Growth::default()
                },
                ..base
            },
            Preset::Spruce => TreeRecipe {
                trunk: Trunk {
                    length: 34.0,
                    // Slender, as the reference's (0.62 was twice as wide).
                    radius: 0.4,
                    tip_radius: 0.04,
                    // Its roots swell out under the trunk's foot.
                    flare: 0.55,
                    lean: 1.0,
                    wobble: 0.15,
                    buttress: 0.2,
                    relief: 0.04,
                    relief_ridges: 16,
                    ..Trunk::default()
                },
                levels: vec![
                    // Boughs in whorls of six down to a short bare foot,
                    // drooping from the trunk with their tips turned up,
                    // the whorls closer and shorter toward the top so the
                    // spire is solid; their lengths fitted to the
                    // reference's outline: a straight cone over a narrow
                    // spire, widest a fifth of the way up.
                    BranchLevel {
                        count: 144,
                        whorls: 24,
                        crowding: 0.6,
                        bare_below: 0.12,
                        start: 0.12,
                        // Right up to the tip, shortening steadily to it.
                        end: 1.0,
                        angle: 80.0,
                        angle_spread: 6.0,
                        length: 0.29,
                        length_along: Curve::new(&[
                            [0.0, 0.7],
                            [0.2, 0.85],
                            [0.45, 0.72],
                            [0.6, 0.62],
                            [0.7, 0.46],
                            [0.8, 0.32],
                            [0.9, 0.19],
                            [1.0, 0.09],
                        ]),
                        // Thick enough on the slender trunk for their finest
                        // twigs to be meshed.
                        radius: 0.46,
                        gravity: 0.4,
                        upward: 0.55,
                        // Little, so no bough strays far out of the cone.
                        randomness: 0.15,
                        ..level.clone()
                    },
                    // The hanging twigs of a Norway spruce's boughs, to each
                    // side of a bough's outer two thirds (turned half round
                    // each time, as the Pine's), so each bough is a frond
                    // and the crown reads in tiers with the trunk between.
                    BranchLevel {
                        count: 12,
                        start: 0.35,
                        angle: 70.0,
                        roll: 180.0,
                        length: 0.3,
                        // Hanging down like a curtain.
                        gravity: 1.2,
                        upward: 0.0,
                        terminal: true,
                        ..twigs.clone()
                    },
                ],
                // Low: its many boughs would double the slender trunk.
                pipe: 0.15,
                bark: Bark {
                    twist: 1.0,
                    // A spruce's scaly bark is greyer and darker than a pine's.
                    color: [0.62, 0.62, 0.66],
                    ..BarkLook::named("Plated (pine)").bark()
                },
                // Fans of shoots: flat cards of two triangles lying mostly
                // in each bough's plane along its twigs, pointing out and a
                // little up (as a feather), on the boughs' outer parts only,
                // so each tier is pale on top with deep shade under it, as
                // the photographs'; their light follows each card more than
                // the crown (2026-12-25 review).
                leaves: Leaves {
                    clusters: 5.0,
                    per_cluster: 3,
                    size: 1.25,
                    size_jitter: 0.2,
                    spread: 20.0,
                    droop: 0.0,
                    fold: 0.0,
                    face_out: 0.0,
                    flat: 0.7,
                    crossed: 0.0,
                    twig_start: 0.0,
                    // On the boughs' outer three quarters, so each tier has
                    // shade under it; up the top smaller and turned up along
                    // the leader, a pointed shoot.
                    limb_start: 0.25,
                    top_scale: 0.65,
                    top_lift: 0.9,
                    soft_normals: 0.4,
                    pocket_size: 2.0,
                    // A fresh mid green (the picture's shoot tips lighter).
                    color: [0.15, 0.24, 0.08],
                    ..LeafLook::named("Needles (any color)").leaves()
                },
                // Grown limbs left it a pole with sparse tufts: its
                // whorls are regular enough to place level by level.
                growth: Growth {
                    method: GrowthMethod::Levels,
                    crown_base: 0.1,
                    crown_width: 0.22,
                    widest: 0.05,
                    fullness: 1.0,
                    lobes: 0.3,
                    lobe_size: 0.12,
                    gaps: 0.15,
                    tiers: 13,
                    buds: 3800,
                    reach: 0.11,
                    kill: 0.03,
                    step: 0.014,
                    leader: 1.0,
                    up: 0.12,
                    straightness: 0.8,
                    droop: 0.5,
                    crooked: 0.1,
                    exponent: 2.5,
                    prune: 0.3,
                    twigs: 2.0,
                    twig_length: 1.2,
                    twig_droop: 1.6,
                    variety: 0.5,
                    ..Growth::default()
                },
                mesh: MeshDetail {
                    triangles: 110_000,
                    // Needles all along its boughs: the farther copies
                    // keep fewer.
                    lods: MeshDetail::default()
                        .lods
                        .into_iter()
                        .zip([(0.4, 0.4), (0.2, 0.5), (0.1, 0.6)])
                        .map(|(lod, (leaves, shell))| LodDetail {
                            leaves,
                            // A cone is mostly shell, as a narrow crown is.
                            shell,
                            ..lod
                        })
                        .collect(),
                    ..MeshDetail::default()
                },
                ..base
            },
            Preset::Bush => TreeRecipe {
                trunk: Trunk {
                    length: 4.5,
                    radius: 0.05,
                    tip_radius: 0.3,
                    flare: 0.1,
                    flare_height: 0.5,
                    lean: 4.0,
                    wobble: 0.15,
                    wobble_length: 3.0,
                    sink: 0.45,
                    buttress: 0.0,
                    relief: 0.0,
                    root_spread: 0.3,
                    ..Trunk::default()
                },
                levels: vec![
                    // Stems from the ground up, splaying out.
                    BranchLevel {
                        name: "Stems".to_owned(),
                        count: 9,
                        start: 0.1,
                        end: 0.6,
                        angle: 38.0,
                        angle_spread: 14.0,
                        length: 1.0,
                        length_along: Curve::new(&[[0.0, 1.0], [1.0, 0.7]]),
                        radius: 0.7,
                        tip_radius: 0.25,
                        gravity: 0.45,
                        upward: 0.2,
                        randomness: 0.35,
                        terminal: true,
                        ..level.clone()
                    },
                    BranchLevel {
                        count: 6,
                        start: 0.25,
                        angle: 45.0,
                        length: 0.45,
                        randomness: 0.45,
                        terminal: true,
                        ..twigs.clone()
                    },
                ],
                pipe: 0.25,
                // Grey-brown stems, not a birch's white (2026-12-25 review).
                bark: Bark {
                    // Warm grey-brown stems: darker, they read black.
                    color: [1.1, 1.0, 0.9],
                    ..BarkLook::named("Rough (oak)").bark()
                },
                leaves: Leaves {
                    // Each card a whole 25 cm shoot of paired leaves (as
                    // in the reference, every tip is one), down the stems
                    // and inside too (2026-12-29 review).
                    // (fewer shoots over its wider dome, so it costs about
                    // what it did)
                    clusters: 1.4,
                    per_cluster: 2,
                    size: 0.75,
                    size_jitter: 0.25,
                    spread: 25.0,
                    droop: 0.15,
                    fold: 0.1,
                    twig_start: 0.0,
                    limb_start: 0.0,
                    // Each shoot follows its branch, turned up toward the
                    // top (2026-12-29 review).
                    face_out: 0.25,
                    top_lift: 0.7,
                    // Bigger shoots on top, breaking its outline.
                    top_scale: 1.3,
                    // Some of the middle shoots left out, so gaps and
                    // stems show in its lower half (2026-12-29 review).
                    shade_thinning: 0.25,
                    pockets: 0.2,
                    pocket_size: 1.2,
                    // A deeper green than the trees': its card's tips are
                    // lighter already.
                    color: sunlit([0.18, 0.3, 0.12]),
                    translucency: SUNLIT_TRANSLUCENCY,
                    ..LeafLook::named("Shrub shoots (any color)").leaves()
                },
                // Its farther copies keep more leaves and finer shoots: from
                // 10 m it is its second copy, which was hollow inside.
                mesh: MeshDetail {
                    lods: MeshDetail::default()
                        .lods
                        .into_iter()
                        .zip([(0.22, 0.005), (0.16, 0.008), (0.1, 0.012)])
                        .map(|(lod, (leaves, min_radius))| LodDetail {
                            leaves,
                            min_radius,
                            ..lod
                        })
                        .collect(),
                    triangles: 60_000,
                    ..shrub_mesh()
                },
                // A field bush (Paul's sheet): two dozen stems coming up a
                // hand's width apart across a clump a fifth of its width,
                // widest low down and leafy nearly to the ground, long
                // straight shoots of mixed heights with their leaves along
                // them breaking an open top, not a dome (2026-12-28
                // reviews; fewer leaves a cluster, held closer to the shoot).
                // Then wider (the next review): a dome about half again as
                // wide as tall over stems fanning up from a wider clump,
                // open below.
                growth: Growth {
                    clump: 0.4,
                    stems: 24,
                    fan: 0.4,
                    // Leafy from a fifth of its height up.
                    crown_base: 0.17,
                    crown_width: 0.5,
                    widest: 0.55,
                    lobes: 1.0,
                    lobe_size: 0.15,
                    gaps: 0.5,
                    variety: 0.8,
                    fullness: 1.6,
                    straightness: 0.9,
                    twig_length: 0.4,
                    leafy_below: 3.0,
                    prune: 0.2,
                    ..shrub_growth()
                },
                ..base
            },
            // An eastern white pine (Paul's conifer sheet): the tiered
            // pine this generator grew before the Pine became a Scots
            // pine, with a straight leader, dark grey bark all the way up
            // and soft, drooping blue-green needles.
            Preset::WhitePine => {
                let mut recipe = TreeRecipe::built(Preset::Pine, true);
                recipe.name = preset.name().to_owned();
                let trunk = &mut recipe.trunk;
                (trunk.lean, trunk.wobble) = (1.5, 0.2);
                // Slender, as the reference's; its roots spread under the
                // ground.
                (trunk.radius, trunk.flare, trunk.root_spread) = (0.45, 0.5, 0.8);
                recipe.bark.color = [0.5, 0.5, 0.54];
                recipe.bark.upper = None;
                // Separate flat tiers with sky between them in to the
                // trunk: eleven whorls of six nearly level limbs from a sixth
                // of the way up, crowding closer toward the top, long
                // through the middle so the crown is as full as the
                // reference's, then a long, even cone under a dense,
                // narrow point, fitted to the reference's limbs in
                // silhouette.
                let [boughs, twigs] = &mut recipe.levels[..] else {
                    unreachable!("the pine has boughs and twigs");
                };
                (boughs.count, boughs.whorls, boughs.crowding) = (66, 11, 0.5);
                (boughs.start, boughs.bare_below) = (0.18, 0.18);
                (boughs.angle, boughs.randomness) = (85.0, 0.3);
                (boughs.length, boughs.gravity, boughs.upward) = (0.38, 0.15, 0.1);
                boughs.length_along = Curve::new(&[
                    [0.0, 0.9],
                    [0.25, 0.95],
                    [0.5, 0.9],
                    [0.65, 0.72],
                    [0.8, 0.45],
                    [0.9, 0.25],
                    [1.0, 0.08],
                ]);
                // Many short twigs on the outer two thirds of each limb, so
                // each tier is a flat layer rather than a ball, turning up
                // toward their ends with a tuft of needles on their outer
                // half: small tufts with sky between them, not solid pads.
                (twigs.count, twigs.start, twigs.length) = (28, 0.33, 0.28);
                (twigs.angle, twigs.upward) = (55.0, 0.5);
                // Bundles of long needles in fans along the twigs, a soft
                // warm grey-green yellower at the lit tips. Stiff (two triangles
                // a card) so the budget holds many smaller cards and each
                // tier's edge stays feathery 24 m off. Light passes through
                // and follows the crown's shape more, so the lower tiers
                // stay grey-green instead of going near black.
                LeafLook::named("Long pine needles (any color)").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.droop, leaves.clusters) = (1.4, 0.0, 7.5);
                (leaves.per_cluster, leaves.twig_start) = (3, 0.55);
                (leaves.flat, leaves.limb_start) = (0.4, 0.33);
                // The top's tufts as big as the rest and not turned up, so
                // the top third is the same green, not paler.
                (leaves.top_lift, leaves.top_scale) = (0.0, 1.0);
                leaves.spread = 35.0;
                (leaves.color, leaves.translucency) = ([0.4, 0.5, 0.22], 0.8);
                leaves.soft_normals = 0.6;
                (leaves.pockets, leaves.shade_thinning) = (0.25, 0.6);
                recipe
            }
            // A Colorado blue spruce: the Norway spruce's cone, broader and
            // stiffer (its boughs and sprays hardly hang), silver-blue.
            Preset::BlueSpruce => {
                let mut recipe = TreeRecipe::built(Preset::Spruce, true);
                recipe.name = preset.name().to_owned();
                recipe.trunk.length = 28.0;
                // Slender at the ground, as the reference's; its roots
                // spread under the ground instead.
                (recipe.trunk.flare, recipe.trunk.root_spread) = (0.25, 0.9);
                let [boughs, twigs] = &mut recipe.levels[..] else {
                    unreachable!("the spruce has boughs and twigs");
                };
                // Stiff, nearly level boughs with their tips a little up,
                // whorls less crowded and boughs down to a short bare
                // foot, fitted to the reference's outline: a broad cone,
                // widest a third of the way up, under a pointed top.
                (boughs.length, boughs.gravity, boughs.upward) = (0.25, 0.15, 0.35);
                (boughs.start, boughs.bare_below, boughs.crowding) = (0.06, 0.06, 0.3);
                boughs.length_along = Curve::new(&[
                    [0.0, 0.85],
                    [0.15, 0.95],
                    [0.3, 0.85],
                    [0.45, 0.93],
                    [0.6, 0.55],
                    [0.7, 0.42],
                    [0.8, 0.3],
                    [0.9, 0.2],
                    [1.0, 0.1],
                ]);
                // Stiff twigs.
                (twigs.gravity, twigs.angle) = (0.3, 60.0);
                let leaves = &mut recipe.leaves;
                // An even silver blue-green (checked under a low sun from
                // the front), pale enough that its tips come close to the
                // photograph's under the tiers' shade.
                leaves.color = [0.4, 0.49, 0.51];
                leaves.translucency = 0.5;
                recipe
            }
            // A rounded boxwood shrub (Paul's sheet): the Bush's stems
            // under a dense, round ball of tiny leaves all over.
            Preset::Boxwood => {
                let mut recipe = old_bush(preset);
                recipe.trunk.length = 1.8;
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.clusters, leaves.per_cluster) = (0.14, 4.0, 8);
                (leaves.pockets, leaves.shade_thinning) = (0.1, 0.4);
                leaves.color = [0.18, 0.25, 0.08];
                let growth = &mut recipe.growth;
                (growth.crown_width, growth.widest, growth.fullness) = (0.6, 0.5, 2.4);
                (growth.lobes, growth.gaps, growth.up) = (0.2, 0.1, 0.6);
                (growth.stems, growth.fan, growth.sprouting) = (14, 0.35, 6);
                (growth.twig_length, growth.twig_droop) = (0.4, 0.1);
                growth.leafy_below = Growth::default().leafy_below;
                recipe
            }
            // A spreading juniper (Paul's conifer sheet): the Bush's
            // stems leaning far out, low and wide, in needle sprays.
            Preset::Juniper => {
                let mut recipe = old_bush(preset);
                recipe.trunk.length = 2.8;
                LeafLook::named("Needles (any color)").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                // Smaller than a spruce's: the straight shoots are long
                // cards, and the mound stays low.
                (leaves.size, leaves.clusters, leaves.per_cluster) = (0.6, 3.0, 4);
                leaves.top_scale = 0.7;
                (leaves.spread, leaves.droop, leaves.face_out) = (25.0, 0.05, 0.3);
                // Feathery plumes reaching up and out, grey-green.
                leaves.pockets = 0.2;
                leaves.color = [0.11, 0.16, 0.1];
                let growth = &mut recipe.growth;
                // A mound of stems fanning up and out, ragged on top.
                (growth.crown_width, growth.widest, growth.fullness) = (1.1, 0.3, 1.6);
                (growth.up, growth.lobes, growth.gaps, growth.fan) = (0.6, 0.6, 0.3, 0.6);
                growth.twig_droop = 0.2;
                recipe
            }
            // A young pine in whorls (the sheet's saplings): the white
            // pine, five units tall, with fewer tiers and no dead stubs.
            Preset::PineSapling => {
                let mut recipe = TreeRecipe::built(Preset::WhitePine, true);
                recipe.name = preset.name().to_owned();
                recipe.set_height(5.0);
                (recipe.trunk.radius, recipe.trunk.sink) = (0.07, 0.35);
                // Four whorls of clear, upturned shoots from near the
                // ground, each a bottle brush of long needles all round it
                // (cards along the shoot, crossed), with no twigs: a few
                // years' growth.
                recipe.levels.truncate(1);
                let boughs = &mut recipe.levels[0];
                (boughs.count, boughs.whorls) = (20, 4);
                (boughs.start, boughs.bare_below) = (0.12, 0.12);
                (boughs.angle, boughs.upward, boughs.gravity) = (62.0, 0.2, 0.0);
                (boughs.randomness, boughs.crowding) = (0.15, 0.0);
                (boughs.length, boughs.radius) = (0.47, 0.4);
                boughs.length_along =
                    Curve::new(&[[0.0, 1.0], [0.4, 0.9], [0.8, 0.55], [1.0, 0.35]]);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.per_cluster, leaves.clusters) = (0.9, 3, 14.0);
                (leaves.spread, leaves.droop, leaves.face_out) = (35.0, 0.0, 0.0);
                (leaves.flat, leaves.crossed, leaves.limb_start) = (1.0, 1.0, 0.05);
                (leaves.top_lift, leaves.top_scale) = (0.9, 1.0);
                (leaves.pockets, leaves.shade_thinning) = (0.0, 0.0);
                // Needles all along its shoots, its own colour and light
                // (as it passed review), whatever the White Pine's are.
                leaves.twig_start = 0.0;
                (leaves.color, leaves.translucency, leaves.soft_normals) =
                    ([0.29, 0.4, 0.17], 0.6, 0.4);
                recipe.mesh.triangles = 20_000;
                // Its stiff needle cards are as cheap near as far, so the
                // farther copies keep fewer, to draw fewer layers.
                // Its shoots are thinner than a big tree's twigs: the
                // farther copies keep their wood, or the brushes float.
                for (lod, (keep, thinnest)) in
                    recipe
                        .mesh
                        .lods
                        .iter_mut()
                        .zip([(0.5, 0.01), (0.3, 0.015), (0.2, 0.02)])
                {
                    (lod.leaves, lod.min_radius) = (keep, thinnest);
                }
                recipe
            }
            // A wild flowering bramble (Paul's deciduous sheet): the
            // Bush's stems, low, wide and arching over, flowering on its
            // sunny outside.
            Preset::Bramble => {
                let mut recipe = old_bush(preset);
                recipe.trunk.length = 2.3;
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.droop) = (0.2, 0.3);
                (leaves.clusters, leaves.per_cluster) = (3.0, 6);
                (leaves.pockets, leaves.color) = (0.3, [0.24, 0.31, 0.13]);
                leaves.blossoms = Some(Blossoms {
                    kind: BlossomKind::Flowers,
                    share: 0.35,
                    count: 2,
                    size: 0.26,
                    color: [1.0, 0.78, 0.84],
                    roughness: 0.75,
                });
                let growth = &mut recipe.growth;
                (growth.crown_width, growth.widest, growth.fullness) = (0.7, 0.4, 1.8);
                (growth.up, growth.droop, growth.lobes, growth.gaps) = (0.05, 0.15, 0.8, 0.35);
                (growth.twig_droop, growth.twig_length, growth.leafy_below) = (1.2, 0.4, 1.8);
                (growth.stems, growth.sprouting) = (10, 6);
                recipe
            }
            // A berry shrub (the sheet's elderberry or hawthorn): the
            // Bush, more open, its bunches of glossy, near-black berries
            // hanging among the leaves.
            Preset::BerryShrub => {
                let mut recipe = old_bush(preset);
                recipe.trunk.length = 2.6;
                // Its compound leaves are broad ones.
                LeafLook::named("Broad (any color)").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.pockets, leaves.pocket_size) = (0.45, 0.5, 0.9);
                (leaves.clusters, leaves.per_cluster) = (2.2, 4);
                (leaves.shade_thinning, leaves.color) = (0.85, [0.18, 0.25, 0.08]);
                leaves.blossoms = Some(Blossoms {
                    kind: BlossomKind::Berries,
                    share: 0.25,
                    count: 14,
                    size: 0.12,
                    color: [0.06, 0.02, 0.08],
                    roughness: 0.3,
                });
                let growth = &mut recipe.growth;
                (growth.crown_width, growth.gaps, growth.lobes) = (0.6, 0.45, 0.8);
                (growth.widest, growth.fullness, growth.up) = (0.55, 1.5, 0.9);
                (growth.stems, growth.sprouting) = (10, 6);
                (growth.twig_length, growth.twig_droop, growth.leafy_below) = (0.4, 0.1, 1.8);
                recipe
            }
            // A bald cypress (Paul's swamp sheet): the spruce's leader,
            // in a few ragged tiers, on a flared, fluted foot, its soft
            // needles light green and hanging.
            Preset::BaldCypress => {
                let mut recipe = TreeRecipe::built(Preset::Spruce, true);
                recipe.name = preset.name().to_owned();
                let trunk = &mut recipe.trunk;
                (trunk.length, trunk.radius, trunk.flare, trunk.buttress) = (30.0, 0.7, 2.0, 0.9);
                recipe.bark = Bark {
                    color: [0.85, 0.68, 0.58],
                    ..BarkLook::named("Smooth").bark()
                };
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.droop, leaves.clusters) = (0.9, 0.55, 3.0);
                (leaves.pockets, leaves.pocket_size) = (0.45, 3.0);
                (leaves.flat, leaves.crossed) = (0.3, 0.5);
                // Light yellow-green and feathery (a deciduous conifer).
                leaves.color = [0.13, 0.18, 0.05];
                let growth = &mut recipe.growth;
                // Grown, not in the spruce's regular whorls: a few ragged
                // tiers in a wider crown.
                growth.method = GrowthMethod::Grown;
                (growth.tiers, growth.crown_base, growth.crown_width) = (8, 0.35, 0.5);
                (growth.widest, growth.fullness, growth.gaps, growth.lobes) = (0.55, 1.6, 0.4, 0.9);
                (growth.droop, growth.up) = (0.3, 0.05);
                (growth.crooked, growth.twig_droop) = (0.4, 1.8);
                recipe
            }
            // A swamp tupelo (the swamp sheet): the maple's crown, rounder
            // and higher, on a trunk swollen where it stands in water.
            Preset::SwampTupelo => {
                let mut recipe = Self::maple_as_it_passed(base, &level, &twigs);
                recipe.name = preset.name().to_owned();
                // (the Maple's crown and leaves as they were when it passed)
                recipe.growth = old_maple_growth();
                recipe.trunk.radius = 1.0;
                LeafLook::named("Broad (any color)").apply(&mut recipe.leaves);
                recipe.leaves.clusters = 1.5;
                (recipe.leaves.pockets, recipe.leaves.pocket_size) = (0.2, 3.0);
                let trunk = &mut recipe.trunk;
                (trunk.flare, trunk.buttress) = (1.0, 0.6);
                recipe.leaves.size = 1.0;
                // Grey-brown bark and lighter leaves (2026-12-25 review).
                recipe.bark = Bark {
                    color: [0.8, 0.76, 0.7],
                    ..BarkLook::named("Rough (oak)").bark()
                };
                recipe.leaves.color = [0.18, 0.25, 0.08];
                let growth = &mut recipe.growth;
                (growth.crown_base, growth.crown_width, growth.widest) = (0.38, 0.42, 0.5);
                recipe
            }
            // A Monterey cypress (the coastal sheet): the oak's spreading
            // limbs, low and leaning off the wind, under a flat top of
            // dark scale-needle sprays.
            Preset::MontereyCypress => {
                let mut recipe = TreeRecipe::built(Preset::Oak, true);
                recipe.name = preset.name().to_owned();
                recipe.set_height(16.0);
                recipe.trunk.lean = 9.0;
                LeafLook::named("Spruce needles").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.droop, leaves.pockets) = (1.0, 0.05, 0.6);
                leaves.color = [0.55, 0.72, 0.5];
                let growth = &mut recipe.growth;
                (growth.crown_base, growth.crown_width, growth.widest) = (0.4, 0.75, 0.8);
                (growth.fullness, growth.up, growth.gaps) = (2.0, 0.05, 0.55);
                recipe
            }
            // A sea grape (the coastal sheet): a small, leaning tree, its
            // short trunk parting low, in big, round, yellow-green leaves.
            Preset::SeaGrape => {
                let mut recipe = TreeRecipe::built(Preset::Oak, true);
                recipe.name = preset.name().to_owned();
                recipe.set_height(6.0);
                let trunk = &mut recipe.trunk;
                (trunk.lean, trunk.flare, trunk.sink) = (10.0, 0.4, 0.4);
                trunk.radius = 0.22;
                // A shrub's finer limbs and budget.
                recipe.mesh = small_tree_mesh();
                LeafLook::named("Broad (any color)").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.per_cluster, leaves.clusters) = (0.75, 3, 1.0);
                (leaves.pockets, leaves.pocket_size) = (0.4, 1.0);
                leaves.color = [0.16, 0.24, 0.05];
                let growth = &mut recipe.growth;
                (growth.crown_base, growth.crown_width, growth.gaps) = (0.3, 0.45, 0.6);
                recipe
            }
            // A coastal banksia (the coastal sheet): a small, stiff tree of
            // narrow grey-green leaves with yellow flowers.
            Preset::Banksia => {
                let mut recipe = TreeRecipe::built(Preset::Oak, true);
                recipe.name = preset.name().to_owned();
                recipe.set_height(5.0);
                let trunk = &mut recipe.trunk;
                (trunk.radius, trunk.flare, trunk.sink) = (0.2, 0.4, 0.4);
                // A shrub's finer limbs and budget.
                recipe.mesh = small_tree_mesh();
                LeafLook::named("Narrow (willow)").apply(&mut recipe.leaves);
                let leaves = &mut recipe.leaves;
                (leaves.size, leaves.droop, leaves.spread) = (0.45, 0.05, 50.0);
                leaves.color = [0.6, 0.7, 0.55];
                leaves.blossoms = Some(Blossoms {
                    kind: BlossomKind::Flowers,
                    share: 0.12,
                    count: 1,
                    size: 0.3,
                    color: [1.0, 0.78, 0.25],
                    roughness: 0.8,
                });
                let growth = &mut recipe.growth;
                (growth.crown_base, growth.crown_width, growth.gaps) = (0.35, 0.45, 0.45);
                recipe
            }
            // The tropical sheet's palms and tree fern: one unbranched
            // trunk and a crown of fronds at its top.
            Preset::CoconutPalm => TreeRecipe::palm(
                preset,
                Trunk {
                    length: 20.0,
                    radius: 0.36,
                    tip_radius: 0.7,
                    flare: 0.7,
                    lean: 12.0,
                    wobble: 1.6,
                    wobble_length: 40.0,
                    // Shallow enough that its leant foot stays at the
                    // depth it was sunk to.
                    sink: 0.4,
                    ..Trunk::default()
                },
                [0.95, 0.88, 0.78],
                Fronds {
                    kind: FrondKind::Feather,
                    count: 22,
                    length: 5.5,
                    rise: 65.0,
                    droop: 0.75,
                    width: 0.16,
                    leaflets: 44,
                },
                [0.2, 0.29, 0.06],
            ),
            Preset::FanPalm => TreeRecipe::palm(
                preset,
                Trunk {
                    length: 9.0,
                    radius: 0.5,
                    tip_radius: 0.85,
                    flare: 0.5,
                    lean: 3.0,
                    wobble: 0.3,
                    ..Trunk::default()
                },
                [0.8, 0.7, 0.6],
                Fronds {
                    kind: FrondKind::Fan,
                    count: 30,
                    length: 3.4,
                    rise: 80.0,
                    droop: 0.4,
                    width: 0.45,
                    leaflets: 24,
                },
                [0.15, 0.24, 0.08],
            ),
            Preset::TreeFern => TreeRecipe::palm(
                preset,
                Trunk {
                    length: 6.0,
                    radius: 0.38,
                    tip_radius: 0.95,
                    flare: 0.6,
                    lean: 4.0,
                    wobble: 0.3,
                    ..Trunk::default()
                },
                [0.55, 0.45, 0.38],
                Fronds {
                    kind: FrondKind::Feather,
                    count: 16,
                    length: 3.6,
                    rise: 40.0,
                    droop: 0.3,
                    width: 0.26,
                    leaflets: 56,
                },
                [0.18, 0.3, 0.06],
            ),
            // The desert sheet's Joshua tree: a trunk forking twice or
            // three times into stout, crooked arms, a rosette of blades on
            // every arm's end.
            Preset::JoshuaTree => {
                let mut recipe = TreeRecipe::palm(
                    preset,
                    Trunk {
                        length: 3.2,
                        radius: 0.32,
                        tip_radius: 0.75,
                        flare: 0.5,
                        lean: 5.0,
                        wobble: 0.3,
                        ..Trunk::default()
                    },
                    [0.38, 0.32, 0.25],
                    Fronds {
                        kind: FrondKind::Blades,
                        count: 96,
                        length: 0.95,
                        rise: 90.0,
                        droop: 0.45,
                        width: 0.08,
                        leaflets: 4,
                    },
                    [0.16, 0.21, 0.08],
                );
                recipe.bark = Bark {
                    color: [1.0, 0.92, 0.8],
                    ..BarkLook::named("Rough (oak)").bark()
                };
                let arm = BranchLevel {
                    name: "Arms".to_owned(),
                    count: 2,
                    // Forks at the limb's end, as a Joshua tree's do.
                    start: 1.0,
                    end: 1.0,
                    angle: 34.0,
                    angle_spread: 12.0,
                    length: 0.7,
                    length_along: Curve::new(&[[0.0, 1.0], [1.0, 1.0]]),
                    radius: 0.9,
                    tip_radius: 0.8,
                    gravity: 0.0,
                    upward: 0.5,
                    randomness: 0.45,
                    ..BranchLevel::default()
                };
                // Each arm about as thick as the limb it forks from, with
                // no lip where they meet.
                recipe.pipe = 0.0;
                // Stout, round arms, finely ringed, at a small tree's budget.
                recipe.mesh = MeshDetail {
                    segment_length: 0.3,
                    radial_per_stud: 12.0,
                    radial_min: 8,
                    base_height: 1.5,
                    triangles: 20_000,
                    ..MeshDetail::default()
                };
                recipe.levels = vec![
                    // Two arms and the trunk carried on: a three-way fork.
                    BranchLevel {
                        count: 2,
                        length: 0.6,
                        terminal: true,
                        ..arm.clone()
                    },
                    BranchLevel {
                        count: 1,
                        terminal: true,
                        ..arm
                    },
                ];
                recipe
            }
            Preset::Dead => TreeRecipe {
                trunk: Trunk {
                    length: 22.0,
                    radius: 1.0,
                    tip_radius: 0.35,
                    lean: 8.0,
                    wobble: 1.0,
                    buttress: 0.25,
                    buttress_count: 4,
                    relief: 0.06,
                    relief_ridges: 10,
                    broken: true,
                    flare: 0.25,
                    root_spread: 0.4,
                    ..Trunk::default()
                },
                levels: vec![
                    BranchLevel {
                        count: 14,
                        start: 0.25,
                        angle: 50.0,
                        angle_spread: 20.0,
                        length: 0.35,
                        tip_radius: 0.4,
                        gravity: 0.1,
                        randomness: 0.5,
                        broken: 0.5,
                        ..level.clone()
                    },
                    BranchLevel {
                        count: 7,
                        tip_radius: 0.5,
                        randomness: 0.6,
                        broken: 0.5,
                        ..twigs
                    },
                ],
                bark: Bark {
                    twist: 3.0,
                    weathering: 0.9,
                    weathering_from: 0.25,
                    ..BarkLook::named("Rough (oak)").bark()
                },
                leaves: Leaves {
                    enabled: false,
                    ..Leaves::default()
                },
                // Bare limbs are seen whole: rounder twigs, its triangles
                // spent on wood.
                mesh: MeshDetail {
                    radial_min: 4,
                    ..MeshDetail::default()
                },
                growth: Growth {
                    method: GrowthMethod::Grown,
                    crown_base: 0.3,
                    crown_width: 0.3,
                    lobes: 0.7,
                    gaps: 0.55,
                    buds: 1000,
                    leader: 0.7,
                    up: 0.5,
                    straightness: 0.3,
                    prune: 0.9,
                    twigs: 0.0,
                    twig_length: 0.8,
                    reach: 0.23,
                    kill: 0.06,
                    step: 0.023,
                    lobe_size: 0.27,
                    crooked: 0.8,
                    stubs: 4,
                    ..Growth::default()
                },
                ..base
            },
        }
    }

    /// The tree grown to its species' real height, keeping its shape
    /// ([`TreeRecipe::set_height`]), for the species that were 40 to 60% of
    /// it until 2026-12-31: a Lombardy poplar about 22 m, a weeping willow
    /// 14 m, a Scots pine 22 m, an eastern white pine 25 m, a Norway spruce
    /// 25 m and a Colorado blue spruce 17 m, each in the middle of the
    /// heights a grown one reaches in a park or a forest. Its foot is sunk
    /// as deep as before: a big tree's goes no deeper than a small one's.
    /// Any other tree as it is.
    fn at_real_height(mut self, preset: Preset) -> Self {
        // Each trunk's radius too, so it is as thick at chest height as a
        // real one that tall (0.9 m across for the willow, 0.65 the
        // poplar, 0.5 the Scots pine, 0.75 the white pine, 0.5 the
        // spruce, 0.4 the blue spruce): scaled with the rest, most came
        // out half again as thick.
        let (height, radius) = match preset {
            Preset::Poplar => (POPLAR_HEIGHT, 0.82),
            Preset::Willow => (WILLOW_HEIGHT, 1.12),
            Preset::Pine => (PINE_HEIGHT, 0.59),
            Preset::WhitePine => (WHITE_PINE_HEIGHT, 0.81),
            Preset::Spruce => (SPRUCE_HEIGHT, 0.55),
            Preset::BlueSpruce => (BLUE_SPRUCE_HEIGHT, 0.47),
            _ => return self,
        };
        let sink = self.trunk.sink;
        self.set_height(height);
        // Its limbs are shares of the trunk, so they slim with it: which
        // are too thin to make slims as well, or the finest twigs and
        // their needles went (the Pine's nearest copy lost a third).
        let slim = radius / self.trunk.radius;
        (self.trunk.sink, self.trunk.radius) = (sink, radius);
        self.mesh.min_radius *= slim;
        for lod in self.mesh.lods.iter_mut().chain(&mut self.mesh.proxy) {
            lod.min_radius *= slim;
        }
        if matches!(preset, Preset::Spruce) {
            // Its roots spread a little more under its foot: on the
            // longer flare they came to just under 1.3 times its radius
            // at the ground.
            self.trunk.root_spread = 0.45;
            // Nearly solid from the ground up, as a grown Norway spruce
            // is: made twice as tall, its 24 whorls were far apart and
            // its needles only on the boughs' outer three quarters, so the
            // trunk and sky showed all the way through (the real-height
            // review, 2026-12-31). Half as many whorls again, more needle
            // sprays a twig, further in and fewer of the inner ones left
            // out, at the same budget; its second copy, which casts its
            // shadow, has less card area than before (21,800 square units
            // against 27,200), its cards grown less.
            let [boughs, twigs] = &mut self.levels[..] else {
                unreachable!("the spruce has boughs and twigs");
            };
            (boughs.count, boughs.whorls, twigs.count) = (204, 34, 14);
            let leaves = &mut self.leaves;
            (leaves.clusters, leaves.shade_thinning, leaves.limb_start) = (8.0, 0.35, 0.12);
        }
        self
    }

    /// The Oak as it passed its 2026-12-24 reviews, 26 units tall: the
    /// default recipe's, the Monterey Cypress's, Sea Grape's and Banksia's
    /// starting point, and the Oak's before it grows to its real height.
    fn oak_as_it_passed(base: TreeRecipe, level: &BranchLevel, twigs: &BranchLevel) -> Self {
        TreeRecipe {
            trunk: Trunk {
                length: 26.0,
                radius: 1.6,
                tip_radius: 0.2,
                lean: 4.0,
                flare: 0.35,
                buttress: 0.3,
                ..Trunk::default()
            },
            levels: vec![
                BranchLevel {
                    count: 9,
                    start: 0.32,
                    angle: 58.0,
                    length: 0.6,
                    length_along: Curve::new(&[[0.0, 1.0], [0.6, 0.85], [1.0, 0.4]]),
                    gravity: 0.35,
                    upward: 0.3,
                    ..level.clone()
                },
                BranchLevel {
                    name: "Limbs".to_owned(),
                    count: 8,
                    angle: 50.0,
                    length: 0.5,
                    radius: 0.55,
                    tip_radius: 0.25,
                    gravity: 0.25,
                    upward: 0.2,
                    randomness: 0.35,
                    ..twigs.clone()
                },
                BranchLevel {
                    count: 8,
                    length: 0.4,
                    terminal: true,
                    ..twigs.clone()
                },
            ],
            bark: Bark {
                twist: 1.5,
                weathering: 0.2,
                // The scan is a neutral grey that reads blue-grey under the sky;
                // an oak's bark is a dark grey-brown (Paul's reference).
                color: [1.0, 0.88, 0.74],
                ..BarkLook::named("Rough (oak)").bark()
            },
            leaves: Leaves {
                clusters: 2.0,
                per_cluster: 5,
                size: 0.8,
                size_jitter: 0.2,
                spread: 55.0,
                droop: 0.12,
                fold: 0.04,
                face_out: 0.55,
                twig_start: 0.2,
                limb_start: 0.35,
                crossed: 0.35,
                pockets: 0.3,
                pocket_size: 5.0,
                shade_thinning: 0.55,
                soft_normals: 0.3,
                color: sunlit([0.17, 0.23, 0.08]),
                translucency: SUNLIT_TRANSLUCENCY,
                // The paintable sprays, a little lighter and warmer than the
                // measured summer green: an oak's sunlit crown (Paul,
                // 2026-12-24: "lift the leaf albedo slightly").
                ..LeafLook::named("Broad (any color)").leaves()
            },
            growth: Growth {
                method: GrowthMethod::Grown,
                crown_base: 0.24,
                crown_width: 0.5,
                widest: 0.4,
                fullness: 2.4,
                lobes: 1.0,
                gaps: 0.45,
                buds: 2200,
                leader: 0.42,
                up: 0.08,
                straightness: 0.45,
                droop: 0.05,
                exponent: 2.0,
                prune: 0.6,
                twigs: 2.0,
                twig_length: 1.2,
                twig_droop: 0.1,
                reach: 0.23,
                kill: 0.054,
                step: 0.021,
                lobe_size: 0.23,
                crooked: 0.9,
                scaffolds: 5,
                sprouting: 8,
                stubs: 3,
                ..Growth::default()
            },
            mesh: MeshDetail {
                // Its twigs carry the leaves at the crown's outside,
                // so the farther copies keep fewer.
                lods: MeshDetail::default()
                    .lods
                    .into_iter()
                    .zip([0.4, 0.2, 0.1])
                    .map(|(lod, leaves)| LodDetail { leaves, ..lod })
                    .collect(),
                // Its stout limbs take more of the stand-in, so it
                // has room for its cards still.
                proxy: MeshDetail::default().proxy.map(|proxy| LodDetail {
                    triangles: 1_800,
                    ..proxy
                }),
                // A full crown of smaller leaves (2026-12-25 review).
                triangles: 100_000,
                ..MeshDetail::default()
            },
            ..base
        }
    }

    /// An open-grown English oak at its real height, about 22 m (it was
    /// 9 m, 2026-12-29 review): a short, stout trunk under a broad crown
    /// about as wide as tall, in 60 cm shoots of real-size lobed leaves
    /// (`bake.py` `bake_oak`).
    fn real_oak(mut self) -> Self {
        let sink = self.trunk.sink;
        self.set_height(OAK_HEIGHT);
        self.trunk.sink = sink;
        // A trunk about 1.3 m through at chest height, not the 2.6 m that
        // scaling the old one gave.
        self.trunk.radius = 2.0;
        // Its crown in clumps on a few big, crooked limbs from low on the
        // trunk, with sky between (Paul's reference oak): the old crown
        // made big read as one dense dome.
        let growth = &mut self.growth;
        (growth.crown_base, growth.leader, growth.fullness) = (0.2, 0.15, 1.8);
        (growth.gaps, growth.lobe_size) = (0.45, 0.3);
        // A few heavy limbs at different heights, the trunk dividing into
        // them, leaving wide and wandering on without a sag (the next
        // review: they dipped in a U and hooked up), thick where they
        // join, over a foot of root ridges: standing out further, with
        // hollows between, running up to about 1.5 m (the next review: it
        // read as a smooth bell).
        (growth.scaffolds, growth.straightness, growth.up) = (4, 0.7, 0.25);
        self.mesh.collar = 0.7;
        (self.trunk.buttress, self.trunk.buttress_count) = (0.7, 6);
        self.trunk.buttress_height = 1.5 / 0.35;
        let leaves = &mut self.leaves;
        *leaves = Leaves {
            size: OAK_SHOOT,
            clusters: 4.0,
            per_cluster: 3,
            pockets: 0.45,
            pocket_size: 6.0,
            ..leaves.clone()
        };
        LeafLook::named("Oak (any color)").apply(leaves);
        leaves.color = sunlit([0.17, 0.23, 0.08]);
        leaves.translucency = SUNLIT_TRANSLUCENCY;
        // Its six roots each spanned only two or three of the foot's 64
        // corners, so where they met the ground the outline was straight
        // runs with sharp corners and their tips looked cut off (the foot
        // review, 2026-12-31): half as many again round the nearest copy's
        // foot round them off, for 3,400 more triangles there, which its
        // budget gets on top so its leaves keep theirs.
        self.mesh.base_radial = 6;
        self.mesh.triangles = 103_400;
        // (its big shoot cards grown more on the farther copies, which
        // keep fewer of them, so their outline stays full)
        for (lod, (triangles, growth)) in
            self.mesh
                .lods
                .iter_mut()
                .zip([(12_000, 2.2), (5_000, 2.6), (1_500, 2.6)])
        {
            (lod.triangles, lod.growth) = (triangles, growth);
        }
        self
    }

    /// The Maple as it passed its 2026-12-28 reviews, 22 units tall: the
    /// Swamp Tupelo's starting point, and the Maple's before it grows to
    /// its real height.
    fn maple_as_it_passed(base: TreeRecipe, level: &BranchLevel, twigs: &BranchLevel) -> Self {
        TreeRecipe {
            trunk: Trunk {
                length: 22.0,
                // Slim, and bare a little higher, so the crown stands on
                // a trunk rather than a pedestal (2026-12-29 review).
                radius: 0.55,
                tip_radius: 0.2,
                lean: 3.0,
                wobble: 0.5,
                // A maple's foot flares only a little: a column, not
                // a stump.
                flare: 0.3,
                buttress: 0.2,
                ..Trunk::default()
            },
            levels: vec![
                BranchLevel {
                    count: 8,
                    start: 0.3,
                    angle: 42.0,
                    angle_spread: 12.0,
                    length: 0.62,
                    // Longest in the middle: a dome.
                    length_along: Curve::new(&[[0.0, 0.8], [0.45, 1.0], [1.0, 0.45]]),
                    gravity: 0.2,
                    upward: 0.45,
                    ..level.clone()
                },
                BranchLevel {
                    name: "Limbs".to_owned(),
                    count: 6,
                    angle: 42.0,
                    length: 0.5,
                    gravity: 0.2,
                    upward: 0.35,
                    randomness: 0.35,
                    ..twigs.clone()
                },
                BranchLevel {
                    count: 8,
                    length: 0.4,
                    terminal: true,
                    ..twigs.clone()
                },
            ],
            bark: Bark {
                twist: 1.0,
                weathering: 0.15,
                ..BarkLook::named("Plated (pine)").bark()
            },
            leaves: Leaves {
                clusters: 1.2,
                per_cluster: 3,
                // Five-lobed leaves big enough on their card that the
                // lobes read 10 m off, what tells a maple from an oak.
                size: 2.3,
                size_jitter: 0.2,
                spread: 55.0,
                droop: 0.1,
                fold: 0.04,
                face_out: 0.6,
                twig_start: 0.2,
                limb_start: 0.35,
                crossed: 0.35,
                // Air between its leaf masses, as an open-grown maple
                // has (2026-12-28 review, beside a photo).
                pockets: 0.35,
                pocket_size: 2.5,
                color: sunlit([0.16, 0.24, 0.07]),
                translucency: SUNLIT_TRANSLUCENCY,
                ..LeafLook::named("Maple (any color)").leaves()
            },
            // An open-grown sugar maple: a short trunk putting out six
            // limbs over about a metre, one or two carrying on as
            // leaders, climbing steeply into a crown a little taller
            // than wide with a rounded top, broken into a few
            // overlapping leaf masses with a few small gaps of sky
            // between (2026-12-28 and 29 reviews; one big window read
            // as bare limbs).
            growth: Growth {
                crown_base: 0.3,
                crown_width: 0.37,
                widest: 0.45,
                fullness: 1.6,
                lobes: 0.9,
                lobe_size: 0.3,
                gaps: 0.4,
                variety: 0.6,
                leader: 0.35,
                up: 0.5,
                scaffolds: 6,
                stubs: 0,
                ..old_maple_growth()
            },
            mesh: MeshDetail {
                lods: MeshDetail::default()
                    .lods
                    .into_iter()
                    .zip([0.4, 0.2, 0.1])
                    .map(|(lod, leaves)| LodDetail { leaves, ..lod })
                    .collect(),
                ..MeshDetail::default()
            },
            ..base
        }
    }

    /// Reads a recipe from its file's text.
    pub fn from_json(text: &str) -> Result<TreeRecipe, String> {
        let recipe: TreeRecipe =
            serde_json::from_str(text).map_err(|error| format!("isn't a tree recipe: {error}"))?;
        if recipe.format > TREE_FORMAT {
            return Err(format!(
                "was written by a newer engine (format {}, this one reads {TREE_FORMAT})",
                recipe.format
            ));
        }
        Ok(recipe)
    }

    /// The recipe as its file's text.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("a recipe is plain data")
    }
}

/// How much more light a broadleaf's leaves let through in sun
/// ([`sunlit`]).
const SUNLIT_TRANSLUCENCY: f32 = 0.85;

impl TreeRecipe {
    /// `preset` at the size a street is planted with, if it has one: a
    /// younger, smaller tree whose crown is lifted clear of the cars and
    /// people under it, as a city prunes its street trees. Its leaves and
    /// bark are the species' own size (a young tree's leaves are as big as
    /// an old one's), and it keeps the species' name, so it opens in the
    /// Tree Studio as that species at this size. Insert ▸ Nature offers it
    /// beside the full-size tree.
    pub fn street_size(preset: Preset) -> Option<Self> {
        match preset {
            Preset::Maple => {
                let mut recipe = Self::preset(preset);
                let (sink, leaves, tile) =
                    (recipe.trunk.sink, recipe.leaves.size, recipe.bark.uv_tile);
                recipe.set_height(MAPLE_STREET_HEIGHT);
                (recipe.trunk.sink, recipe.leaves.size, recipe.bark.uv_tile) = (sink, leaves, tile);
                // 0.38 m across at chest height.
                recipe.trunk.radius = 0.5;
                // Its crown starts higher up the trunk and is narrower, so
                // its lowest leaves are 2.6 to 3.9 m up (seeds 0 to 5),
                // clear of a van's roof and a walker's head, and it is
                // about 10 m across, as tall as it is wide.
                (recipe.growth.crown_base, recipe.growth.crown_width) = (0.4, 0.32);
                // A smaller crown covered by fewer leaves. Its farther
                // copies' budgets go down with its crown, a sixth of the
                // full size's outline: at the full size's 12,000, 4,000 and
                // 1,200 they drew as much leaf card area as the full-size
                // tree's (32 layers deep instead of 7), so a street of them
                // would cast shadows as dear as the big trees'. At these
                // they're about as deep (10 layers and 7) and shade 98% of
                // the ground the crown covers, for a third of the card area.
                recipe.mesh.triangles = 60_000;
                for (lod, triangles) in recipe.mesh.lods.iter_mut().zip([4_000, 1_500, 600]) {
                    lod.triangles = triangles;
                }
                if let Some(proxy) = &mut recipe.mesh.proxy {
                    proxy.triangles = 600;
                }
                Some(recipe)
            }
            _ => None,
        }
    }
}

/// The street-size Maple's trunk in units, for a tree 10.5 to 12.5 m tall
/// ([`TreeRecipe::street_size`]).
const MAPLE_STREET_HEIGHT: f32 = 29.0;

/// The Maple's height in units: 20 m, an open-grown sugar maple's.
const MAPLE_HEIGHT: f32 = 57.0;
/// The Maple's card in units: a 90 cm shoot (the "Maple" look's).
const MAPLE_SHOOT: f32 = 2.6;

/// The Oak's height (22 m) and its cards' size: a 60 cm shoot.
const OAK_HEIGHT: f32 = 62.0;
const OAK_SHOOT: f32 = 1.8;

/// The heights, in units, of the species [`TreeRecipe::at_real_height`]
/// grows: their trunks, which their tops reach a little past (the
/// Poplar's leans a little under it).
const POPLAR_HEIGHT: f32 = 67.0;
const WILLOW_HEIGHT: f32 = 39.0;
const PINE_HEIGHT: f32 = 60.0;
const WHITE_PINE_HEIGHT: f32 = 68.0;
const SPRUCE_HEIGHT: f32 = 68.0;
const BLUE_SPRUCE_HEIGHT: f32 = 46.0;

/// The Birch's height (17 m) and its cards' size: a 50 cm shoot.
const BIRCH_HEIGHT: f32 = 53.0;
const BIRCH_SHOOT: f32 = 1.45;

/// A broadleaf's summer leaves as the reference photographs show them in
/// sun: `base`, the species' own colour, made warmer and lighter (more red
/// and green, less blue), so a crown reads yellow-green with its leaves
/// glowing against the sun rather than dark blue-green (2026-12-28
/// review). Every broadleaf takes the same change, with
/// [`SUNLIT_TRANSLUCENCY`].
fn sunlit(base: [f32; 3]) -> [f32; 3] {
    [base[0] * 1.6, base[1] * 1.56, base[2] * 0.64]
}

/// The Bush as it was before its 2026-12-28 reviews, named `preset`: the
/// shrubs grown from it keep its old stems, copies and leaves.
fn old_bush(preset: Preset) -> TreeRecipe {
    let mut recipe = TreeRecipe::preset(Preset::Bush);
    recipe.name = preset.name().to_owned();
    recipe.growth = shrub_growth();
    recipe.mesh = shrub_mesh();
    recipe.bark.color = [0.62, 0.55, 0.48];
    let leaves = &mut recipe.leaves;
    // (the small sprays, not the Bush's whole shoots since 2026-12-29)
    LeafLook::named("Small (any color)").apply(leaves);
    (leaves.face_out, leaves.top_lift, leaves.droop, leaves.fold) = (0.6, 0.0, 0.08, 0.04);
    (leaves.pocket_size, leaves.top_scale) = (0.8, 1.0);
    (leaves.shade_thinning, leaves.pockets) = (0.7, 0.45);
    (leaves.clusters, leaves.per_cluster, leaves.spread) = (3.2, 8, 60.0);
    (leaves.size, leaves.twig_start, leaves.limb_start) = (0.2, 0.1, 0.35);
    (leaves.color, leaves.translucency) = ([0.25, 0.32, 0.14], 0.45);
    recipe
}

/// The Bush's growth before its stems came up as a clump (2026-12-28):
/// the shrubs grown from the Bush keep it.
fn shrub_growth() -> Growth {
    Growth {
        method: GrowthMethod::Grown,
        crown_base: 0.15,
        crown_width: 0.6,
        widest: 0.55,
        fullness: 1.6,
        lobes: 0.6,
        gaps: 0.4,
        buds: 2600,
        leader: 0.0,
        up: 1.0,
        straightness: 0.5,
        twigs: 4.0,
        twig_length: 0.5,
        twig_droop: 0.0,
        reach: 0.2,
        kill: 0.075,
        step: 0.035,
        lobe_size: 0.36,
        crooked: 0.5,
        // Many thin stems fanning out from the ground.
        stems: 12,
        fan: 0.5,
        sprouting: 4,
        leafy_below: 2.2,
        ..Growth::default()
    }
}

/// The Bush's mesh detail before 2026-12-28: the shrubs grown from it,
/// and the small trees' (`small_tree_mesh`), keep it.
fn shrub_mesh() -> MeshDetail {
    MeshDetail {
        lods: MeshDetail::default()
            .lods
            .into_iter()
            .zip([(0.26, 0.008), (0.15, 0.013), (0.09, 0.02)])
            // (its stems are thin: the farther copies keep
            // them, finer than a tree's limbs)
            .map(|(lod, (leaves, min_radius))| LodDetail {
                leaves,
                min_radius,
                ..lod
            })
            .collect(),
        segment_length: 0.4,
        min_radius: 0.006,
        triangles: 40_000,
        ..MeshDetail::default()
    }
}

/// The Maple's growth before its 2026-12-28 refit: the Swamp Tupelo,
/// grown from the Maple, keeps it.
fn old_maple_growth() -> Growth {
    Growth {
        method: GrowthMethod::Grown,
        crown_base: 0.25,
        crown_width: 0.5,
        widest: 0.55,
        fullness: 2.4,
        lobes: 0.3,
        buds: 2000,
        leader: 0.15,
        up: 0.15,
        straightness: 0.6,
        exponent: 2.4,
        prune: 0.5,
        reach: 0.23,
        kill: 0.06,
        step: 0.023,
        lobe_size: 0.27,
        crooked: 0.35,
        scaffolds: 4,
        sprouting: 6,
        stubs: 2,
        ..Growth::default()
    }
}

/// A small tree's mesh detail: the Bush's finer limbs and budget, with a
/// tree's thickest-limbs-only farther copies (the Bush's keep its thin
/// stems).
fn small_tree_mesh() -> MeshDetail {
    let mut mesh = shrub_mesh();
    for (lod, tree) in mesh.lods.iter_mut().zip(MeshDetail::default().lods) {
        lod.min_radius = tree.min_radius;
    }
    mesh
}
