//! Lens effects (graphics Phase 34): Lighting's first enabled
//! `DepthOfFieldEffect`, `VignetteEffect`, `FilmGrainEffect`,
//! `ChromaticAberrationEffect`, `SharpenEffect`, (graphics Phase 35)
//! `MotionBlurEffect`, `SunRaysEffect` and `LensFlareEffect`. Without one of a kind there is
//! none of it.

use axcenity_core::camera_rig::Rig;
use axcenity_core::optics::{self, CameraLens};
use axcenity_core::{ClassName, Instance, InstanceId, Value, Vector3, World};
use axcenity_render::glam::{Quat, Vec3};
use axcenity_render::{
    DepthOfField, DrawList, FilmGrain, LensEffects, LensFlare, SunRays, Vignette,
};

/// `list` drawn as the Camera `camera` sees it, when it has a real lens
/// (engineering toolkit M5, `core::optics`): with LensMode Physical, the
/// field of view comes from its focal length and sensor and a depth of
/// field effect blurs by its f-stop and focus distance; with ExposureMode
/// Manual, its shutter, ISO and f-stop set the exposure; and a motion blur
/// effect's streaks follow its ShutterAngle (180° keeps them as they are).
/// With `shake_at` (seconds of the game or the film), its rig's `ShakeStyle`
/// moves and turns the picture (`core::camera_rig::shake`); `None` (a
/// Camera being placed while editing) keeps it still. Nothing changes for
/// anything but a Camera.
pub fn look_through(list: &mut DrawList, world: &World, camera: InstanceId, shake_at: Option<f64>) {
    let Some(instance) = world
        .get(camera)
        .filter(|instance| instance.class() == ClassName::Camera)
    else {
        return;
    };
    let lens = CameraLens::of(instance);
    apply_lens(&lens, &mut list.camera, &mut list.lens, &mut list.post);
    if let (Some(seconds), Some(rig)) = (shake_at, Rig::of(world, camera)) {
        let (moved, turned) = rig.shake_at(seconds);
        apply_shake(&mut list.camera, &mut list.view.up, moved, turned);
    }
}

/// Moves `camera` by `moved` (units) and turns it by `turned` (pitch, yaw
/// and roll, degrees), rolling `up` with it.
fn apply_shake(
    camera: &mut axcenity_render::Camera,
    up: &mut Option<Vec3>,
    moved: Vector3,
    turned: Vector3,
) {
    if moved == Vector3::new(0.0, 0.0, 0.0) && turned == Vector3::new(0.0, 0.0, 0.0) {
        return;
    }
    let forward = (camera.look_at - camera.position).normalize_or_zero();
    if forward == Vec3::ZERO {
        return;
    }
    let world_up = up.unwrap_or(Vec3::Y);
    let right = forward.cross(world_up).normalize_or(Vec3::X);
    let pitch = Quat::from_axis_angle(right, turned.x.to_radians());
    let yaw = Quat::from_axis_angle(Vec3::Y, turned.y.to_radians());
    let looking = (yaw * pitch * forward).normalize_or(forward);
    let roll = Quat::from_axis_angle(looking, turned.z.to_radians());
    camera.position += Vec3::new(moved.x, moved.y, moved.z);
    camera.look_at = camera.position + looking;
    *up = Some(roll * (yaw * pitch * world_up));
}

/// What [`look_through`] does to a frame's camera, lens effects and post
/// processing for `lens`.
fn apply_lens(
    lens: &CameraLens,
    camera: &mut axcenity_render::Camera,
    effects: &mut LensEffects,
    post: &mut axcenity_render::PostProcessing,
) {
    if lens.physical {
        camera.fov_y_degrees = lens.vertical_fov() as f32;
        if let Some(blur) = &mut effects.depth_of_field {
            blur.focus_distance = lens.focus_distance as f32;
            blur.lens = Some(lens.blur_coefficient() as f32);
        }
    }
    if let Some(exposure) = lens.manual_exposure() {
        post.exposure = exposure as f32;
        post.auto_exposure = None;
    }
    if let Some(blur) = &mut effects.motion_blur {
        *blur *= (optics::shutter_share(lens.shutter_angle) / 0.5) as f32;
    }
}

