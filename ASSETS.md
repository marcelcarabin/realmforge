# Art, sound and fonts

## Art: our own
Every picture in the game (creatures, hero portraits, town buildings, map objects, terrain textures and
backdrops) was generated for Realmforge on this machine with the Z-Image-Turbo model (Apache 2.0) from the
prompts in `assets-src/gen/manifest.py`, then cut out and sized by `assets-src/gen/post.py`.
The processed files are in `crates/app/assets/art/`. No third-party art is used: nothing in `crates/app/assets`
or in the code derives from a third-party image pack. The only third-party asset that ships is the font below.
The generation scripts (`manifest.py`, `batch.py`, `post.py`) are in `assets-src/gen/`; the raw generated images
are not kept in the repository.

## Sound: our own
All music and sound effects are synthesized from code by `tools/audio/synth.py` (no samples, no models).
Files: `crates/app/assets/audio/`.

## Fonts
| Font | Authors | Source | Licence | Files |
|---|---|---|---|---|
| Alegreya Sans (text and headings) | The Alegreya Sans Project Authors (Huerta Tipográfica) | https://github.com/huertatipografica/Alegreya-Sans | [SIL OFL 1.1](https://openfontlicense.org) | `crates/app/assets/font-alegreya/AlegreyaSans-Medium.ttf`, `AlegreyaSansSC-Bold.ttf` (modified: lining figures made the default with opentype-feature-freezer), `OFL.txt` |

The OFL needs its licence text shipped with the fonts (`OFL.txt`, also copied into the app bundle with the
fonts' folder); no on-screen credit is required.
