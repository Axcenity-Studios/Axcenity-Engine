//! Prints firearm profiles: what a shot does to each gun described in a
//! JSON file (`firearm::simulate` and `firearm::downrange`), for tools and
//! content that tune recoil without the engine running.
//!
//! `cargo run -p axcenity-gameplay --example firearm_profile -- guns.json`
//!
//! The file is `{ "<id>": { "cartridge": "9x19mm", "mass_kg": 0.905,
//! "barrel_mm": 114, "bore_height_mm": 19, "action": "ShortRecoil",
//! "slide_kg": 0.31, "barrel_kg": 0.1, "spring_preload_n": 40,
//! "spring_full_n": 75, "travel_mm": 36, "unlock_mm": 3,
//! "velocity_ms": null, "gas_slide_share": 0.3 }, ... }`; everything but
//! the cartridge, mass, barrel and action is optional.

use axcenity_gameplay::firearm::{
    Action, Firearm, RESPONSE_SECONDS, Response, Shooter, cartridge, downrange, pitch_spring,
    simulate,
};
use serde_json::{Map, Value, json};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: firearm_profile <guns.json>");
    let text = std::fs::read_to_string(&path).expect("read the guns file");
    let guns: Map<String, Value> = serde_json::from_str(&text).expect("a JSON object of guns");
    let mut out = Map::new();
    for (id, spec) in guns {
        out.insert(id.clone(), profile(&id, &spec));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&Value::Object(out)).unwrap()
    );
}

fn num(spec: &Value, key: &str) -> Option<f64> {
    spec.get(key).and_then(Value::as_f64)
}

fn gun_of(id: &str, spec: &Value) -> Firearm {
    let name = spec["cartridge"].as_str().unwrap_or_default();
    let c = *cartridge(name).unwrap_or_else(|| panic!("{id}: no cartridge named {name}"));
    let mut action = Action::named(spec["action"].as_str().unwrap_or("ShortRecoil"))
        .unwrap_or_else(|| panic!("{id}: unknown action"));
    if let (Action::Gas { .. }, Some(share)) = (action, num(spec, "gas_slide_share")) {
        action = Action::Gas { slide_share: share };
    }
    let mut gun = Firearm::new(
        c,
        num(spec, "mass_kg").unwrap(),
        num(spec, "barrel_mm").unwrap() / 1000.0,
        action,
    );
    let mm = |key: &str| num(spec, key).map(|v| v / 1000.0);
    if let Some(v) = mm("bore_height_mm") {
        gun.bore_height = v;
    }
    if let Some(v) = num(spec, "slide_kg") {
        gun.slide_mass = v;
    }
    if let Some(v) = num(spec, "barrel_kg") {
        gun.barrel_mass = v;
    }
    if let Some(v) = num(spec, "spring_preload_n") {
        gun.spring_preload = v;
    }
    if let Some(v) = num(spec, "spring_full_n") {
        gun.spring_full = v;
    }
    if let Some(v) = mm("travel_mm") {
        gun.travel = v;
    }
    if let Some(v) = mm("unlock_mm") {
        gun.unlock_travel = v;
    }
    gun.velocity = num(spec, "velocity_ms");
    gun
}

fn round(v: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (v * f).round() / f
}

fn response_json(r: &Response, spring: (f64, f64)) -> Value {
    // 120 samples a second, enough to key an animation from.
    let n = (RESPONSE_SECONDS * 120.0) as usize;
    let pick =
        |f: &dyn Fn(f64) -> f64| -> Vec<f64> { (0..=n).map(|i| f(i as f64 / 120.0)).collect() };
    json!({
        "flip_deg": round(r.flip.to_degrees(), 2),
        "flip_time_s": round(r.flip_time, 3),
        "dip_deg": round(r.dip.to_degrees(), 2),
        "kick_mm": round(r.kick * 1000.0, 1),
        "kick_time_s": round(r.kick_time, 3),
        "settle_s": round(r.settle_time, 3),
        "peak_force_n": round(r.peak_force, 0),
        "pitch_spring_hz": round(spring.0, 2),
        "pitch_damping": spring.1,
        "curves_120hz": {
            "pitch_deg": pick(&|t| round(r.at(t).0.to_degrees(), 3)),
            "back_mm": pick(&|t| round(r.at(t).1 * 1000.0, 2)),
            "slide_mm": pick(&|t| round(r.at(t).2 * 1000.0, 2)),
        }
    })
}

fn profile(id: &str, spec: &Value) -> Value {
    let gun = gun_of(id, spec);
    let recoil = gun.recoil();
    let two = simulate(&gun, &Shooter::TWO_HANDS);
    let one = simulate(&gun, &Shooter::ONE_HAND);
    let ranges: Vec<Value> = [10.0, 25.0, 50.0, 100.0]
        .iter()
        .map(|&m| {
            let (drop, time, speed, energy) = downrange(&gun.cartridge, recoil.muzzle_velocity, m);
            json!({"range_m": m, "drop_mm": round(drop * 1000.0, 1), "time_s": round(time, 4),
                   "speed_ms": round(speed, 1), "energy_j": round(energy, 0)})
        })
        .collect();
    json!({
        "cartridge": gun.cartridge.name,
        "action": gun.action.name(),
        "muzzle_velocity_ms": round(recoil.muzzle_velocity, 1),
        "muzzle_energy_j": round(recoil.muzzle_energy, 0),
        "supersonic": recoil.muzzle_velocity > axcenity_gameplay::firearm::SPEED_OF_SOUND,
        "impulse_ns": round(recoil.impulse, 3),
        "free_recoil_velocity_ms": round(recoil.free_velocity, 2),
        "free_recoil_energy_j": round(recoil.free_energy, 2),
        "slide": {
            "unlock_s": round(two.unlock_time, 4),
            "full_back_s": round(two.slide_back_time, 4),
            "home_s": round(two.slide_home_time, 4),
            "peak_speed_ms": round(two.slide_speed, 2),
            "travel_mm": round(gun.travel * 1000.0, 1),
        },
        "two_hands": response_json(&two, pitch_spring(&gun, &Shooter::TWO_HANDS)),
        "one_hand": response_json(&one, pitch_spring(&gun, &Shooter::ONE_HAND)),
        "downrange": ranges,
    })
}
