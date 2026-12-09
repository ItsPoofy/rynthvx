#!/usr/bin/env python3
"""Compare unmodified PCM WAV renders without aligning or normalizing them."""

import argparse
import hashlib
import json
import math
from pathlib import Path
import wave


def read_pcm(path):
    path = Path(path)
    try:
        with wave.open(str(path), "rb") as stream:
            channels = stream.getnchannels()
            width = stream.getsampwidth()
            rate = stream.getframerate()
            frames = stream.getnframes()
            if stream.getcomptype() != "NONE" or width not in (1, 2, 3, 4):
                raise ValueError("expected uncompressed 8/16/24/32-bit integer PCM")
            data = stream.readframes(frames)
    except (wave.Error, EOFError) as error:
        raise ValueError(
            f"{path}: expected integer PCM WAV; export float/compressed audio as PCM: {error}"
        ) from error
    if len(data) != frames * channels * width:
        raise ValueError(f"{path}: truncated PCM data")
    scale = float(1 << (width * 8 - 1))
    samples = [
        ((data[i] - 128) if width == 1 else
         int.from_bytes(data[i:i + width], "little", signed=True)) / scale
        for i in range(0, len(data), width)
    ]
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for block in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(block)
    return {
        "path": str(path.resolve()), "sha256": digest.hexdigest(),
        "sample_rate": rate, "channels": channels, "bits_per_sample": width * 8,
        "frames": frames, "duration_seconds": frames / rate,
    }, samples


def compare(reference, candidate, reference_mode="unspecified", candidate_mode="unspecified"):
    ref, ref_samples = read_pcm(reference)
    cand, cand_samples = read_pcm(candidate)
    for field in ("sample_rate", "channels"):
        if ref[field] != cand[field]:
            raise ValueError(f"{field} mismatch: {ref[field]} versus {cand[field]}; no resampling or downmixing is performed")
    count = max(ref["frames"], cand["frames"])
    channels = []
    for channel in range(ref["channels"]):
        left = ref_samples[channel::ref["channels"]]
        right = cand_samples[channel::cand["channels"]]
        left_energy = math.fsum(value * value for value in left)
        right_energy = math.fsum(value * value for value in right)
        errors = [
            (left[i] if i < len(left) else 0.0) -
            (right[i] if i < len(right) else 0.0)
            for i in range(count)
        ]
        error_energy = math.fsum(value * value for value in errors)
        channels.append({
            "channel": channel,
            "reference_peak": max(map(abs, left), default=0.0),
            "candidate_peak": max(map(abs, right), default=0.0),
            "reference_rms": math.sqrt(left_energy / len(left)) if left else 0.0,
            "candidate_rms": math.sqrt(right_energy / len(right)) if right else 0.0,
            "rmse": math.sqrt(error_energy / count) if count else 0.0,
            "max_absolute_error": max(map(abs, errors), default=0.0),
            "reference_silent": left_energy == 0.0,
            "candidate_silent": right_energy == 0.0,
            "zero_error": error_energy == 0.0,
            "snr_db": 10 * math.log10(left_energy / error_energy)
                if left_energy > 0.0 and error_energy > 0.0 else None,
        })
    ref["mode"] = reference_mode
    cand["mode"] = candidate_mode
    return {
        "schema": 1,
        "reference": ref, "candidate": cand,
        "comparison": {
            "alignment": "none", "normalization": "none",
            "length_policy": "zero-pad shorter render; include all frames in error metrics",
            "compared_frames": count,
            "overlap_frames": min(ref["frames"], cand["frames"]),
            "frame_delta": cand["frames"] - ref["frames"],
            "duration_delta_seconds": cand["duration_seconds"] - ref["duration_seconds"],
            "same_length": ref["frames"] == cand["frames"],
            "decoded_samples_identical": ref["frames"] == cand["frames"] and
                all(channel["zero_error"] for channel in channels),
        },
        "channels": channels,
        "limitations": "Waveform comparison only; mode labels are supplied by the caller, not verified activation state. No perceptual or official-engine parity claim.",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--reference-mode", default="unspecified")
    parser.add_argument("--candidate-mode", default="unspecified")
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    try:
        report = compare(args.reference, args.candidate, args.reference_mode, args.candidate_mode)
        encoded = json.dumps(report, indent=2, allow_nan=False) + "\n"
        if args.output:
            with args.output.open("x", encoding="utf-8") as destination:
                destination.write(encoded)
        else:
            print(encoded, end="")
    except (OSError, ValueError) as error:
        parser.exit(2, f"error: {error}\n")


if __name__ == "__main__":
    main()
