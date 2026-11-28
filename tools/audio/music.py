"""The four music loops. All tunes and progressions here were written for Realmforge.

Melodies are strings of `note:beats` tokens (`r` is a rest), one string per phrase, so that the
bar arithmetic can be checked. Chords are given per bar.
"""

import numpy as np

import instruments as inst
from instruments import count
from mix import Loop, master

_NAMES = {"C": 0, "D": 2, "E": 4, "F": 5, "G": 7, "A": 9, "B": 11}


def note(name):
    """MIDI number of a name such as `D4`, `F#3` or `Bb5`."""
    step = _NAMES[name[0]]
    rest = name[1:]
    if rest[0] in "#b":
        step += 1 if rest[0] == "#" else -1
        rest = rest[1:]
    return 12 * (int(rest) + 1) + step


def chord(text):
    """`root third fifth ...` as MIDI numbers."""
    return [note(n) for n in text.split()]


def melody(loop, start, text, beats, voice, rng, gain, pan=0.0, send=0.35, legato=0.95, up=0):
    """Plays a phrase that must last exactly `beats` beats."""
    at = 0.0
    for token in text.split():
        name, length = token.split(":")
        length = float(length)
        if name != "r":
            sound = voice(rng, note(name) + up, length * loop.beat * legato)
            human = rng.uniform(0.9, 1.0)
            loop.add(start + at, sound, gain * human, pan, send)
        at += length
    if abs(at - beats) > 1e-6:
        raise ValueError(f"phrase lasts {at} beats, expected {beats}: {text}")


def lute(rng, midi, duration, brightness=0.55):
    return inst.pluck(rng, midi, max(duration, 0.2) + 0.5, brightness, decay=1.8)


def harp(rng, midi, duration):
    return inst.pluck(rng, midi, 2.6, 0.35, decay=3.2)


def pads(loop, rng, bar, bar_beats, tones, gain, send=0.5):
    """A held chord, spread across the stereo field."""
    for i, midi in enumerate(tones):
        sound = inst.pad(rng, midi, bar_beats * loop.beat, attack=0.6, release=1.1)
        loop.add(bar * bar_beats, sound, gain, pan=-0.5 + i / max(1, len(tones) - 1), send=send)


def main_menu(rng):
    """Stately 3/4 in D dorian: lute arpeggios, recorder tune, then horns answer."""
    bpm, per_bar = 84, 3
    Dm, C, G, Am, F = (chord(c) for c in (
        "D3 F3 A3", "C3 E3 G3", "G2 B2 D3", "A2 C3 E3", "F2 A2 C3"))
    verse = [Dm, Dm, C, Dm, F, C, Am, Dm]
    bridge = [F, G, Dm, Am, F, C, G, Am]
    bars = verse + verse + bridge + verse
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        pads(loop, rng, bar, per_bar, [t + 12 for t in tones], 0.085)
        root, third, fifth = tones
        pattern = [root + 12, fifth + 12, root + 24, third + 24, fifth + 12, root + 24]
        for i, midi in enumerate(pattern):
            loop.add(bar * per_bar + i * 0.5, lute(rng, midi, loop.beat * 0.5, 0.45),
                     0.20 if i else 0.27, pan=-0.35, send=0.25)
        loop.add(bar * per_bar, inst.pluck(rng, root, 2.4, 0.25, 2.6), 0.34, send=0.15)
        if bar >= 8:
            loop.add(bar * per_bar, inst.frame_drum(rng, 78, 0.9), 0.30, send=0.3)
            loop.add(bar * per_bar + 2, inst.frame_drum(rng, 118, 0.4, 0.6), 0.13, 0.2, 0.3)

    theme_a = "D4:1 F4:0.5 G4:0.5 A4:1  A4:2 G4:0.5 F4:0.5  E4:1 G4:1 C5:1  A4:3"
    theme_b = "C5:1.5 B4:0.5 A4:1  G4:1 E4:1 G4:1  A4:1 C5:1 B4:0.5 G4:0.5  A4:1 D4:2"
    answer = ("A4:1 C5:1 F5:1  D5:2 B4:1  A4:1 D5:1 F5:0.5 E5:0.5  E5:2 C5:1 "
              " F5:1.5 E5:0.5 C5:1  G5:2 E5:1  D5:1 B4:1 G4:1  A4:3")
    melody(loop, 0, theme_a, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 12, theme_b, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 24, theme_a, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 36, theme_b, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 36, "F3:3 E3:3 E3:3 F3:3", 12, inst.horn, rng, 0.13, -0.15, 0.5)
    melody(loop, 48, answer, 24, inst.reed, rng, 0.27, 0.25)
    melody(loop, 48, "C4:3 D4:3 F4:3 E4:3 C4:3 E4:3 D4:3 E4:3", 24, inst.horn, rng, 0.14, -0.2, 0.5)
    melody(loop, 72, theme_a, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 72, theme_a, 12, inst.horn, rng, 0.13, -0.2, 0.45, up=-12)
    melody(loop, 84, theme_b, 12, inst.flute, rng, 0.30, 0.2)
    melody(loop, 84, theme_b, 12, harp, rng, 0.16, -0.1, 0.5, up=12)
    return master(loop.render(rng, decay=2.6))


