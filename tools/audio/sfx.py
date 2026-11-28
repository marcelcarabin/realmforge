"""One-shot sound effects. Each returns a mono array; `EFFECTS` pairs it with a peak level."""

import numpy as np

import instruments as inst
from instruments import SR, count, seconds
from mix import reverb_ir
from scipy import signal


class Canvas:
    """A mono buffer that sounds are placed on at times in seconds."""

    def __init__(self, duration):
        self.out = np.zeros(count(duration))

    def add(self, at, sound, gain=1.0):
        start = count(at) if at > 0 else 0
        end = min(len(self.out), start + len(sound))
        self.out[start:end] += gain * sound[:end - start]


def room(rng, x, decay, amount):
    """A little mono reverb, kept inside the sound's own length."""
    ir = reverb_ir(rng, decay, predelay=0.006)[:, 0]
    return x + amount * signal.fftconvolve(x, ir)[:len(x)]


def burst(rng, duration, low, high, life):
    """Band-limited noise that dies away with time constant `life`."""
    n = count(duration)
    return inst.fade_edges(inst.bandpass(inst.noise(rng, n), low, high) * np.exp(-seconds(n) / life))


def sweep(rng, duration, start, end, width=0.35):
    """Noise through a band that slides from `start` to `end` Hz."""
    n = count(duration)
    x = inst.noise(rng, n)
    out = np.zeros(n)
    block = 256
    state = None
    for i in range(0, n, block):
        centre = start * (end / start) ** (i / n)
        sos = signal.butter(2, [centre * (1 - width), centre * (1 + width)], "bandpass", fs=SR,
                            output="sos")
        if state is None:
            state = np.zeros((len(sos), 2))
        out[i:i + block], state = signal.sosfilt(sos, x[i:i + block], zi=state)
    return out


def metal(rng, base, duration, life):
    """Clang of struck iron: clustered inharmonic partials."""
    n = count(duration)
    t = seconds(n)
    out = np.zeros(n)
    for ratio in (1.0, 1.47, 2.09, 2.56, 3.41, 4.33):
        f = base * ratio * rng.uniform(0.995, 1.005)
        out += np.sin(2 * np.pi * f * t) * np.exp(-t / (life / ratio ** 0.5)) / ratio ** 0.4
    return inst.fade_edges(out / 3.0, 0.0008, 0.03)


def coin(rng, duration=0.22):
    base = rng.uniform(2900, 4100)
    return metal(rng, base, duration, 0.05)


def click(rng):
    c = Canvas(0.09)
    c.add(0, burst(rng, 0.03, 1400, 5200, 0.006), 0.8)
    c.add(0, inst.frame_drum(rng, 420, 0.07, 0.9, 0.1))
    return c.out


def page(rng):
    c = Canvas(0.34)
    swish = sweep(rng, 0.26, 1500, 5200, 0.6)
    swish *= np.sin(np.linspace(0, np.pi, len(swish))) ** 2
    c.add(0, swish, 0.8)
    c.add(0.2, burst(rng, 0.08, 900, 4000, 0.015), 0.45)
    return c.out


def build(rng):
    """Two hammer blows on timber and iron, then a chime."""
    c = Canvas(1.9)
    for at, gain in ((0.0, 0.85), (0.24, 1.0)):
        c.add(at, inst.frame_drum(rng, 150, 0.25, 1.0, 0.8), gain)
        c.add(at, metal(rng, 780, 0.3, 0.07), 0.45 * gain)
    for i, midi in enumerate((74, 78, 81, 86)):
        c.add(0.52 + 0.085 * i, inst.bell(rng, midi, 1.25, 1.3), 0.42)
    return room(rng, c.out, 0.9, 0.22)


def recruit(rng):
    """A purse of coins counted out, with a short drum tap."""
    c = Canvas(0.95)
    c.add(0, inst.frame_drum(rng, 120, 0.3, 0.8, 0.3), 0.8)
    for i in range(9):
        c.add(0.05 + 0.052 * i + rng.uniform(0, 0.02), coin(rng), rng.uniform(0.35, 0.7))
    c.add(0.57, coin(rng, 0.35), 0.6)
    return room(rng, c.out, 0.5, 0.15)


def step(rng):
    """Four soft hoofbeats on turf."""
    c = Canvas(0.72)
    for i, at in enumerate((0.0, 0.11, 0.32, 0.43)):
        c.add(at, inst.frame_drum(rng, 135 - 18 * (i % 2), 0.16, 0.7, 0.2), 0.9 - 0.15 * (i % 2))
        c.add(at, burst(rng, 0.09, 500, 2600, 0.018), 0.35)
    return inst.lowpass(c.out, 3200)


