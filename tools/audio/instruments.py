"""Synthesized instruments. Every voice is built from oscillators, filters and noise.

All functions return mono float arrays at `SR`. Randomness comes from the generator passed in,
so a render is reproducible.
"""

import numpy as np
from scipy import signal

SR = 44100


def hz(midi):
    """Frequency of a MIDI note number (69 = A4 = 440 Hz)."""
    return 440.0 * 2.0 ** ((midi - 69) / 12.0)


def seconds(n):
    """A time axis `n` samples long."""
    return np.arange(n) / SR


def count(duration):
    return max(1, int(round(duration * SR)))


def adsr(n, attack, decay, sustain, release):
    """Envelope over `n` samples; the release is the last `release` seconds."""
    env = np.full(n, sustain, dtype=float)
    a = min(count(attack), n)
    env[:a] = np.linspace(0.0, 1.0, a)
    d = min(count(decay), n - a)
    env[a:a + d] = np.linspace(1.0, sustain, d)
    r = min(count(release), n)
    env[n - r:] *= np.linspace(1.0, 0.0, r)
    return env


def fade_edges(x, fade_in=0.002, fade_out=0.01):
    """Removes clicks at both ends of a sound."""
    y = x.copy()
    a, r = min(count(fade_in), len(y)), min(count(fade_out), len(y))
    y[:a] *= np.linspace(0.0, 1.0, a)
    y[len(y) - r:] *= np.linspace(1.0, 0.0, r)
    return y


def lowpass(x, cutoff, order=2):
    return signal.sosfilt(signal.butter(order, cutoff, "lowpass", fs=SR, output="sos"), x)


def highpass(x, cutoff, order=2):
    return signal.sosfilt(signal.butter(order, cutoff, "highpass", fs=SR, output="sos"), x)


def bandpass(x, low, high, order=2):
    return signal.sosfilt(signal.butter(order, [low, high], "bandpass", fs=SR, output="sos"), x)


def noise(rng, n):
    return rng.uniform(-1.0, 1.0, n)


def pluck(rng, midi, duration, brightness=0.5, decay=2.2):
    """Karplus-Strong plucked string (lute, harp). `decay` is the time to fall by 60 dB."""
    f = hz(midi)
    n = count(duration)
    # Loop delay = whole samples + a fraction + one sample from the three-point damping filter.
    period = SR / f - 1.0
    whole = int(period)
    frac = period - whole
    soft = 0.04 + 0.16 * (1.0 - brightness)
    loop = np.convolve([1.0 - frac, frac], [soft, 1.0 - 2.0 * soft, soft])
    gain = 10.0 ** (-3.0 / (decay * f))
    a = np.zeros(whole + len(loop))
    a[0] = 1.0
    a[whole:] -= gain * loop
    burst = noise(rng, whole + 1)
    burst = lowpass(burst, 900.0 + 7000.0 * brightness, 1)
    burst -= burst.mean()
    # Plucking part way along the string notches out some harmonics.
    shift = max(1, int(len(burst) * 0.18))
    burst = burst - 0.6 * np.concatenate([np.zeros(shift), burst[:-shift]])
    x = np.zeros(n)
    x[: min(n, len(burst))] = burst[:n]
    y = signal.lfilter([1.0], a, x)
    peak = np.max(np.abs(y)) or 1.0
    return fade_edges(y / peak, 0.001, 0.04)


def _harmonics(phase, f, rolloff, top=7000.0, even=1.0):
    """Band-limited sum of sine harmonics over a running `phase` (radians of the fundamental)."""
    out = np.zeros(len(phase))
    for k in range(1, max(2, int(top / f)) + 1):
        weight = k ** -rolloff * (even if k % 2 == 0 else 1.0)
        out += weight * np.sin(k * phase)
    return out


def _phase(f, n, vibrato_depth=0.0, vibrato_rate=5.0, vibrato_delay=0.2, start=0.0):
    t = seconds(n)
    grow = np.clip((t - vibrato_delay) / 0.4, 0.0, 1.0)
    freq = f * (1.0 + vibrato_depth * grow * np.sin(2 * np.pi * vibrato_rate * t))
    return start + 2 * np.pi * np.cumsum(freq) / SR


def pad(rng, midi, duration, attack=0.9, release=1.4, warmth=1.9):
    """Soft pad: three slightly detuned voices with a slow swell."""
    n = count(duration + release)
    out = np.zeros(n)
    for cents in (-7.0, 0.0, 6.0):
        f = hz(midi) * 2.0 ** (cents / 1200.0)
        out += _harmonics(_phase(f, n, start=rng.uniform(0, 2 * np.pi)), f, warmth, top=3200.0)
    return out / 3.0 * adsr(n, attack, 0.3, 0.85, release)