/// The lens effects inside Lighting.
pub(crate) fn lens_of(world: &World) -> LensEffects {
    let Some(lighting) = world.get(world.lighting()) else {
        return LensEffects::default();
    };
    // The first enabled effect of `class` in Lighting, in Explorer order.
    let first = |class| {
        lighting
            .children()
            .iter()
            .filter_map(|&id| world.get(id))
            .find(|child| {
                child.class() == class && child.property("Enabled") != Some(&Value::Bool(false))
            })
    };
    LensEffects {
        depth_of_field: first(ClassName::DepthOfFieldEffect).map(|effect| DepthOfField {
            focus_distance: number(effect, "FocusDistance", 20.0),
            in_focus_radius: number(effect, "InFocusRadius", 10.0),
            near_intensity: number(effect, "NearIntensity", 0.75),
            far_intensity: number(effect, "FarIntensity", 0.75),
            auto_focus: effect.property("AutoFocus") == Some(&Value::Bool(true)),
            blades: number(effect, "ApertureBlades", 0.0)
                .round()
                .clamp(0.0, 12.0) as u32,
            blade_rotation: number(effect, "BladeRotation", 0.0),
            lens: None,
        }),
        vignette: first(ClassName::VignetteEffect).map(|effect| Vignette {
            intensity: number(effect, "Intensity", 0.5),
            size: number(effect, "Size", 0.5),
            color: effect
                .property("Color")
                .and_then(Value::as_color3)
                .map_or([0.0; 3], |color| [color.r, color.g, color.b]),
        }),
        film_grain: first(ClassName::FilmGrainEffect).map(|effect| FilmGrain {
            intensity: number(effect, "Intensity", 0.3),
            size: number(effect, "Size", 1.0),
        }),
        chromatic_aberration: first(ClassName::ChromaticAberrationEffect)
            .map(|effect| number(effect, "Intensity", 0.5)),
        sharpen: first(ClassName::SharpenEffect).map(|effect| number(effect, "Intensity", 0.5)),
        motion_blur: first(ClassName::MotionBlurEffect)
            .map(|effect| number(effect, "Intensity", 0.5)),
        sun_rays: first(ClassName::SunRaysEffect).map(|effect| SunRays {
            intensity: number(effect, "Intensity", 0.25).clamp(0.0, 1.0),
            spread: number(effect, "Spread", 0.5).clamp(0.0, 1.0),
        }),
        lens_flare: first(ClassName::LensFlareEffect).map(|effect| LensFlare {
            intensity: number(effect, "Intensity", 0.3).clamp(0.0, 1.0),
            dirt: number(effect, "Dirt", 0.0).clamp(0.0, 1.0),
        }),
        motion_blur_camera: first(ClassName::MotionBlurEffect)
            .map(|effect| number(effect, "CameraBlur", 1.0).clamp(0.0, 1.0)),
    }
}