def adventure(rng):
    """Calm travelling music in G mixolydian: slow harp, soft pads, a wandering recorder."""
    bpm, per_bar = 70, 4
    G, F, C, Dm, Am, Em = (chord(c) for c in (
        "G2 B2 D3", "F2 A2 C3", "C3 E3 G3", "D3 F3 A3", "A2 C3 E3", "E3 G3 B3"))
    a = [G, G, F, G, C, G, F, G]
    b = [C, Em, F, C, Dm, Am, F, G]
    bars = a + b + a
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        pads(loop, rng, bar, per_bar, [tones[0] + 12, tones[2] + 12, tones[1] + 24], 0.11, 0.6)
        root, third, fifth = tones
        pattern = [root + 12, fifth + 12, root + 24, third + 24, fifth + 24, third + 24, root + 24,
                   fifth + 12]
        for i, midi in enumerate(pattern):
            # The middle section thins to every other note.
            if 8 <= bar < 12 and i % 2:
                continue
            loop.add(bar * per_bar + i * 0.5, harp(rng, midi, 0), 0.15 + 0.05 * (i == 0),
                     pan=-0.45 + 0.1 * i, send=0.4)
        loop.add(bar * per_bar, inst.pluck(rng, root, 3.2, 0.2, 3.5), 0.28, send=0.2)
        if bar % 2 == 0:
            loop.add(bar * per_bar, inst.frame_drum(rng, 68, 1.2, 1.0, 0.15), 0.17, send=0.5)

    walk = ("r:1 D5:1 B4:1 G4:1  A4:1.5 B4:0.5 D5:2  C5:1.5 A4:0.5 F4:2  G4:3 r:1 "
            " r:1 E5:1 D5:1 C5:1  B4:2 D5:1 B4:1  A4:1 C5:1 A4:1 F4:1  G4:3 r:1")
    height = ("E5:3 D5:1  B4:3 r:1  C5:2 A4:1 C5:1  G4:3 r:1 "
              " F5:2 E5:1 D5:1  C5:2 E5:2  F5:1.5 E5:0.5 C5:2  D5:3 r:1")
    melody(loop, 0, walk, 32, inst.flute, rng, 0.23, 0.2, 0.55)
    melody(loop, 32, height, 32, inst.reed, rng, 0.17, 0.25, 0.6)
    melody(loop, 64, walk, 32, inst.flute, rng, 0.23, 0.2, 0.55)
    # A low horn line under the return.
    melody(loop, 64, "B3:4 D4:4 C4:4 B3:4 E4:4 D4:4 C4:4 B3:4", 32, inst.horn, rng, 0.07, -0.3, 0.6)
    return master(loop.render(rng, decay=3.2))


