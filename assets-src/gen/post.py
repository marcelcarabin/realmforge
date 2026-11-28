"""Turn the raw generated images (raw/<kind>/<id>.png) into game art in crates/app/assets/art.

    ~/.local/share/uv/tools/rembg/bin/python post.py [filter] [--force]

Any Python may start it: when rembg is not importable it restarts itself with the interpreter
of the rembg uv tool. Only new or changed raw files are processed. Next to the pictures it
writes manifest.txt (id file width height anchor_x anchor_y), which the game loads, and
.state.json, which remembers what each picture was made from."""

import argparse
import hashlib
import io
import json
import os
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REMBG_PYTHON = Path.home() / ".local/share/uv/tools/rembg/bin/python"
MAIN_GEN = Path.home() / "code/realmforge/assets-src/gen"

try:
    import numpy as np
    from PIL import Image
    from scipy import ndimage
    import rembg
except ImportError:
    if Path(sys.executable) == REMBG_PYTHON or not REMBG_PYTHON.exists():
        raise
    os.execv(REMBG_PYTHON, [str(REMBG_PYTHON), str(Path(__file__).resolve()), *sys.argv[1:]])

VERSION = 4  # bump to reprocess everything after changing how pictures are made
MAX_SIDE = {"unit": 512, "building": 512, "object": 512, "portrait": 384, "artifact": 256, "doll": 960}
TEXTURE_SIDE = 512
BACKDROP_WIDTH = 1600
JPEG_KINDS = {"texture", "backdrop"}  # opaque, so JPEG saves most of the space
JPEG_QUALITY = 90

ALPHA_FLOOR = 24  # fainter than this is background haze
SOLID = 250  # at least this opaque: the colour is the object's own
CHROMA_SOFT, CHROMA_SOLID = 50, 130  # max-min of RGB: below, trust rembg; above, solid
OFF_BALANCE = 0.22  # share of the width the feet may sit from the body's middle
ISLAND_SHARE = 0.01  # detached blobs smaller than this share of the largest one are dropped


def firm_up(rgb, rgba):
    """rembg leaves flames and bright magic half see-through. The raw background and its shadows
    are neutral grey, so a strongly coloured pixel that rembg partly kept belongs to the figure.
    `rgb` is the raw picture, `rgba` the cut-out of it."""
    border = np.concatenate([rgb[0], rgb[-1], rgb[:, 0], rgb[:, -1]])
    background = np.median(border, axis=0)
    pixels = rgb.astype(np.float32)
    alpha = rgba[..., 3] / np.float32(255)
    chroma = pixels.max(axis=2) - pixels.min(axis=2)
    colourful = np.clip((chroma - CHROMA_SOFT) / (CHROMA_SOLID - CHROMA_SOFT), 0, 1)
    kept = np.clip((alpha * 255 - ALPHA_FLOOR) / ALPHA_FLOOR, 0, 1)
    firm = alpha + (1 - alpha) * colourful * kept
    raised = firm > alpha + 1 / 255
    # What the colour must have been for this opacity to give the raw pixel over the grey.
    own = background + (pixels - background) / np.maximum(firm, 1e-3)[..., None]
    out = rgba.copy()
    out[raised, :3] = np.clip(np.rint(own[raised]), 0, 255)
    out[..., 3] = np.rint(firm * 255)
    return out


def clean_alpha(rgba):
    """Remove haze, stray islands and the grey rim left by the cut-out."""
    rgb, alpha = rgba[..., :3].copy(), rgba[..., 3].copy()
    alpha[alpha < ALPHA_FLOOR] = 0

    labels, count = ndimage.label(alpha > 0, structure=np.ones((3, 3)))
    if count > 1:
        areas = np.bincount(labels.ravel())
        areas[0] = 0
        keep = areas >= areas.max() * ISLAND_SHARE
        keep[0] = False
        alpha[~keep[labels]] = 0

    # Shave one pixel off the outline, then soften the step it leaves.
    eroded = ndimage.grey_erosion(alpha, size=(3, 3))
    soft = ndimage.gaussian_filter(eroded.astype(np.float32), 0.6)
    alpha = np.minimum(alpha, np.rint(soft)).astype(np.uint8)
    alpha[alpha < ALPHA_FLOOR] = 0

    # Rim pixels are mixed with the grey background: give them the nearest inside colour.
    inside = ndimage.binary_erosion(alpha >= SOLID, iterations=2)
    if inside.any():
        distance, (ys, xs) = ndimage.distance_transform_edt(~inside, return_indices=True)
        rim = (~inside) & (distance <= 8)
        rgb[rim] = rgb[ys[rim], xs[rim]]
    return np.dstack([rgb, alpha])


