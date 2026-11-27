# Third-party art and fonts

Everything below is embedded in the `realmforge` binary. The files, and each pack's licence
text, are in `crates/app/assets/`. Which cell shows what is defined in
`crates/app/src/sprites.rs`.

## Required attribution (CC-BY 4.0)

The game's credits, and anything that redistributes the game, must include:

> DawnLike tileset by DragonDePlatino, palette by DawnBringer (CC-BY 4.0)
> https://opengameart.org/content/dawnlike-16x16-universal-rogue-like-tileset-v181
> https://creativecommons.org/licenses/by/4.0/
> Modified: tiles are combined and altered by Realmforge.

Changes made (all at load time; the shipped PNGs are unmodified copies): the two animation
frames of each sheet are joined side by side; ground tiles are composed from floor fills and
ground details; mine sprites are composed from a mountain tile, a painted mine entrance and a
reduced resource picture.

## Packs used

| Pack | Author | Source | Licence | Files used |
|---|---|---|---|---|
| DawnLike 16x16 Universal Rogue-like tileset v1.81 | DragonDePlatino; palette by DawnBringer | https://opengameart.org/content/dawnlike-16x16-universal-rogue-like-tileset-v181 | [CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/) | `Characters/{Avian,Demon,Elemental,Humanoid,Plant,Player,Quadraped,Reptile}{0,1}.png`, `Objects/{Decor,Hill,Pit,Tree}{0,1}.png`, `Objects/{Floor,Ground0,Map0}.png`, `Items/{Chest0,Money,Rock}.png`, `LICENSE.txt`, `README.txt` |
| Tiny Town 1.1 | Kenney (www.kenney.nl) | https://kenney.nl/assets/tiny-town | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | `Tilemap/tilemap_packed.png` (the log: timber pile and sawmill marker), `License.txt` |
| Pixel UI Pack | Kenney Vleugels (www.kenney.nl), with Lynn Evers | https://kenney.nl/assets/pixel-ui-pack | [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) | `9-Slice/Ancient/{brown,tan,tan_pressed,white}.png`, `License.txt` |
| Jacquard 12 (logo font) | The Soft Type Project Authors | https://github.com/scfried/soft-type-jacquard | [SIL OFL 1.1](https://openfontlicense.org) | `Jacquard12-Regular.ttf`, `OFL.txt` |
| Alegreya Sans (text and heading font) | The Alegreya Sans Project Authors (Huerta Tipográfica) | https://github.com/huertatipografica/Alegreya-Sans | [SIL OFL 1.1](https://openfontlicense.org) | `AlegreyaSans-Medium.ttf`, `AlegreyaSansSC-Bold.ttf` (modified: lining figures made the default with opentype-feature-freezer), `OFL.txt` |

The player flag and the mine entrance are drawn by Realmforge's own code.

## Platino

DawnLike's author asks everyone who uses the tileset to hide the Platino sprite somewhere.
He lives in `Characters/Reptile0.png` / `Reptile1.png` (column 3, row 12) and is exposed as
`Sprites::shrine_guardian()`, a small decoration to tuck beside shrines. (Spoiler: this is
the only place he is meant to appear.)
