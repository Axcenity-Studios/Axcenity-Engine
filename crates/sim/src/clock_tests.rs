//! Advanced physics AP1c: the frame loop moves the game's clock on.

use axcenity_assets::Assets;
use axcenity_core::World;
use axcenity_core::bench::Laps;

use crate::{FrameCtx, HostIo, Hosts, Schedule, Sim};

struct Host(Sim);

impl HostIo for Host {
    fn sim(&mut self) -> &mut Sim {
        &mut self.0
    }
}

#[test]
fn each_frame_moves_the_game_clock_on_by_its_time() {
    let sim = Sim::new(World::new(), crate::script_runtime(), Assets::default());
    let mut host = Host(sim);
    let schedule = Schedule::for_host(Hosts::SERVER);
    for _ in 0..30 {
        schedule.run(
            &mut FrameCtx::new(1.0 / 60.0, Hosts::SERVER, &mut host),
            &mut Laps::start(),
        );
    }
    let clock = host.0.world.game_clock();
    assert!((clock - 0.5).abs() < 1e-9, "{clock}");
    // A bad frame time doesn't wind it back.
    schedule.run(
        &mut FrameCtx::new(-1.0, Hosts::SERVER, &mut host),
        &mut Laps::start(),
    );
    assert_eq!(host.0.world.game_clock(), clock);
}
