//! Inspect caller-supplied instrument and shared duration resources without installing them.
use rynthvx::synthesis::{instruments, voice::VoiceInventory};
use serde_json::json;
use std::{path::PathBuf, time::Instant};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 { return Err("Usage: inspect_synthesis_resources instruments|voice ROOT".into()); }
    let root = PathBuf::from(&args[1]);
    let start = Instant::now();
    let result = if args[0] == "instruments" {
        let catalog = instruments::scan_directory(root, false)?;
        let settings = instruments::InstrumentSettings::default();
        let renders: Vec<_> = catalog.entries.iter().map(|entry| {
            let started = Instant::now();
            let main_performance_programs = instruments::performance_programs(&entry.main);
            let result = instruments::preview(entry, vec![json!({
                "start": 200, "length": 200, "pitch": 62.0,
                "pitch_seed": 0, "timbre_seed": 0,
                "automatic_articulations": false, "automatic_dynamics": false
            })], &settings);
            match result {
                Ok(pcm) => json!({"name": entry.name, "rendered": true,
                    "stereo_frames": pcm.len()/2, "seconds": started.elapsed().as_secs_f64(),
                    "peak": pcm.iter().fold(0_f32, |p,v| p.max(v.abs()))}),
                Err(error) => json!({"name": entry.name, "rendered": false,
                    "main_performance_programs_embedding_timing": main_performance_programs,
                    "seconds": started.elapsed().as_secs_f64(), "error": error}),
            }
        }).collect();
        json!({"catalog": catalog, "renders": renders})
    } else if args[0] == "voice" {
        match VoiceInventory::load(&root) {
            Ok(inventory) => json!({"inventory": inventory}),
            Err(error) => json!({"loaded": false, "error": error.to_string()}),
        }
    } else { return Err("Expected instruments or voice".into()); };
    println!("{}", serde_json::to_string_pretty(&json!({"schema":1,"result":result,
        "elapsed_seconds":start.elapsed().as_secs_f64(),
        "limitations":"Resource inspection and one RynthVX note, not an official-engine parity comparison."}))?);
    Ok(())
}
