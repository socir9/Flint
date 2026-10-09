"""Generate OrbitChat's original soft notification chime with no external samples.

480 ms, mono PCM16/48 kHz. A 20 ms cosine attack and a 70 ms cosine release
surround three independently damped, warm partials. Peak is normalized to 0.10.
The user's incoming-call.wav is a separate immutable asset and is never touched.
"""

import math
import struct
import wave
from pathlib import Path

rate, duration = 48_000, 0.480
count = round(rate * duration)
samples = []
for index in range(count):
    time = index / rate
    attack = math.sin(math.pi / 2 * min(time / 0.020, 1)) ** 2
    release = math.sin(math.pi / 2 * min((count - 1 - index) / rate / 0.070, 1)) ** 2
    value = sum(
        gain * math.exp(-time / decay) * math.sin(2 * math.pi * frequency * time)
        for frequency, gain, decay in (
            (523.251, 1.0, 0.130),
            (1046.502, 0.18, 0.085),
            (1569.753, 0.05, 0.055),
        )
    )
    samples.append(attack * release * value)
scale = 0.10 / max(abs(sample) for sample in samples)
pcm = [max(-3276, min(3276, round(sample * scale * 32767))) for sample in samples]
with wave.open(str(Path(__file__).with_name("notification.wav")), "wb") as output:
    output.setnchannels(1)
    output.setsampwidth(2)
    output.setframerate(rate)
    output.writeframes(struct.pack(f"<{len(pcm)}h", *pcm))
