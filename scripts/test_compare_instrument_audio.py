import math
from pathlib import Path
import tempfile
import unittest
import wave

from compare_instrument_audio import compare


class AudioComparisonTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)

    def wav(self, name, samples, channels=1, rate=48000, width=2):
        path = self.root / name
        with wave.open(str(path), "wb") as stream:
            stream.setparams((channels, width, rate, 0, "NONE", "not compressed"))
            stream.writeframes(b"".join(
                bytes([sample + 128]) if width == 1 else
                sample.to_bytes(width, "little", signed=True) for sample in samples
            ))
        return path

    def test_identity_and_provenance(self):
        path = self.wav("a.wav", [0, 1000, -2000, 0])
        report = compare(path, path, "official-trial", "official-trial-repeat")
        self.assertTrue(report["comparison"]["decoded_samples_identical"])
        self.assertTrue(report["channels"][0]["zero_error"])
        self.assertIsNone(report["channels"][0]["snr_db"])
        self.assertEqual(len(report["reference"]["sha256"]), 64)
        self.assertEqual(report["reference"]["mode"], "official-trial")

    def test_known_gain_error(self):
        ref = self.wav("ref.wav", [16384, -16384])
        cand = self.wav("cand.wav", [8192, -8192])
        channel = compare(ref, cand)["channels"][0]
        self.assertEqual(channel["rmse"], 0.25)
        self.assertEqual(channel["max_absolute_error"], 0.25)
        self.assertAlmostEqual(channel["snr_db"], 10 * math.log10(4))

    def test_channel_swap_is_not_hidden(self):
        ref = self.wav("ref.wav", [1000, -2000, 3000, -4000], channels=2)
        cand = self.wav("cand.wav", [-2000, 1000, -4000, 3000], channels=2)
        report = compare(ref, cand)
        self.assertFalse(report["comparison"]["decoded_samples_identical"])
        self.assertTrue(all(channel["rmse"] > 0 for channel in report["channels"]))

    def test_sample_rate_mismatch_rejected(self):
        with self.assertRaisesRegex(ValueError, "sample_rate mismatch"):
            compare(self.wav("a.wav", [0]), self.wav("b.wav", [0], rate=44100))

    def test_channel_count_mismatch_rejected(self):
        with self.assertRaisesRegex(ValueError, "channels mismatch"):
            compare(self.wav("a.wav", [0]), self.wav("b.wav", [0, 0], channels=2))

    def test_extra_tail_included_in_error(self):
        report = compare(self.wav("a.wav", [0]), self.wav("b.wav", [0, 16384]))
        self.assertEqual(report["comparison"]["frame_delta"], 1)
        self.assertFalse(report["comparison"]["same_length"])
        self.assertAlmostEqual(report["channels"][0]["rmse"], math.sqrt(0.25 / 2))
        self.assertIsNone(report["channels"][0]["snr_db"])
        self.assertTrue(report["channels"][0]["reference_silent"])

    def test_extra_silent_tail_still_changes_length(self):
        report = compare(self.wav("a.wav", [0]), self.wav("b.wav", [0, 0]))
        self.assertTrue(report["channels"][0]["zero_error"])
        self.assertFalse(report["comparison"]["decoded_samples_identical"])

    def test_silence(self):
        path = self.wav("a.wav", [0, 0])
        channel = compare(path, path)["channels"][0]
        self.assertTrue(channel["reference_silent"])
        self.assertEqual(channel["rmse"], 0)
        self.assertIsNone(channel["snr_db"])

    def test_24_bit_and_unsigned_8_bit_decode(self):
        ref = self.wav("ref.wav", [-4194304, 0, 4194304], width=3)
        cand = self.wav("cand.wav", [-64, 0, 64], width=1)
        report = compare(ref, cand)
        self.assertTrue(report["comparison"]["decoded_samples_identical"])
        self.assertEqual(report["channels"][0]["reference_peak"], 0.5)

    def test_float_wav_rejected_with_export_guidance(self):
        path = self.wav("float.wav", [0])
        data = bytearray(path.read_bytes())
        data[20:22] = (3).to_bytes(2, "little")
        path.write_bytes(data)
        with self.assertRaisesRegex(ValueError, "export float/compressed audio as PCM"):
            compare(path, path)


if __name__ == "__main__":
    unittest.main()
