//! Tries the add-on from a terminal, as the editor uses it:
//!
//! ```text
//! cargo run -p axcenity-voice --example voice -- install <folder> described preset zonos
//! cargo run -p axcenity-voice --example voice -- say <folder> <model> <voice> <mood> "<line with *stress*>" <out.wav>
//! ```
//!
//! `<folder>` is where the add-on goes (the editor's is its data folder's
//! `Voices`).

use std::sync::atomic::AtomicBool;

use axcenity_voice::{Layout, Line, Model, Speaker, VoiceChoice, install};

fn model(name: &str) -> Model {
    match name {
        "described" => Model::Described,
        "preset" => Model::Preset,
        "zonos" => Model::Zonos,
        other => panic!("no model called {other}: described, preset or zonos"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let layout = Layout::new(&args[1]);
    match args[0].as_str() {
        "install" => {
            let models: Vec<Model> = args[2..].iter().map(|name| model(name)).collect();
            let mut last = String::new();
            let result = install::install(
                &layout,
                &models,
                &mut |stage| {
                    let text = match &stage {
                        install::Stage::Download { model, done, total } => {
                            format!("{model:?} {}%", done * 100 / total.max(&1))
                        }
                        other => format!("{other:?}"),
                    };
                    if text != last {
                        eprintln!("{text}");
                        last = text;
                    }
                },
                &AtomicBool::new(false),
            );
            println!("{result:?}");
            println!("{:?}", axcenity_voice::status(&layout));
        }
        "say" => {
            let voice = VoiceChoice {
                model: model(&args[2]),
                voice: args[3].clone(),
            };
            let line = Line::from_marked(&args[5], &args[4], voice);
            let speaker = Speaker::new(layout);
            match speaker.say(line).recv().unwrap() {
                Ok(made) => {
                    std::fs::write(&args[6], &made.wav).unwrap();
                    println!("{:.2} s of speech in {:.1} s", made.seconds, made.took);
                }
                Err(err) => println!("failed: {err}"),
            }
        }
        other => panic!("{other}: install or say"),
    }
}