def end_turn(rng):
    """A far horn: a short note rising to a long one."""
    c = Canvas(2.3)
    c.add(0.0, inst.horn(rng, 57, 0.32, 0.07, 0.9), 0.8)
    c.add(0.40, inst.horn(rng, 64, 1.1, 0.09, 1.0), 1.0)
    c.add(0.40, inst.horn(rng, 52, 1.1, 0.11, 0.8), 0.45)
    return room(rng, c.out, 1.5, 0.35)


def melee(rng):
    c = Canvas(0.6)
    swing = sweep(rng, 0.12, 600, 2600, 0.5) * np.linspace(0, 1, count(0.12)) ** 2
    c.add(0.0, swing, 0.5)
    c.add(0.11, inst.frame_drum(rng, 105, 0.3, 1.0, 0.9), 1.0)
    c.add(0.11, metal(rng, 1150, 0.45, 0.11), 0.6)
    c.add(0.11, burst(rng, 0.2, 700, 6000, 0.03), 0.7)
    return room(rng, c.out, 0.5, 0.15)


def shot(rng):
    """Bowstring, flight, and the thud of a hit."""
    c = Canvas(0.66)
    c.add(0.0, inst.pluck(rng, 43, 0.16, 0.8, 0.25), 0.9)
    flight = sweep(rng, 0.27, 3800, 1700, 0.25)
    flight *= np.sin(np.linspace(0, np.pi, len(flight))) ** 1.5
    c.add(0.05, flight, 0.7)
    c.add(0.31, inst.frame_drum(rng, 175, 0.18, 0.8, 0.9), 0.75)
    return room(rng, c.out, 0.4, 0.12)


def spell(rng):
    """A rising shimmer that bursts into bright notes."""
    c = Canvas(1.6)
    rise = sweep(rng, 0.55, 350, 4800, 0.3) * np.linspace(0, 1, count(0.55)) ** 1.5
    c.add(0.0, inst.fade_edges(rise, 0.01, 0.12), 0.55)
    for i, midi in enumerate((69, 72, 76, 81, 84, 88)):
        c.add(0.08 + 0.065 * i, inst.bell(rng, midi, 0.9, 0.9), 0.25 + 0.03 * i)
    c.add(0.5, inst.cymbal(rng, 0.9), 0.3)
    return room(rng, c.out, 1.1, 0.35)


def death(rng):
    """A falling groan and a heavy fall."""
    c = Canvas(1.1)
    n = count(0.55)
    t = seconds(n)
    pitch = 190 * np.exp(-t * 1.9)
    phase = 2 * np.pi * np.cumsum(pitch * (1 + 0.04 * np.sin(2 * np.pi * 23 * t))) / SR
    groan = sum(np.sin(k * phase) / k for k in range(1, 12))
    c.add(0.0, inst.lowpass(groan, 900) * inst.adsr(n, 0.03, 0.1, 0.7, 0.3), 0.5)
    c.add(0.42, inst.frame_drum(rng, 58, 0.6, 1.0, 0.7), 1.0)
    c.add(0.43, burst(rng, 0.35, 120, 1500, 0.07), 0.5)
    return room(rng, c.out, 0.7, 0.2)


def victory(rng):
    """A bright four-second brass fanfare in D: a call, a rising answer and a held major chord."""
    c = Canvas(4.0)
    for at, midi, length in ((0.0, 62, 0.16), (0.2, 62, 0.16), (0.4, 66, 0.16), (0.6, 69, 0.36),
                             (1.02, 66, 0.2), (1.28, 74, 1.0), (2.4, 69, 0.2), (2.6, 71, 0.2),
                             (2.8, 74, 0.2), (3.0, 78, 0.2), (3.2, 74, 0.8)):
        c.add(at, inst.horn(rng, midi, length, 0.03, 1.2), 0.8)
    for midi in (50, 57, 66):
        c.add(1.28, inst.horn(rng, midi, 1.0, 0.06), 0.35)
    for midi in (62, 69):
        c.add(3.2, inst.horn(rng, midi, 0.8, 0.04, 1.1), 0.45)
    for at in (0.0, 0.6, 1.28, 3.2):
        c.add(at, inst.frame_drum(rng, 75, 0.9), 0.7)
    c.add(3.2, inst.cymbal(rng, 1.6), 0.25)
    return room(rng, c.out, 1.2, 0.25)


def defeat(rng):
    """A four-second low lament: a falling horn line over a dark pad, ending on a low drum."""
    c = Canvas(4.0)
    for at, midi, length in ((0.0, 57, 0.5), (0.58, 53, 0.5), (1.16, 52, 0.5), (1.74, 50, 1.0),
                             (2.9, 49, 0.6)):
        c.add(at, inst.horn(rng, midi, length, 0.12, 0.7), 0.8)
        c.add(at, inst.pad(rng, midi - 12, length, 0.15, 0.4), 0.35)
    for midi in (53, 57):
        c.add(1.74, inst.pad(rng, midi, 1.6, 0.3, 0.4), 0.3)
    c.add(2.9, inst.pad(rng, 38, 1.0, 0.3, 0.4), 0.35)
    for at in (0.0, 1.74, 2.9):
        c.add(at, inst.frame_drum(rng, 55, 1.3, 1.0, 0.2), 0.8)
    return room(rng, c.out, 1.5, 0.3)