def meadow(rng):
    """Slow and restful, in F with soft sevenths: drifting pads, a gentle harp, a quiet recorder."""
    bpm, per_bar = 56, 4
    Fmaj7, Am7, Bbmaj7, Csus, Dm7, Gm7 = (chord(c) for c in (
        "F2 C3 E3 A3", "A2 E3 G3 C4", "Bb2 F3 A3 D4", "C3 G3 Bb3 F4", "D3 A3 C4 F4", "G2 D3 F3 Bb3"))
    a = [Fmaj7, Am7, Bbmaj7, Csus] * 2
    b = [Dm7, Am7, Bbmaj7, Fmaj7, Gm7, Dm7, Bbmaj7, Csus]
    bars = a + b + a
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root = tones[0]
        for i, midi in enumerate(tones[1:]):
            sound = inst.pad(rng, midi + 12, per_bar * loop.beat, attack=1.6, release=2.2, warmth=2.4)
            loop.add(at, sound, 0.075, pan=-0.5 + 0.5 * i, send=0.7)
        loop.add(at, inst.pluck(rng, root, 4.5, 0.15, 4.5), 0.22, send=0.35)
        # One slow harp figure per bar, rising, then falling in odd bars.
        figure = [t + 12 for t in tones]
        if bar % 2:
            figure = figure[::-1]
        for i, midi in enumerate(figure):
            loop.add(at + i, harp(rng, midi, 0), 0.11 + 0.03 * (i == 0), pan=-0.4 + 0.25 * i, send=0.6)
        if bar % 2 == 1:
            loop.add(at + 2.5, inst.bell(rng, tones[-1] + 24, 2.0, 2.6), 0.035, 0.35, 0.8)

    tune = ("r:2 C5:2  E5:3 D5:1  D5:2 C5:1 A4:1  G4:4 "
            " r:1 A4:1 C5:1 F5:1  E5:4  D5:1.5 C5:0.5 A4:2  G4:3 r:1")
    drift = "A4:2 Bb4:1 A4:1  F4:4  F4:2 D5:2  C5:4"
    melody(loop, 0, tune, 32, inst.flute, rng, 0.17, 0.2, 0.65)
    melody(loop, 32, "F4:4 E4:4 D4:4 C4:4 Bb3:4 A3:4 D4:4 C4:4", 32, inst.horn, rng, 0.07, -0.25, 0.7)
    melody(loop, 48, drift, 16, inst.flute, rng, 0.14, 0.2, 0.7)
    melody(loop, 64, tune, 32, inst.flute, rng, 0.15, 0.2, 0.7)
    melody(loop, 64, tune, 32, inst.bell, rng, 0.03, -0.3, 0.8, up=12)
    return master(loop.render(rng, decay=4.2))


def battle(rng):
    """Driving 4/4 in E phrygian: war drums, bowed ostinato, brass calls."""
    bpm, per_bar = 132, 4
    Em, F, Dm, G, Am, C = (chord(c) for c in (
        "E2 G2 B2", "F2 A2 C3", "D2 F2 A2", "G2 B2 D3", "A2 C3 E3", "C3 E3 G3"))
    intro = [Em, Em, F, Em, Em, Em, F, Dm]
    a = [Em, Em, F, Em, G, F, Dm, Em]
    b = [Am, Am, G, F, Am, C, F, F]
    bars = intro + a + a + b + a
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root, third, fifth = tones
        calm = bar < 8
        # Ostinato in eighths.
        figure = [0, 0, 12, 0, 7, 0, 12, fifth - root]
        for i, step in enumerate(figure):
            accent = 1.0 if i in (0, 3, 6) else 0.65
            loop.add(at + i * 0.5, inst.bowed(rng, root + 12 + step, loop.beat * 0.38),
                     0.19 * accent, pan=-0.3, send=0.15)
        loop.add(at, inst.bowed(rng, root, loop.beat * 3.7, 0.06), 0.22, send=0.1)
        # War drums: a three-three-two pattern.
        for beat, gain in ((0, 0.62), (1.5, 0.45), (3, 0.5)):
            loop.add(at + beat, inst.frame_drum(rng, 66, 0.6, 1.0, 0.4), gain, send=0.2)
        for beat in (2, 3.5):
            loop.add(at + beat, inst.frame_drum(rng, 112, 0.35, 0.8, 0.6), 0.24, 0.3, 0.2)
        if not calm:
            for beat in (1, 3):
                loop.add(at + beat, inst.tabor(rng), 0.19, -0.15, 0.2)
            for i in range(8):
                loop.add(at + i * 0.5 + 0.25, inst.shaker(rng), 0.06 + 0.02 * (i % 2), 0.45, 0.1)
            pads(loop, rng, bar, per_bar, [root + 24, third + 24, fifth + 24], 0.07, 0.35)
        # A fill leads into each new section.
        if bar % 8 == 7:
            for i in range(8):
                loop.add(at + 2 + i * 0.25, inst.frame_drum(rng, 130 - 8 * i, 0.3), 0.18 + 0.035 * i,
                         -0.4 + 0.1 * i, 0.25)
        if bar % 8 == 0 and bar:
            loop.add(at, inst.cymbal(rng), 0.14, 0.1, 0.4)

    call = "r:4  r:2 E3:0.5 F3:0.5 G3:1  F3:4  E3:3 r:1  r:4  r:2 B3:0.5 C4:0.5 B3:1  C4:2 A3:2  D4:3 r:1"
    theme = ("E4:1.5 F4:0.5 E4:1 B3:1  G4:2 E4:2  F4:1.5 G4:0.5 A4:1 F4:1  E4:3 r:1 "
             " B4:1.5 A4:0.5 G4:1 D4:1  A4:2 F4:2  D4:1 F4:1 A4:1 G4:0.5 F4:0.5  E4:3 r:1")
    rise = ("A4:2 C5:1 E5:1  E5:1.5 D5:0.5 C5:2  D5:2 B4:1 G4:1  A4:4 "
            " C5:1 E5:1 A5:2  G5:2 E5:1 C5:1  F5:1.5 E5:0.5 C5:1 A4:1  F5:2 C5:2")
    melody(loop, 0, call, 32, inst.horn, rng, 0.23, 0.15, 0.45)
    melody(loop, 32, theme, 32, inst.horn, rng, 0.25, 0.15, 0.3)
    melody(loop, 64, theme, 32, inst.horn, rng, 0.21, 0.2, 0.3)
    melody(loop, 64, theme, 32, inst.reed, rng, 0.17, -0.25, 0.3, up=12)
    melody(loop, 96, rise, 32, inst.horn, rng, 0.23, 0.15, 0.35)
    melody(loop, 128, theme, 32, inst.horn, rng, 0.25, 0.15, 0.3)
    melody(loop, 128, theme, 32, inst.bowed, rng, 0.15, -0.2, 0.3, up=12)
    return master(loop.render(rng, decay=1.7, wet_level=0.8))