def flute(rng, midi, duration):
    """Wooden recorder: few harmonics, late vibrato and a little breath."""
    f = hz(midi)
    n = count(duration + 0.12)
    phase = _phase(f, n, vibrato_depth=0.006, vibrato_delay=0.25)
    tone = np.sin(phase) + 0.22 * np.sin(2 * phase) + 0.09 * np.sin(3 * phase)
    breath = bandpass(noise(rng, n), min(f * 1.5, 6000), min(f * 4.0, 12000))
    return (tone + 0.12 * breath) * adsr(n, 0.06, 0.15, 0.8, 0.14) * 0.75


def reed(rng, midi, duration):
    """Nasal double reed, strong in odd harmonics."""
    f = hz(midi)
    n = count(duration + 0.1)
    phase = _phase(f, n, vibrato_depth=0.004, vibrato_rate=5.5)
    tone = _harmonics(phase, f, 0.9, top=4500.0, even=0.35)
    return lowpass(tone, 2600.0) * adsr(n, 0.04, 0.1, 0.85, 0.1) * 0.5


def bowed(rng, midi, duration, attack=0.025):
    """Short bowed string for ostinatos and bass lines."""
    f = hz(midi)
    n = count(duration + 0.08)
    out = np.zeros(n)
    for cents in (-5.0, 5.0):
        g = f * 2.0 ** (cents / 1200.0)
        out += _harmonics(_phase(g, n, start=rng.uniform(0, 2 * np.pi)), g, 1.15, top=4200.0)
    scrape = bandpass(noise(rng, n), 1500, 5000) * np.exp(-seconds(n) / 0.03)
    return (out / 2.0 + 0.18 * scrape) * adsr(n, attack, 0.08, 0.65, 0.07) * 0.6


def horn(rng, midi, duration, attack=0.06, bright=1.0):
    """Brass: the upper harmonics open up just after the attack."""
    f = hz(midi)
    n = count(duration + 0.16)
    env = adsr(n, attack, 0.18, 0.78, 0.18)
    opening = env * (0.75 + 0.25 * np.exp(-seconds(n) / 0.35))
    phase = _phase(f, n, vibrato_depth=0.0035, vibrato_delay=0.35, start=rng.uniform(0, 1))
    out = np.zeros(n)
    for k in range(1, max(2, int(6000.0 / f)) + 1):
        out += np.sin(k * phase) / k ** 1.05 * opening ** (1.0 + (k - 1) * 0.22 / bright)
    return out * env ** 0.3 * 0.5


def bell(rng, midi, duration, decay=1.6):
    """Chime built from inharmonic partials, the upper ones dying first."""
    f = hz(midi)
    n = count(duration)
    t = seconds(n)
    out = np.zeros(n)
    for ratio, amp, life in ((1.0, 1.0, 1.0), (2.0, 0.35, 0.7), (2.76, 0.45, 0.45), (5.40, 0.2, 0.25)):
        if f * ratio < SR / 2.2:
            out += amp * np.sin(2 * np.pi * f * ratio * t + rng.uniform(0, 6.28)) * np.exp(-t * 6.9 / (decay * life))
    return fade_edges(out * 0.5, 0.001, 0.05)


def frame_drum(rng, pitch=92.0, duration=0.7, tone=1.0, skin=0.5):
    """Low hand drum: a falling sine for the head and a noise slap."""
    n = count(duration)
    t = seconds(n)
    freq = pitch * (1.0 + 0.7 * np.exp(-t / 0.025))
    head = np.sin(2 * np.pi * np.cumsum(freq) / SR) * np.exp(-t / (duration * 0.28))
    slap = lowpass(noise(rng, n), 1800.0) * np.exp(-t / 0.022)
    return fade_edges(tone * head + skin * slap, 0.001, 0.05)


def tabor(rng, duration=0.18):
    """Small snared drum."""
    n = count(duration)
    t = seconds(n)
    rattle = bandpass(noise(rng, n), 1200, 7000) * np.exp(-t / 0.045)
    body = np.sin(2 * np.pi * 210 * t) * np.exp(-t / 0.035)
    return fade_edges(rattle + 0.5 * body, 0.001, 0.02)


def shaker(rng, duration=0.09):
    n = count(duration)
    t = seconds(n)
    env = np.minimum(t / 0.012, 1.0) * np.exp(-t / 0.028)
    return fade_edges(highpass(noise(rng, n), 5500.0) * env, 0.001, 0.02)


def cymbal(rng, duration=2.2):
    """Soft suspended-cymbal wash."""
    n = count(duration)
    t = seconds(n)
    wash = bandpass(noise(rng, n), 3500, 12000) * np.exp(-t / (duration * 0.3))
    return fade_edges(wash, 0.004, 0.2)
