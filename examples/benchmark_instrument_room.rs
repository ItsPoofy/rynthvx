//! Benchmark the recovered spatial Hall processor using a caller-supplied room pack.
//! This measures RynthVX, not official-engine execution or full instrument synthesis.
use rynthvx::synthesis::instruments::rooms::{Pack, hall::Hall};
use serde_json::json;
use std::{path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.is_empty() || args.len() > 2 {
        return Err("Usage: benchmark_instrument_room ROOM_PACK [ROOM_NAME] (omit name to list rooms)".into());
    }
    let path = PathBuf::from(&args[0]);
    let bytes = std::fs::read(&path)?;
    let digest = blake3::hash(&bytes).to_hex().to_string();
    let pack = Pack::read(&path)?;
    let Some(name) = args.get(1) else {
        println!("{}", serde_json::to_string_pretty(&json!({
            "rooms": pack.rooms.iter().map(|r| &r.name).collect::<Vec<_>>()
        }))?);
        return Ok(());
    };
    let name = name.to_str().ok_or("Room name must be UTF-8")?;
    let mut runs = Vec::new();
    let mut hashes = Vec::new();
    for block in [128, 512] {
        for repetition in 0..3 {
            let started = Instant::now();
            let program = pack.program(name)?;
            let center: [f64; 2] = program.values(0x109, &[2])?.try_into().unwrap();
            let mut hall = Hall::new(program, &Hall::positions(center, 1)?)?;
            let preparation_seconds = started.elapsed().as_secs_f64();
            let started = Instant::now();
            let mut hash = blake3::Hasher::new();
            let mut peak = 0_f32;
            let mut energy = 0_f64;
            let mut nonzero = 0usize;
            let mut processing_seconds = 0_f64;
            let frames = 48_000;
            for start in (0..frames).step_by(block) {
                let count = block.min(frames - start);
                let mut input = vec![vec![[0_f32; 4]; count]];
                if start == 0 { input[0][0][0] = 1.0; }
                let processing = Instant::now();
                let output = hall.process_microphones(&input, count)?;
                processing_seconds += processing.elapsed().as_secs_f64();
                for row in output {
                    for sample in row {
                        hash.update(&sample.to_le_bytes());
                        peak = peak.max(sample.abs());
                        energy += f64::from(sample).powi(2);
                        nonzero += usize::from(sample != 0.0);
                    }
                }
            }
            let loop_seconds = started.elapsed().as_secs_f64();
            let pcm_hash = hash.finalize().to_hex().to_string();
            hashes.push(pcm_hash.clone());
            runs.push(json!({"block_frames": block, "repetition": repetition,
                "preparation_seconds": preparation_seconds, "processing_seconds": processing_seconds,
                "loop_seconds_including_statistics": loop_seconds,
                "audio_seconds": 1.0, "realtime_multiple": 1.0 / processing_seconds,
                "peak": peak, "rms": (energy / (frames * 7) as f64).sqrt(),
                "nonzero_samples": nonzero, "pcm_blake3": pcm_hash}));
        }
    }
    println!("{}", serde_json::to_string_pretty(&json!({
        "schema": 1, "scope": "RynthVX spatial Hall impulse; not an official-engine or full instrument benchmark",
        "room_pack": path, "room_pack_blake3": digest, "room": name,
        "os": std::env::consts::OS, "architecture": std::env::consts::ARCH,
        "sample_rate": 48000, "channels": 7, "players": 1, "direction": 0,
        "deterministic_across_repeats_and_block_sizes": hashes.iter().all(|h| h == &hashes[0]),
        "runs": runs, "limitations": "One second of impulse response; excludes full release tail, official reference, banks and instrument neural inference. Repetitions share a process and filesystem cache."
    }))?);
    Ok(())
}