def victory(rng):
    """A fanfare in D that settles into a bright procession and builds back to it."""
    bpm, per_bar = 94, 4
    D, G, A, Bm, Em, C = (chord(c) for c in (
        "D3 F#3 A3", "G2 B2 D3", "A2 C#3 E3", "B2 D3 F#3", "E3 G3 B3", "C3 E3 G3"))
    fan = [D, D, G, A, D, C, G, D]
    march = [D, G, D, A, Bm, G, Em, A]
    rise = [Bm, G, D, A, C, G, A, A]
    bars = fan + march + rise
    # The last bars of the loop lift straight back into the fanfare.
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root, third, fifth = tones
        grand = bar < 8
        pads(loop, rng, bar, per_bar, [root + 12, fifth + 12, third + 24], 0.10 if grand else 0.12)
        loop.add(at, inst.bowed(rng, root - 12 if root >= 45 else root, loop.beat * 1.7, 0.05), 0.2)
        loop.add(at + 2, inst.bowed(rng, fifth - 12, loop.beat * 1.7, 0.05), 0.15)
        loop.add(at, inst.frame_drum(rng, 73, 1.0, 1.0, 0.3), 0.55, send=0.35)
        loop.add(at + 2, inst.frame_drum(rng, 98, 0.8, 1.0, 0.3), 0.35, send=0.35)
        if grand:
            for beat in (1, 1.75, 3, 3.5, 3.75):
                loop.add(at + beat, inst.tabor(rng), 0.14, 0.25, 0.3)
        else:
            for i, midi in enumerate([root + 12, third + 24, fifth + 12, third + 24] * 2):
                loop.add(at + i * 0.5, lute(rng, midi, loop.beat * 0.5, 0.65), 0.17, -0.4, 0.25)
            for beat in (1, 3):
                loop.add(at + beat, inst.tabor(rng), 0.10, 0.25, 0.3)
        if bar % 8 == 0:
            loop.add(at, inst.cymbal(rng, 3.0), 0.17, -0.1, 0.5)
    for i in range(16):
        loop.add(len(bars) * per_bar - 4 + i * 0.25, inst.tabor(rng, 0.12), 0.05 + 0.011 * i, 0.1, 0.3)

    call = ("D4:0.75 D4:0.25 F#4:1 A4:2  D5:1.5 C#5:0.25 B4:0.25 A4:2 "
            " B4:0.75 B4:0.25 D5:1 G5:2  E5:3 C#5:1 "
            " F#5:1.5 E5:0.5 D5:1 A4:1  G5:1.5 E5:0.5 C5:2  B4:1 D5:1 G5:1 F#5:0.5 E5:0.5  D5:4")
    low = "A3:4 F#4:4 G4:4 A4:2 G4:2 A4:4 G4:4 D4:4 F#4:4"
    tune = ("A4:2 F#4:1 A4:1  B4:2 D5:2  A4:1 F#4:1 D4:1 F#4:1  E4:3 r:1 "
            " B4:2 D5:1 F#5:1  D5:2 B4:2  G4:1 B4:1 E5:1 D5:1  C#5:3 r:1")
    climb = ("D5:3 B4:1  D5:2 G5:2  F#5:3 D5:1  E5:4 "
             " E5:2 G5:2  D5:2 B4:2  C#5:2 E5:2  A5:4")
    melody(loop, 0, call, 32, inst.horn, rng, 0.29, 0.15, 0.4)
    melody(loop, 0, low, 32, inst.horn, rng, 0.15, -0.25, 0.4)
    melody(loop, 32, tune, 32, inst.flute, rng, 0.28, 0.2, 0.4)
    melody(loop, 32, tune, 32, inst.reed, rng, 0.10, -0.2, 0.4)
    melody(loop, 64, climb, 32, inst.horn, rng, 0.23, 0.15, 0.45)
    melody(loop, 64, climb, 32, inst.bell, rng, 0.07, -0.3, 0.6, up=12)
    return master(loop.render(rng, decay=2.4))