def bleed(rgba):
    """Give clear pixels the nearest visible colour, so filtering never pulls in a fringe."""
    clear = rgba[..., 3] == 0
    if clear.any() and not clear.all():
        ys, xs = ndimage.distance_transform_edt(clear, return_distances=False, return_indices=True)
        rgba = rgba.copy()
        rgba[..., :3] = rgba[ys, xs, :3]
    return rgba


def trim(rgba, bottom_margin):
    """Crop to the visible pixels plus a small margin (none below when the feet must touch)."""
    ys, xs = np.nonzero(rgba[..., 3])
    if len(ys) == 0:
        raise ValueError("nothing left after removing the background")
    cut = rgba[ys.min() : ys.max() + 1, xs.min() : xs.max() + 1]
    margin = max(2, round(max(cut.shape[:2]) * 0.02))
    below = margin if bottom_margin else 0
    return np.pad(cut, ((margin, below), (margin, margin), (0, 0)))


def shrink(image, max_side):
    scale = max_side / max(image.size)
    if scale >= 1:
        return image
    size = tuple(max(1, round(side * scale)) for side in image.size)
    return image.resize(size, Image.LANCZOS)  # Pillow weights RGBA by alpha itself


def foot_point(rgba):
    """Middle of what touches the ground: the lowest 8% of the visible figure. When that is far
    to one side of the body (a flyer's trailing tail), the body's own middle is used."""
    visible = rgba[..., 3] >= 128
    if not visible.any():
        visible = rgba[..., 3] > 0
    ys, xs = np.nonzero(visible)
    bottom = ys.max()
    band = ys >= bottom - max(1, round((bottom - ys.min()) * 0.08))
    x = float(xs[band].min() + xs[band].max() + 1) / 2
    body = float(xs.mean()) + 0.5
    if abs(x - body) > (xs.max() - xs.min() + 1) * OFF_BALANCE:
        x = body
    return (x, float(bottom + 1))