def gold(rng):
    c = Canvas(0.75)
    for i, midi in enumerate((83, 88)):
        c.add(0.09 * i, inst.bell(rng, midi, 0.55, 0.6), 0.55)
    for i in range(5):
        c.add(0.015 + 0.045 * i, coin(rng), 0.4)
    return room(rng, c.out, 0.5, 0.18)


def error(rng):
    """Two low, flat knocks."""
    c = Canvas(0.34)
    for at, midi in ((0.0, 47), (0.13, 43)):
        c.add(at, inst.reed(rng, midi, 0.09), 1.0)
        c.add(at, inst.reed(rng, midi + 1, 0.09), 0.5)
    return inst.lowpass(c.out, 1400)


def claw(rng):
    """Three quick raking swipes down through the air, and a low thump as the body takes them."""
    c = Canvas(0.5)
    for i, at in enumerate((0.0, 0.065, 0.13)):
        rake = sweep(rng, 0.07, 3400, 1300, 0.45) * np.sin(np.linspace(0, np.pi, count(0.07))) ** 1.2
        c.add(at, rake, 0.55 - 0.05 * i)
    c.add(0.14, inst.frame_drum(rng, 120, 0.22, 0.9, 0.8), 0.8)
    c.add(0.14, burst(rng, 0.12, 900, 5000, 0.02), 0.45)
    return room(rng, c.out, 0.3, 0.08)


def blade(rng):
    """A long swish of a sword, then the short ring of struck steel."""
    c = Canvas(0.6)
    swish = sweep(rng, 0.16, 2400, 800, 0.4) * np.linspace(0, 1, count(0.16)) ** 1.3
    c.add(0.0, swish, 0.5)
    c.add(0.14, metal(rng, 1750, 0.35, 0.07), 0.7)
    c.add(0.14, burst(rng, 0.1, 1200, 7000, 0.015), 0.5)
    return room(rng, c.out, 0.4, 0.12)


def impact(rng):
    """A heavy blunt blow: a deep drum, a crack and a rumble of stone or timber giving way."""
    c = Canvas(0.9)
    c.add(0.0, inst.frame_drum(rng, 64, 0.55, 0.9, 0.8), 1.0)
    c.add(0.0, burst(rng, 0.2, 90, 2400, 0.03), 0.8)
    rumble = burst(rng, 0.6, 40, 420, 0.22)
    c.add(0.03, rumble, 0.5)
    return room(rng, c.out, 0.8, 0.22)


def magic(rng):
    """An arcane zap: a thin rising whine that ends in a clear bell and a fizz."""
    c = Canvas(0.75)
    whine = sweep(rng, 0.3, 900, 5200, 0.2) * np.linspace(0, 1, count(0.3)) ** 2
    c.add(0.0, inst.fade_edges(whine, 0.005, 0.05), 0.45)
    c.add(0.26, inst.bell(rng, 84, 0.55, 0.7), 0.4)
    c.add(0.3, burst(rng, 0.3, 3000, 9000, 0.06), 0.25)
    return room(rng, c.out, 0.6, 0.2)


# name -> (maker, peak in dBFS). Frequent interface sounds sit lower.
EFFECTS = {
    "click": (click, -11.0),
    "page": (page, -13.0),
    "build": (build, -4.0),
    "recruit": (recruit, -6.0),
    "step": (step, -9.0),
    "end_turn": (end_turn, -5.0),
    "melee": (melee, -3.5),
    "shot": (shot, -5.0),
    "spell": (spell, -4.5),
    "death": (death, -4.0),
    "victory": (victory, -3.5),
    "defeat": (defeat, -4.0),
    "gold": (gold, -7.0),
    "error": (error, -10.0),
    "claw": (claw, -6.0),
    "blade": (blade, -4.5),
    "impact": (impact, -4.0),
    "magic": (magic, -5.0),
}


def render(name):
    """The finished effect: seeded, trimmed of trailing silence, set to its peak level."""
    maker, peak_db = EFFECTS[name]
    x = maker(np.random.default_rng(9100 + list(EFFECTS).index(name)))
    x = inst.highpass(x, 40)
    loud = np.nonzero(np.abs(x) > np.max(np.abs(x)) * 0.001)[0]
    x = inst.fade_edges(x[:loud[-1] + 1], 0.001, 0.02)
    return x / np.max(np.abs(x)) * 10 ** (peak_db / 20)