def emberkin(rng):
    """Warm and minor in A, with a slow forge heartbeat: low frame drums, ticking tabor, reed and horn."""
    bpm, per_bar = 76, 4
    Am, F, G, Em = (chord(c) for c in ("A2 C3 E3", "F2 A2 C3", "G2 B2 D3", "E2 G2 B2"))
    cycle_a = [Am, F, G, Am]
    cycle_b = [F, G, Em, Am]
    bars = (cycle_a + cycle_b) * 4 + cycle_a
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root, third, fifth = tones
        pads(loop, rng, bar, per_bar, [root + 12, fifth + 12, third + 24], 0.09, 0.45)
        pattern = [root + 12, fifth + 12, root + 24, third + 24, fifth + 12, root + 24, third + 24, fifth + 12]
        for i, midi in enumerate(pattern):
            loop.add(at + i * 0.5, lute(rng, midi, loop.beat * 0.5, 0.4), 0.13, pan=-0.35, send=0.3)
        # The hammer: two heavy strikes and a ticking tabor on the off-beats.
        loop.add(at, inst.frame_drum(rng, 62, 0.7, 1.0, 0.3), 0.5, send=0.25)
        loop.add(at + 2, inst.frame_drum(rng, 62, 0.7, 1.0, 0.3), 0.42, send=0.25)
        for beat in (1.5, 3.5):
            loop.add(at + beat, inst.tabor(rng), 0.11, 0.3, 0.2)
        loop.add(at + 3.75, inst.frame_drum(rng, 150, 0.12, 1.0, 0.7), 0.07, -0.2, 0.1)

    ember = "A4:1 C5:0.5 E5:0.5 D5:1 C5:1 A4:1 G4:1 A4:1 E4:1 A4:1 C5:1 E5:1 D5:1 C5:1 B4:1 A4:2"
    glow = "E5:2 D5:1 B4:1 G4:1 A4:1 C5:1 B4:1 A4:1 G4:1 F4:1 E4:2 G4:1 B4:1 A4:1"
    chunks = 9
    for chunk in range(chunks):
        text, voice, gain = (ember, inst.reed, 0.26) if chunk % 2 == 0 else (glow, inst.horn, 0.12)
        melody(loop, chunk * 16, text, 16, voice, rng, gain, 0.2 if chunk % 2 == 0 else -0.2, 0.4,
               up=0 if chunk % 2 == 0 else -12)
    return master(loop.render(rng, decay=3.0))