def blend_seam(pixels, axis):
    """Make `pixels` wrap along `axis`: crossfade with a half-offset copy of itself, which is
    continuous at the border; the original covers the copy's own seam in the middle."""
    length = pixels.shape[axis]
    position = (np.arange(length) + 0.5) / length
    to_edge = np.minimum(position, 1 - position) * 2  # 0 at the border, 1 in the middle
    t = np.clip(to_edge / 0.6, 0, 1)
    weight = t * t * (3 - 2 * t)
    weight[[0, -1]] = 0
    shape = [1, 1, 1]
    shape[axis] = length
    weight = weight.reshape(shape)
    rolled = np.roll(pixels, length // 2, axis=axis)
    mean = pixels.mean(axis=(0, 1))
    # Dividing by the weights' length keeps the contrast a plain average would wash out.
    mixed = (pixels - mean) * weight + (rolled - mean) * (1 - weight)
    return mixed / np.sqrt(weight**2 + (1 - weight) ** 2) + mean


def seamless(rgb):
    pixels = blend_seam(blend_seam(rgb.astype(np.float32), 1), 0)
    return np.clip(np.rint(pixels), 0, 255).astype(np.uint8)


def cut_out(image, session):
    # By default rembg multiplies colour by alpha, which turns soft glows and flames dark.
    # Decontaminating recovers their own colour, with the grey background taken out.
    cut = rembg.remove(image.convert("RGB"), session=session, decontaminate=True)
    return firm_up(np.array(image.convert("RGB")), np.array(cut.convert("RGBA")))


def make(kind, cutout, image, session):
    """The finished picture and its anchor."""
    if cutout:
        rgba = trim(clean_alpha(cut_out(image, session)), bottom_margin=kind != "unit")
        out = shrink(Image.fromarray(rgba), MAX_SIDE.get(kind, 512))
        rgba = np.array(out)
        if kind == "unit":  # resampling can leave an empty row under the feet
            rgba = rgba[: np.nonzero(rgba[..., 3].max(axis=1))[0].max() + 1]
        return Image.fromarray(bleed(rgba)), foot_point(rgba)
    out = image.convert("RGB")
    if kind == "texture":
        out = out.resize((TEXTURE_SIDE, TEXTURE_SIDE), Image.LANCZOS)
        out = Image.fromarray(seamless(np.array(out)))
    elif kind == "backdrop":
        height = round(out.height * BACKDROP_WIDTH / out.width)
        out = out.resize((BACKDROP_WIDTH, height), Image.LANCZOS)
    else:
        out = shrink(out, MAX_SIDE.get(kind, 512))
    return out, (out.width / 2, float(out.height))


def write_atomically(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    temp = path.with_name(path.name + ".tmp")
    temp.write_bytes(data)
    os.replace(temp, path)


def save(state, out):
    ordered = dict(sorted(state.items()))
    lines = ["# id file width height anchor_x anchor_y (written by post.py)"]
    for key, e in ordered.items():
        lines.append(f"{key} {e['file']} {e['width']} {e['height']} "
                     f"{e['anchor'][0]:.1f} {e['anchor'][1]:.1f}")
    write_atomically(out / "manifest.txt", ("\n".join(lines) + "\n").encode())
    write_atomically(out / ".state.json", (json.dumps(ordered, indent=1) + "\n").encode())


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("filter", nargs="?", default="", help="only ids containing this")
    parser.add_argument("--force", action="store_true", help="reprocess unchanged files too")
    parser.add_argument("--gen", type=Path, help="folder holding manifest.py")
    parser.add_argument("--raw", type=Path, help="raw images (default: <gen>/raw)")
    parser.add_argument("--out", type=Path, default=HERE.parents[1] / "crates/app/assets/art")
    parser.add_argument("--model", default="isnet-general-use", help="rembg model")
    args = parser.parse_args()

    # In a git worktree only this script is checked out; the rest lives in the main checkout.
    gen = args.gen or (HERE if (HERE / "manifest.py").exists() else MAIN_GEN)
    sys.path.insert(0, str(gen))
    sys.dont_write_bytecode = True
    from manifest import all_jobs

    raw = args.raw or gen / "raw"
    state_file = args.out / ".state.json"
    state = json.loads(state_file.read_text()) if state_file.exists() else {}
    session = None
    done = skipped = missing = 0
    failed = []
    for key, job in all_jobs().items():
        if args.filter not in key:
            continue
        source = raw / f"{key}.png"
        if not source.exists():
            missing += 1
            continue
        kind, cutout = key.split("/")[0], job[3]
        try:
            data = source.read_bytes()
            stamp = f"{VERSION}:{cutout}:{args.model if cutout else '-'}:{hashlib.sha1(data).hexdigest()}"
            old = state.get(key)
            if not args.force and old and old["source"] == stamp and (args.out / old["file"]).exists():
                skipped += 1
                continue
            if cutout and session is None:
                session = rembg.new_session(args.model)
            image, anchor = make(kind, cutout, Image.open(io.BytesIO(data)), session)
            file = f"{key}.{'jpg' if kind in JPEG_KINDS else 'png'}"
            buffer = io.BytesIO()
            if kind in JPEG_KINDS:
                image.save(buffer, "JPEG", quality=JPEG_QUALITY, optimize=True)
            else:
                image.save(buffer, "PNG", optimize=True)
            write_atomically(args.out / file, buffer.getvalue())
        except (OSError, ValueError) as error:  # e.g. a raw file still being written
            print(f"FAILED {key}: {error}", file=sys.stderr)
            failed.append(key)
            continue
        state[key] = {"file": file, "width": image.width, "height": image.height,
                      "anchor": [round(anchor[0], 1), round(anchor[1], 1)], "source": stamp}
        save(state, args.out)  # after every picture, so an interrupted run loses nothing
        done += 1
        print(f"{key} {image.width}x{image.height}", flush=True)
    state = {key: e for key, e in state.items() if (args.out / e["file"]).exists()}
    save(state, args.out)  # drops deleted pictures; a first run with no raw images gets a manifest
    print(f"{done} processed, {skipped} unchanged, {missing} not generated yet, {len(failed)} failed")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
