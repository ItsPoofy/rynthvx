# Instrument audio comparisons

`compare_instrument_audio.py` compares integer PCM WAV files using Python's
standard library. It needs no network access or third-party packages.

```sh
python3 scripts/compare_instrument_audio.py official.wav rynthvx.wav \
  --reference-mode official-trial --candidate-mode rynthvx \
  --output comparison.json
python3 -m unittest discover -s scripts -p 'test_compare_instrument_audio.py'
```

Export 8/16/24/32-bit integer PCM at the same sample rate and channel count.
Float WAV and compressed files must first be exported as PCM. The report keeps
channels separate and records input hashes, durations, peaks, RMS, direct RMSE,
maximum error and SNR. The shorter file is zero-padded for error metrics so a
missing release tail contributes to the error. Length differences remain explicit,
including silent tails. There is no alignment, gain normalization, resampling or
downmixing. SNR is null for zero error or a silent reference; the corresponding
booleans distinguish these cases. `--output` refuses to overwrite existing data.

For behavioral matching, keep the score/project, exact engine and bank versions,
note seeds, tuning, tempo, articulations, dynamics, player count, room, microphone
mix, output routing and export settings alongside each pair. Start with repeated
renders from the same official mode to measure its own variability; then compare
official trial versus online-activated output and each against RynthVX. Mode
labels are caller-supplied provenance, not proof of activation state.

Use isolated notes across the playable range, short/long notes, linked legato,
separated notes, rests, each supported articulation, dynamic extremes, vibrato,
ensembles, and release tails. Compare close microphones first, then room mixes.
Keep official trial restrictions in place; if an official mode cannot export,
record playback only through an available supported workflow and document its
latency and routing. No official renders or proprietary banks are included here.

These metrics reveal sample, timing, level and channel differences; they do not
prove perceptual equivalence or official-engine accuracy. Wall-clock synthesis
performance must be measured separately with repeated cold and warm renders on
the same machine. A synthetic fixture test is not an instrument benchmark.

To benchmark the recovered spatial Hall processor independently of instrument
banks, supply your own room pack:

```sh
cargo run --release --locked --example benchmark_instrument_room -- /path/to/rooms.drirpack
cargo run --release --locked --example benchmark_instrument_room -- /path/to/rooms.drirpack ROOM_NAME > room-benchmark.json
```

The first command lists room names. The second processes a one-second directional
impulse through seven microphones, with three fresh Hall instances at each of two
block sizes. It reports preparation and processing time, a realtime multiple,
peak/RMS, and PCM hashes to check repeatability and block-size invariance. This is
a component benchmark, excluding instrument neural inference and the full decay
tail. It does not compare against official audio or establish perceptual accuracy.

For a read-only instrument catalog scan and a one-note render attempt:

```sh
cargo run --release --locked --example inspect_synthesis_resources -- instruments /path/to/databases > instrument-diagnostic.json
```

The report retains scan errors and render failures; a missing auxiliary model is
not reported as a successful silent render. It also checks the main archive for
performance embedding/timing programs, so a combined archive can be distinguished
from a bank that actually omits those programs. No signature override is enabled.
The `voice` mode inspects a voice/model directory through the existing inventory
loader; it does not claim that duration-only files constitute a full voicebank.