def tidewardens(rng):
    """Airy and open in D lydian: long sea pads, a soft wash of surf, bells and a wandering flute."""
    bpm, per_bar = 66, 4
    D, E, Bm, A = (chord(c) for c in ("D3 F#3 A3", "E3 G#3 B3", "B2 D3 F#3", "A2 C#3 E3"))
    cycle = [D, E, D, Bm, A, E, D, A]
    bars = cycle * 4
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root, third, fifth = tones
        pads(loop, rng, bar, per_bar, [root + 12, fifth + 12, third + 24], 0.085, 0.8)
        # Surf: band-limited noise rising and falling across each bar.
        n = count(loop.beat * per_bar)
        swell = np.hanning(n) * inst.bandpass(inst.noise(rng, n), 500, 2600)
        loop.add(at, swell, 0.035, pan=0.2 if bar % 2 else -0.2, send=0.6)
        if bar % 2 == 0:
            loop.add(at, inst.bell(rng, tones[-1] + 36, 3.0, 2.2), 0.04, 0.35, 0.8)
        loop.add(at + 2, inst.bell(rng, fifth + 36, 2.4, 2.0), 0.025, -0.35, 0.8)

    tide_a = "D5:2 F#5:1 A5:1 G#5:1 F#5:1 E5:2 D5:1 B4:1 A4:2 r:1 B4:1 D5:2"
    tide_b = "A4:2 C#5:1 E5:1 F#5:2 E5:1 D5:1 C#5:2 B4:1 A4:1 B4:2 A4:2"
    for chunk in range(len(bars) // 4):
        text = tide_a if chunk % 2 == 0 else tide_b
        melody(loop, chunk * 16, text, 16, inst.flute, rng, 0.24, 0.2 if chunk % 2 else -0.15, 0.8,
               legato=1.0)
    return master(loop.render(rng, decay=4.5, wet_level=1.0))


def thornfolk(rng):
    """Woody and dry in E dorian: knocking plucks, a low hand drum, a shaker and a plucked tune."""
    bpm, per_bar = 84, 4
    Em, Am, D, C, Bm = (chord(c) for c in ("E2 G2 B2", "A2 C3 E3", "D3 F#3 A3", "C3 E3 G3", "B2 D3 F#3"))
    cycle = [Em, Am, Em, D, C, D, Em, Bm]
    bars = cycle * 5
    loop = Loop(bpm, len(bars) * per_bar)

    for bar, tones in enumerate(bars):
        at = bar * per_bar
        root, third, fifth = tones
        loop.add(at, inst.pluck(rng, root - 12, 3.0, 0.2, 2.2), 0.24, send=0.15)
        pattern = [root + 12, fifth + 12, root + 24, third + 24, fifth + 24, third + 12, root + 24, fifth + 12]
        for i, midi in enumerate(pattern):
            loop.add(at + i * 0.5, inst.pluck(rng, midi, loop.beat * 0.5, 0.3, decay=1.2),
                     0.17 if i % 2 == 0 else 0.11, pan=-0.45 + 0.13 * i, send=0.25)
        loop.add(at, inst.frame_drum(rng, 80, 0.4, 0.8, 0.5), 0.3, send=0.15)
        for beat in (1, 3):
            loop.add(at + beat, inst.tabor(rng), 0.14, 0.2, 0.15)
        for i in range(8):
            loop.add(at + i * 0.5 + 0.25, inst.shaker(rng), 0.035 + 0.01 * (i % 2), 0.45, 0.1)

    def wood(rng, midi, duration):
        return inst.pluck(rng, midi, max(duration, 0.2) + 0.3, 0.35, decay=1.4)

    tune_a = "D4:1 F4:1 A4:2 G4:1 F4:1 E4:2 D4:1 E4:1 G4:2 F4:1 E4:1 D4:2"
    tune_b = "A4:1 C5:1 B4:1 A4:1 G4:2 E4:1 G4:1 A4:2 r:1 C5:1 B4:1 A4:1 G4:1 E4:1"
    for chunk in range(len(bars) // 4):
        text = tune_a if chunk % 2 == 0 else tune_b
        melody(loop, chunk * 16, text, 16, wood, rng, 0.3, 0.2 if chunk % 2 else -0.2, 0.25, up=12)
    return master(loop.render(rng, decay=2.0, wet_level=0.7))


TRACKS = {
    "main_menu": main_menu,
    "adventure": adventure,
    "battle": battle,
    "victory": victory,
    "meadow": meadow,
    "adventure_emberkin": emberkin,
    "adventure_tidewardens": tidewardens,
    "adventure_thornfolk": thornfolk,
}


def render(name):
    """Renders a track by file stem. Each has its own fixed seed."""
    seed = 7100 + list(TRACKS).index(name)
    return TRACKS[name](np.random.default_rng(seed))
