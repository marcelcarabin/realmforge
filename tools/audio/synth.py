"""Renders every Realmforge sound from code: no samples, no models.

    uv run --with numpy --with scipy --with soundfile --with matplotlib tools/audio/synth.py

Music goes to crates/app/assets/audio/music/*.ogg, effects to .../sfx/*.wav. A spectrogram and
waveform of each music loop goes to tools/audio/spectrograms/. The run fails if a file clips,
misses the loudness target, has a silent stretch or has a rough loop seam.
Pass names (e.g. `battle click`) to render only those.
"""

import sys
from pathlib import Path

import matplotlib
import numpy as np
import soundfile

import music
import sfx
from instruments import SR
from mix import loudness

matplotlib.use("Agg")
from matplotlib import pyplot  # noqa: E402

HERE = Path(__file__).resolve().parent
ASSETS = HERE.parents[1] / "crates/app/assets/audio"
PLOTS = HERE / "spectrograms"
# libsndfile's Vorbis quality, 0 (best) to 1 (smallest).
COMPRESSION = 0.5


def write_ogg(path, x):
    # libsndfile can crash when handed a long Vorbis buffer in one call, so write in pieces.
    with soundfile.SoundFile(path, "w", SR, 2, format="OGG", subtype="VORBIS",
                             compression_level=COMPRESSION) as out:
        for i in range(0, len(x), SR):
            out.write(x[i:i + SR])


def seam_ratio(x):
    """The jump from the last sample to the first, against the loop's 99.9th percentile step."""
    steps = np.abs(np.diff(x, axis=0))
    return float(np.max(np.abs(x[0] - x[-1])) / np.percentile(steps, 99.9))


def quietest_second(x):
    """RMS in dBFS of the quietest one-second stretch."""
    levels = [np.sqrt(np.mean(x[i:i + SR] ** 2)) for i in range(0, len(x) - SR + 1, SR // 2)]
    return float(20 * np.log10(max(min(levels), 1e-9)))


def plot(name, x, lufs, peak_db):
    mono = x.mean(axis=1)
    figure, (wave, spec, seam) = pyplot.subplots(3, 1, figsize=(13, 9), height_ratios=[1, 2.4, 1])
    t = np.arange(len(mono)) / SR
    wave.plot(t[::20], x[::20, 0], linewidth=0.3)
    wave.set(xlim=(0, t[-1]), ylim=(-1, 1), title=f"{name}: {t[-1]:.1f} s, {lufs:.1f} LUFS, "
                                                     f"peak {peak_db:.2f} dBFS")
    spec.specgram(mono + 1e-9, NFFT=4096, Fs=SR, noverlap=2048, cmap="magma", vmin=-130, vmax=-30)
    spec.set(ylim=(30, 16000), ylabel="Hz")
    spec.set_yscale("symlog", linthresh=500)
    around = np.concatenate([x[-600:, 0], x[:600, 0]])
    seam.plot(np.arange(-600, 600), around, linewidth=0.7)
    seam.axvline(0, color="red", linewidth=0.5)
    seam.set(title="loop seam: last 600 samples, then first 600")
    figure.tight_layout()
    figure.savefig(PLOTS / f"{name}.png", dpi=90)
    pyplot.close(figure)


def render_music(name):
    x = music.render(name)
    path = ASSETS / "music" / f"{name}.ogg"
    write_ogg(path, x)
    # Everything below is measured on what the game will decode.
    decoded, rate = soundfile.read(path, always_2d=True)
    lufs = loudness(decoded)
    peak_db = 20 * np.log10(np.max(np.abs(decoded)))
    ratio, quiet = seam_ratio(decoded), quietest_second(decoded)
    plot(name, decoded, lufs, peak_db)
    duration = len(decoded) / SR
    print(f"{name:10} {duration:6.1f} s  {lufs:6.1f} LUFS  peak {peak_db:6.2f} dB  "
          f"quietest 1 s {quiet:6.1f} dB  seam {ratio:4.2f}  {path.stat().st_size / 1e6:.2f} MB")
    problems = []
    if rate != SR or len(decoded) != len(x):
        problems.append(f"length {len(decoded)} at {rate} Hz, rendered {len(x)}")
    if not 60 <= duration <= 120:
        problems.append("duration outside 60-120 s")
    if abs(lufs + 16) > 0.8:
        problems.append("loudness off target")
    if peak_db > -1.0:
        problems.append("peak too high")
    if quiet < -35:
        problems.append("silent stretch")
    if ratio > 1.0:
        problems.append("rough loop seam")
    return [f"{name}: {p}" for p in problems]


def render_sfx(name):
    x = sfx.render(name)
    path = ASSETS / "sfx" / f"{name}.wav"
    soundfile.write(path, x, SR, subtype="PCM_16")
    peak_db = 20 * np.log10(np.max(np.abs(x)))
    print(f"{name:10} {len(x) / SR:6.2f} s  peak {peak_db:6.2f} dB  "
          f"{path.stat().st_size / 1e3:.0f} kB")
    ok = np.isfinite(x).all() and peak_db <= -3 and abs(x[0]) < 0.01 and abs(x[-1]) < 0.01
    return [] if ok else [f"{name}: bad level or edges"]


def main(names):
    for directory in (ASSETS / "music", ASSETS / "sfx", PLOTS):
        directory.mkdir(parents=True, exist_ok=True)
    unknown = set(names) - set(music.TRACKS) - set(sfx.EFFECTS)
    if unknown:
        sys.exit(f"unknown names: {', '.join(sorted(unknown))}")
    problems = []
    # `victory` names both a loop and a jingle.
    for name in music.TRACKS:
        if not names or name in names:
            problems += render_music(name)
    for name in sfx.EFFECTS:
        if not names or name in names:
            problems += render_sfx(name)
    total = sum(p.stat().st_size for p in ASSETS.rglob("*") if p.is_file())
    print(f"total {total / 1e6:.2f} MB in {ASSETS}")
    if total >= 25e6:
        problems.append("audio is 25 MB or more")
    if problems:
        sys.exit("FAILED\n" + "\n".join(problems))


if __name__ == "__main__":
    main(sys.argv[1:])