/// `effect`'s number `name`, or `default` if it isn't a number.
fn number(effect: &Instance, name: &str, default: f32) -> f32 {
    match effect.property(name) {
        Some(Value::Number(value)) if value.is_finite() => *value as f32,
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axcenity_core::{Color3, EnumItem};

    fn set_number(world: &mut World, id: InstanceId, value: f64) {
        world
            .set_property(id, "Intensity", Value::Number(value))
            .unwrap();
    }

    fn add(world: &mut World, class: ClassName) -> InstanceId {
        let effect = world.create(class).unwrap();
        world.set_parent(effect, Some(world.lighting())).unwrap();
        effect
    }

    #[test]
    fn each_lens_effect_in_lighting_draws_unless_disabled() {
        let mut world = World::new();
        assert_eq!(
            lens_of(&world),
            LensEffects::default(),
            "a new world has none"
        );

        let blur = add(&mut world, ClassName::DepthOfFieldEffect);
        let vignette = add(&mut world, ClassName::VignetteEffect);
        add(&mut world, ClassName::FilmGrainEffect);
        add(&mut world, ClassName::ChromaticAberrationEffect);
        add(&mut world, ClassName::SharpenEffect);
        add(&mut world, ClassName::SunRaysEffect);
        add(&mut world, ClassName::LensFlareEffect);
        let streak = add(&mut world, ClassName::MotionBlurEffect);
        assert_eq!(
            lens_of(&world),
            LensEffects {
                depth_of_field: Some(DepthOfField {
                    focus_distance: 20.0,
                    in_focus_radius: 10.0,
                    near_intensity: 0.75,
                    far_intensity: 0.75,
                    auto_focus: false,
                    blades: 0,
                    blade_rotation: 0.0,
                    lens: None,
                }),
                vignette: Some(Vignette {
                    intensity: 0.5,
                    size: 0.5,
                    color: [0.0; 3],
                }),
                film_grain: Some(FilmGrain {
                    intensity: 0.3,
                    size: 1.0,
                }),
                chromatic_aberration: Some(0.5),
                sharpen: Some(0.5),
                motion_blur: Some(0.5),
                sun_rays: Some(SunRays {
                    intensity: 0.25,
                    spread: 0.5,
                }),
                lens_flare: Some(LensFlare {
                    intensity: 0.3,
                    dirt: 0.0,
                }),
                motion_blur_camera: Some(1.0),
            },
            "each class's defaults"
        );
        set_number(&mut world, streak, 1.0);
        assert_eq!(lens_of(&world).motion_blur, Some(1.0));
        world
            .set_property(streak, "CameraBlur", Value::Number(0.0))
            .unwrap();
        assert_eq!(lens_of(&world).motion_blur_camera, Some(0.0));
        world
            .set_property(streak, "Enabled", Value::Bool(false))
            .unwrap();
        assert_eq!(lens_of(&world).motion_blur, None);

        let set = |world: &mut World, id, name: &str, value| {
            world.set_property(id, name, value).unwrap();
        };
        set(&mut world, blur, "FocusDistance", Value::Number(5.0));
        set(&mut world, blur, "FarIntensity", Value::Number(1.0));
        set(
            &mut world,
            vignette,
            "Color",
            Value::Color3(Color3::new(1.0, 0.0, 0.0)),
        );
        let lens = lens_of(&world);
        let blurred = lens.depth_of_field.unwrap();
        assert_eq!((blurred.focus_distance, blurred.far_intensity), (5.0, 1.0));
        assert_eq!(lens.vignette.unwrap().color, [1.0, 0.0, 0.0]);

        // Disabled, the first is skipped for the next enabled one.
        set(&mut world, vignette, "Enabled", Value::Bool(false));
        assert_eq!(lens_of(&world).vignette, None);
        let second = add(&mut world, ClassName::VignetteEffect);
        set(&mut world, second, "Intensity", Value::Number(0.25));
        assert_eq!(lens_of(&world).vignette.unwrap().intensity, 0.25);

        // One anywhere else does nothing.
        world.set_parent(blur, Some(world.workspace())).unwrap();
        assert_eq!(lens_of(&world).depth_of_field, None);
    }

    #[test]
    fn looking_through_a_physical_camera_uses_its_lens() {
        let mut world = World::new();
        add(&mut world, ClassName::DepthOfFieldEffect);
        let blur = add(&mut world, ClassName::MotionBlurEffect);
        set_number(&mut world, blur, 0.5);
        let camera = world.create(ClassName::Camera).unwrap();
        world.set_parent(camera, Some(world.workspace())).unwrap();
        let item = |enum_name: &str, item: &str| {
            Value::EnumItem(EnumItem {
                enum_name: enum_name.to_owned(),
                item: item.to_owned(),
            })
        };
        let mut effects = lens_of(&world);
        let mut camera_view = axcenity_render::Camera {
            position: axcenity_render::glam::Vec3::ZERO,
            look_at: axcenity_render::glam::Vec3::NEG_Z,
            fov_y_degrees: 70.0,
        };
        let mut post = axcenity_render::PostProcessing::default();
        // A Simple camera with Auto exposure changes nothing.
        let (effects_before, camera_before, post_before) = (effects.clone(), camera_view, post);
        let shown = |world: &World| CameraLens::of(world.get(camera).unwrap());
        apply_lens(&shown(&world), &mut camera_view, &mut effects, &mut post);
        assert_eq!(effects, effects_before);
        assert_eq!(camera_view.fov_y_degrees, camera_before.fov_y_degrees);
        assert_eq!(post, post_before);
        for (name, value) in [
            ("LensMode", item("CameraLensMode", "Physical")),
            ("FocalLength", Value::Number(50.0)),
            ("FocusDistance", Value::Number(12.0)),
            ("ExposureMode", item("CameraExposureMode", "Manual")),
            ("ShutterAngle", Value::Number(90.0)),
        ] {
            world.set_property(camera, name, value).unwrap();
        }
        apply_lens(&shown(&world), &mut camera_view, &mut effects, &mut post);
        assert!((camera_view.fov_y_degrees - 26.99).abs() < 0.01);
        let dof = effects.depth_of_field.unwrap();
        assert_eq!(dof.focus_distance, 12.0);
        assert!(dof.lens.unwrap() > 0.0);
        assert!(post.auto_exposure.is_none());
        assert_ne!(post.exposure, post_before.exposure);
        assert_eq!(effects.motion_blur, Some(0.25), "90° is half of 180°'s");
    }

    #[test]
    fn a_shaking_camera_moves_and_turns_the_picture_but_not_while_placed() {
        let mut camera = axcenity_render::Camera {
            position: Vec3::new(0.0, 2.0, 0.0),
            look_at: Vec3::new(0.0, 2.0, -10.0),
            fov_y_degrees: 50.0,
        };
        let mut up = None;
        let still = camera;
        apply_shake(
            &mut camera,
            &mut up,
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(0.0, 0.0, 0.0),
        );
        assert_eq!(
            (camera.position, camera.look_at, up),
            (still.position, still.look_at, None)
        );
        // Ten degrees of yaw to the left, five of roll, a unit up.
        apply_shake(
            &mut camera,
            &mut up,
            Vector3::new(0.0, 1.0, 0.0),
            Vector3::new(0.0, 10.0, 5.0),
        );
        assert_eq!(camera.position, Vec3::new(0.0, 3.0, 0.0));
        let looking = (camera.look_at - camera.position).normalize();
        assert!((looking.angle_between(Vec3::NEG_Z).to_degrees() - 10.0).abs() < 1e-3);
        assert!(
            looking.x < 0.0,
            "a positive yaw turns left, as Orientation does"
        );
        let up = up.unwrap();
        assert!((up.angle_between(Vec3::Y).to_degrees() - 5.0).abs() < 1e-2);
    }
}
