"""Mixing and mastering for loops and one-shots, and the loudness meter.

A `Loop` is a circular stereo buffer: whatever runs past its end comes back at its start, and
the reverb, tone filter and limiter all work around the circle too. The last sample therefore
leads into the first exactly as any sample leads into the next.
"""

import numpy as np
from scipy import ndimage, signal

from instruments import SR, count

# Vorbis coding can overshoot a little, so the music is limited below the -1.5 dB wanted.
MUSIC_PEAK = 10 ** (-2.2 / 20)


def _pan_gains(pan):
    """Equal-power gains for `pan` from -1 (left) to 1 (right)."""
    angle = (pan + 1.0) * np.pi / 4.0
    return np.cos(angle), np.sin(angle)


def reverb_ir(rng, decay, predelay=0.018, damping=4200.0):
    """A synthetic hall: two channels of decaying, darkened noise."""
    n = count(decay)
    t = np.arange(n) / SR
    ir = rng.standard_normal((n, 2)) * np.exp(-t * 6.9 / decay)[:, None]
    sos = signal.butter(1, damping, "lowpass", fs=SR, output="sos")
    ir = signal.sosfilt(sos, ir, axis=0)
    ir = np.concatenate([np.zeros((count(predelay), 2)), ir])
    return ir / np.sqrt(np.sum(ir ** 2, axis=0))


class Loop:
    """A seamless stereo loop of `beats` beats at `bpm`, with a dry bus and a reverb send."""

    def __init__(self, bpm, beats):
        self.beat = 60.0 / bpm
        self.length = count(beats * self.beat)
        self.dry = np.zeros((self.length, 2))
        self.wet = np.zeros((self.length, 2))

    def add(self, beat, sound, gain=1.0, pan=0.0, send=0.25):
        """Places a mono `sound` at `beat`, wrapping past the end."""
        start = int(round(beat * self.beat * SR)) % self.length
        index = (start + np.arange(len(sound))) % self.length
        left, right = _pan_gains(pan)
        stereo = np.stack([sound * left, sound * right], axis=1) * gain
        np.add.at(self.dry, index, stereo)
        np.add.at(self.wet, index, stereo * send)

    def render(self, rng, decay=2.4, wet_level=0.9):
        """Applies the reverb, circularly."""
        ir = reverb_ir(rng, decay)
        folded = np.zeros((self.length, 2))
        np.add.at(folded, np.arange(len(ir)) % self.length, ir)
        tail = np.fft.irfft(
            np.fft.rfft(self.wet, axis=0) * np.fft.rfft(folded, axis=0), n=self.length, axis=0
        )
        return self.dry + wet_level * tail


def circular(process, x):
    """Runs `process` on three copies of the loop `x` and keeps the settled middle one."""
    n = len(x)
    return process(np.concatenate([x, x, x]))[n:2 * n]


def tone_shape(x, low=35.0, high=13500.0):
    """Cuts rumble and fizz."""
    sos = np.concatenate([
        signal.butter(2, low, "highpass", fs=SR, output="sos"),
        signal.butter(2, high, "lowpass", fs=SR, output="sos"),
    ])
    return signal.sosfilt(sos, x, axis=0)


def limit(x, ceiling, window=0.006, hold=0.08):
    """Look-ahead peak limiter. The output never exceeds `ceiling`."""
    level = np.max(np.abs(x), axis=1)
    gain = np.minimum(1.0, ceiling / np.maximum(level, 1e-12))
    reach = count(window + hold)
    smooth = count(window)
    # The lowest gain nearby, then rounded off; the filter spans keep it at or below `gain`.
    low = ndimage.minimum_filter1d(gain, size=2 * reach + 1)
    eased = ndimage.uniform_filter1d(low, size=2 * smooth + 1)
    return x * np.minimum(eased, gain)[:, None]


# ITU-R BS.1770 K-weighting, derived for SR from its analogue prototype.
def _k_weighting():
    def shelf(f0, gain_db, q):
        k = np.tan(np.pi * f0 / SR)
        vh = 10 ** (gain_db / 20)
        vb = vh ** 0.4996667741545416
        a0 = 1 + k / q + k * k
        return [(vh + vb * k / q + k * k) / a0, 2 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0,
                1.0, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]

    def high(f0, q):
        k = np.tan(np.pi * f0 / SR)
        a0 = 1 + k / q + k * k
        return [1.0, -2.0, 1.0, 1.0, 2 * (k * k - 1) / a0, (1 - k / q + k * k) / a0]

    return np.array([
        shelf(1681.974450955533, 3.999843853973347, 0.7071752369554196),
        high(38.13547087602444, 0.5003270373238773),
    ])


def loudness(x):
    """Integrated loudness in LUFS (gated, 400 ms blocks) of a stereo signal."""
    weighted = signal.sosfilt(_k_weighting(), x, axis=0)
    block, step = count(0.4), count(0.1)
    powers = np.array([
        np.sum(np.mean(weighted[i:i + block] ** 2, axis=0))
        for i in range(0, len(x) - block + 1, step)
    ])
    lufs = -0.691 + 10 * np.log10(np.maximum(powers, 1e-12))
    kept = powers[lufs > -70]
    gate = -0.691 + 10 * np.log10(np.mean(kept)) - 10
    return -0.691 + 10 * np.log10(np.mean(powers[(lufs > -70) & (lufs > gate)]))


def master(x, target=-16.0, ceiling=MUSIC_PEAK):
    """Shapes, brings a loop to `target` LUFS and holds its peaks under `ceiling`."""
    x = circular(tone_shape, x)
    gain = 10 ** ((target - loudness(x)) / 20)
    for _ in range(4):
        out = circular(lambda y: limit(y, ceiling), x * gain)
        error = target - loudness(out)
        if abs(error) < 0.1:
            break
        gain *= 10 ** (error / 20)
    return out
