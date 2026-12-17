"""Generate every image in manifest.py that is not on disk yet, loading the model once.
Run with mflux's own interpreter:  ~/.local/share/uv/tools/mflux/bin/python batch.py [filter]"""
import os, sys, time, hashlib
sys.path.insert(0, os.path.dirname(__file__))
from manifest import all_jobs
from mflux.models.z_image.cli.z_image_turbo_generate import build_parser, ZImageTurboCommand

OUT = os.path.join(os.path.dirname(__file__), "raw")
flt = sys.argv[1] if len(sys.argv) > 1 else ""
jobs = {k: v for k, v in all_jobs().items() if flt in k}
todo = [k for k in jobs if not os.path.exists(os.path.join(OUT, k + ".png"))]
print(f"{len(todo)} of {len(jobs)} to generate", flush=True)
if not todo:
    sys.exit(0)
base = ["-m", "mflux-community/z-image-turbo-mflux-q4", "--base-model", "z-image-turbo", "--steps", "8",
        "--prompt", "x", "--width", "1024", "--height", "1024"]
sys.argv = [sys.argv[0]] + base
args = build_parser().parse_args()
model = ZImageTurboCommand.load(args)
for i, key in enumerate(todo):
    prompt, w, h, _cut = jobs[key]
    args.width, args.height = w, h
    seed = int(hashlib.sha1(key.encode()).hexdigest()[:6], 16)
    t = time.time()
    img = ZImageTurboCommand.generate(model, args, seed, prompt)
    path = os.path.join(OUT, key + ".png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    img.save(path=path, export_json_metadata=False)
    print(f"[{i+1}/{len(todo)}] {key} {time.time()-t:.0f}s", flush=True)
