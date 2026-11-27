//! Sprite atlas: every image the UI draws, embedded in the binary. Owned by `art-atlas`.
//!
//! Source art and licences are listed in `ASSETS.md`. Which cell of which sheet shows what is
//! decided by the pure functions at the top of this file, so tests can check them without a
//! window. [`Sprites`] only turns those choices into textures.
//!
//! Every texture built from a sheet holds two animation frames side by side (DawnLike's
//! `…0.png` and `…1.png`; still art is simply repeated).

// The UI does not use the whole atlas yet.
#![allow(dead_code)]

use macroquad::prelude::*;
use realm_adventure::Terrain;
use realm_core::{FactionId, HeroDefId, ResourceKind, UnitId};

/// Side of one source cell in pixels.
const CELL: u16 = 16;
/// Seconds each of the two animation frames stays on screen.
const FRAME_SECONDS: f32 = 0.5;
/// Ground looks available per terrain; `variant` wraps around this.
pub const GROUND_VARIANTS: u32 = 6;
/// Screen pixels per source pixel for panels and buttons.
const UI_SCALE: f32 = 2.0;
/// Corner size of the 48x48 UI nine-slices, in source pixels.
const UI_CORNER: f32 = 8.0;

macro_rules! png {
    ($path:expr) => {
        include_bytes!(concat!("../assets/", $path)) as &[u8]
    };
}
macro_rules! pair {
    ($stem:literal) => {
        (
            png!(concat!("dawnlike/", $stem, "0.png")),
            png!(concat!("dawnlike/", $stem, "1.png")),
        )
    };
}
macro_rules! still {
    ($path:literal) => {
        (png!($path), png!($path))
    };
}

// ---------------------------------------------------------------------------------------------
// Sheets and cells
// ---------------------------------------------------------------------------------------------

/// A source sheet. Each one becomes one texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sheet {
    Avian,
    Demon,
    Elemental,
    Humanoid,
    Plant,
    Player,
    Quadraped,
    Reptile,
    Decor,
    Hill,
    Map,
    Tree,
    Money,
    Rock,
    Chest,
    /// Tiles composed at load time: terrain ground, mines, the timber pile and the flag.
    Baked,
}

impl Sheet {
    /// In declaration order, so `sheet as usize` indexes the texture list.
    const ALL: [Sheet; 16] = [
        Sheet::Avian,
        Sheet::Demon,
        Sheet::Elemental,
        Sheet::Humanoid,
        Sheet::Plant,
        Sheet::Player,
        Sheet::Quadraped,
        Sheet::Reptile,
        Sheet::Decor,
        Sheet::Hill,
        Sheet::Map,
        Sheet::Tree,
        Sheet::Money,
        Sheet::Rock,
        Sheet::Chest,
        Sheet::Baked,
    ];

    /// The PNG bytes of both animation frames; `None` for the composed sheet.
    fn sources(self) -> Option<(&'static [u8], &'static [u8])> {
        Some(match self {
            Sheet::Avian => pair!("Characters/Avian"),
            Sheet::Demon => pair!("Characters/Demon"),
            Sheet::Elemental => pair!("Characters/Elemental"),
            Sheet::Humanoid => pair!("Characters/Humanoid"),
            Sheet::Plant => pair!("Characters/Plant"),
            Sheet::Player => pair!("Characters/Player"),
            Sheet::Quadraped => pair!("Characters/Quadraped"),
            Sheet::Reptile => pair!("Characters/Reptile"),
            Sheet::Decor => pair!("Objects/Decor"),
            Sheet::Hill => pair!("Objects/Hill"),
            // `Map1` only holds the moving water paths, so the map sheet stays still.
            Sheet::Map => still!("dawnlike/Objects/Map0.png"),
            Sheet::Tree => pair!("Objects/Tree"),
            Sheet::Money => still!("dawnlike/Items/Money.png"),
            Sheet::Rock => still!("dawnlike/Items/Rock.png"),
            Sheet::Chest => still!("dawnlike/Items/Chest0.png"),
            Sheet::Baked => return None,
        })
    }

    /// The two-frame image this sheet's texture is made from.
    fn image(self) -> Image {
        match self.sources() {
            Some((first, second)) => side_by_side(&decode(first), &decode(second)),
            None => bake(),
        }
    }
}

/// One 16x16 cell of a sheet, by column and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cell {
    sheet: Sheet,
    col: u16,
    row: u16,
}

const fn cell(sheet: Sheet, col: u16, row: u16) -> Cell {
    Cell { sheet, col, row }
}

impl Cell {
    /// Both frames inside a texture `texture_width` pixels wide.
    fn frames(self, texture_width: f32) -> [Rect; 2] {
        let size = f32::from(CELL);
        let first = Rect::new(
            f32::from(self.col) * size,
            f32::from(self.row) * size,
            size,
            size,
        );
        let second = Rect {
            x: first.x + texture_width / 2.0,
            ..first
        };
        [first, second]
    }
}

// ---------------------------------------------------------------------------------------------
// Creatures and heroes
// ---------------------------------------------------------------------------------------------

/// Shown for ids the atlas does not know: a question mark.
const UNKNOWN: Cell = cell(Sheet::Elemental, 2, 8);

fn unit_cell(id: &str) -> Option<Cell> {
    use Sheet::*;
    Some(match id {
        "emberkin.cinderling" => cell(Demon, 1, 4), // small red imp
        "emberkin.forge_thrower" => cell(Demon, 6, 2), // fiend slinging an arc of fire
        "emberkin.slag_hauler" => cell(Demon, 3, 0), // hunched, heavy brute
        "emberkin.ember_kite" => cell(Avian, 3, 2), // flame-coloured flyer
        "emberkin.anvilguard" => cell(Player, 1, 11), // armoured dwarf with a shield
        "emberkin.kiln_colossus" => cell(Elemental, 0, 1), // fired-clay golem
        "emberkin.magma_sovereign" => cell(Reptile, 1, 0), // winged red dragon

        "tidewardens.shoreling" => cell(Humanoid, 1, 24), // young merfolk
        "tidewardens.reed_archer" => cell(Player, 2, 3),  // archer in reed green
        "tidewardens.brine_warden" => cell(Player, 1, 14), // armoured lizardfolk
        "tidewardens.gull_skirmisher" => cell(Avian, 1, 12), // grey seabird, wings up
        "tidewardens.coral_bulwark" => cell(Reptile, 1, 11), // coral-red shell
        "tidewardens.surge_lancer" => cell(Reptile, 3, 5), // sea naga
        "tidewardens.leviathan_regent" => cell(Reptile, 4, 3), // blue sea dragon

        "thornfolk.sprout" => cell(Plant, 2, 6), // little leaf creature
        "thornfolk.hollow_slinger" => cell(Humanoid, 2, 5), // green-hooded woodlander
        "thornfolk.bramble_ram" => cell(Quadraped, 1, 8), // antlered charger
        "thornfolk.canopy_hawk" => cell(Avian, 7, 6), // brown raptor
        "thornfolk.elder_treant" => cell(Plant, 0, 0), // walking tree
        "thornfolk.wyrdbough_warden" => cell(Elemental, 3, 3), // living wood spirit
        "thornfolk.worldroot_guardian" => cell(Plant, 2, 0), // golden-crowned great tree
        _ => return None,
    })
}

fn hero_cell(id: &str) -> Option<Cell> {
    use Sheet::*;
    Some(match id {
        "kestra_vael" => cell(Humanoid, 6, 4), // red-armoured captain
        "ignis_morrow" => cell(Player, 7, 3),  // flame-robed mage
        "dorran_slagwell" => cell(Humanoid, 4, 9), // miner with a lamp helmet
        "maren_tidewell" => cell(Player, 1, 3), // steel-clad gatekeeper
        "orla_quillmere" => cell(Humanoid, 1, 10), // blue-robed scholar
        "brinn_wickhollow" => cell(Player, 2, 7), // ranger in green
        "sylvine_ashgrove" => cell(Player, 6, 7), // hooded hedge mystic
        "peregrin_moss" => cell(Player, 3, 8), // hatted wanderer
        _ => return None,
    })
}

// ---------------------------------------------------------------------------------------------
// Map objects
// ---------------------------------------------------------------------------------------------

fn town_cell(faction: &str) -> Cell {
    match faction {
        "emberkin" => cell(Sheet::Map, 9, 13),    // red keep
        "tidewardens" => cell(Sheet::Map, 8, 13), // blue-stone keep
        "thornfolk" => cell(Sheet::Map, 9, 12),   // timber great hall
        _ => cell(Sheet::Map, 7, 12),             // plain houses
    }
}

fn pile_cell(kind: ResourceKind) -> Cell {
    match kind {
        ResourceKind::Gold => cell(Sheet::Money, 0, 1),
        ResourceKind::Timber => cell(Sheet::Baked, 0, ROW_TIMBER),
        ResourceKind::Stone => cell(Sheet::Rock, 2, 1),
        ResourceKind::Aether => cell(Sheet::Money, 1, 3),
        ResourceKind::Glimmer => cell(Sheet::Money, 1, 2),
        ResourceKind::Brimsalt => cell(Sheet::Money, 3, 3),
    }
}

fn mine_cell(kind: ResourceKind) -> Cell {
    // The baked mine row follows `ResourceKind::ALL`.
    let col = match kind {
        ResourceKind::Gold => 0,
        ResourceKind::Timber => 1,
        ResourceKind::Stone => 2,
        ResourceKind::Aether => 3,
        ResourceKind::Glimmer => 4,
        ResourceKind::Brimsalt => 5,
    };
    cell(Sheet::Baked, col, ROW_MINES)
}

const CHEST: Cell = cell(Sheet::Chest, 1, 0);
const SHRINE: Cell = cell(Sheet::Decor, 0, 21);
/// Platino, the sprite DawnLike's author asks every user of the set to hide somewhere.
const PLATINO: Cell = cell(Sheet::Reptile, 3, 12);
const PORTAL: Cell = cell(Sheet::Elemental, 4, 2);
const FLAG: Cell = cell(Sheet::Baked, 0, ROW_FLAG);

// ---------------------------------------------------------------------------------------------
// Terrain and roads
// ---------------------------------------------------------------------------------------------

/// Row of a terrain's ground variants in the baked sheet.
fn terrain_row(terrain: Terrain) -> u16 {
    match terrain {
        Terrain::Grass => 0,
        Terrain::Forest => 1,
        Terrain::Hills => 2,
        Terrain::Sand => 3,
        Terrain::Snow => 4,
        Terrain::Swamp => 5,
        Terrain::Water => 6,
        Terrain::Mountain => 7,
    }
}

fn ground_cell(terrain: Terrain, variant: u32) -> Cell {
    let col = (variant % GROUND_VARIANTS) as u16;
    cell(Sheet::Baked, col, terrain_row(terrain))
}

/// The trees, hill or peak standing on a tile, if any.
fn overlay_cell(terrain: Terrain, variant: u32) -> Option<Cell> {
    let pick = |cells: &[Cell]| cells.get(variant as usize % cells.len()).copied();
    let sometimes = |every: u32, c: Cell| (variant % every == every - 1).then_some(c);
    use Sheet::{Hill, Tree};
    match terrain {
        Terrain::Forest => pick(&[
            cell(Tree, 3, 3),
            cell(Tree, 3, 15),
            cell(Tree, 4, 3),
            cell(Tree, 4, 15),
        ]),
        Terrain::Hills => Some(cell(Hill, 15, 0)),
        Terrain::Mountain => pick(&[cell(Hill, 3, 0), cell(Hill, 3, 6), cell(Hill, 11, 0)]),
        Terrain::Snow => sometimes(5, cell(Tree, 3, 21)),
        Terrain::Swamp => sometimes(4, cell(Tree, 9, 3)),
        Terrain::Sand => sometimes(11, cell(Tree, 9, 27)),
        Terrain::Grass | Terrain::Water => None,
    }
}

/// Bits of a road mask: set for each neighbour the road continues into.
pub const ROAD_NORTH: u8 = 1;
/// See [`ROAD_NORTH`].
pub const ROAD_EAST: u8 = 2;
/// See [`ROAD_NORTH`].
pub const ROAD_SOUTH: u8 = 4;
/// See [`ROAD_NORTH`].
pub const ROAD_WEST: u8 = 8;

fn road_cell(mask: u8) -> Cell {
    // Cells of DawnLike's brown path set, which starts at row 9 of the map sheet. It has no
    // dead ends or lone patches, so those use a straight piece.
    let (col, row) = match mask & 0b1111 {
        1 | 4 | 5 => (0, 1), // north-south
        3 => (0, 2),         // north-east
        6 => (0, 0),         // east-south
        7 => (3, 1),         // north-east-south
        9 => (2, 2),         // north-west
        11 => (4, 2),        // north-east-west
        12 => (2, 0),        // south-west
        13 => (5, 1),        // north-south-west
        14 => (4, 0),        // east-south-west
        15 => (4, 1),        // crossroads
        _ => (1, 0),         // east-west, its ends, and a lone patch
    };
    cell(Sheet::Map, col, 9 + row)
}

// ---------------------------------------------------------------------------------------------
// Image composition
// ---------------------------------------------------------------------------------------------

const ROW_MINES: u16 = 8;
const ROW_TIMBER: u16 = 9;
const ROW_FLAG: u16 = 10;
const BAKED_COLS: u16 = 6;
const BAKED_ROWS: u16 = 11;

/// Decodes an embedded PNG. The tests decode every one, so the magenta stand-in never shows
/// in a build that passed them.
fn decode(bytes: &[u8]) -> Image {
    Image::from_file_with_format(bytes, Some(ImageFormat::Png))
        .unwrap_or_else(|_| Image::gen_image_color(CELL, CELL, MAGENTA))
}

fn side_by_side(first: &Image, second: &Image) -> Image {
    let mut out = Image::gen_image_color(first.width * 2, first.height, BLANK);
    let whole = |image: &Image| Rect::new(0.0, 0.0, image.width.into(), image.height.into());
    blit(&mut out, first, whole(first), 0, 0);
    blit(&mut out, second, whole(second), first.width.into(), 0);
    out
}

/// Draws `from` (a rect of `src`) onto `dst` at `(x, y)`, skipping transparent pixels and
/// anything outside either image.
fn blit(dst: &mut Image, src: &Image, from: Rect, x: u32, y: u32) {
    for dy in 0..from.h as u32 {
        for dx in 0..from.w as u32 {
            let (sx, sy) = (from.x as u32 + dx, from.y as u32 + dy);
            let (tx, ty) = (x + dx, y + dy);
            if sx < src.width.into()
                && sy < src.height.into()
                && tx < dst.width.into()
                && ty < dst.height.into()
            {
                let pixel = src.get_pixel(sx, sy);
                if pixel.a > 0.0 {
                    dst.set_pixel(tx, ty, pixel);
                }
            }
        }
    }
}

/// The rect of cell `(col, row)` in a plain 16px grid.
fn grid(col: u16, row: u16) -> Rect {
    let size = f32::from(CELL);
    Rect::new(f32::from(col) * size, f32::from(row) * size, size, size)
}

/// Ground fill cell in `Floor.png` for a terrain.
fn floor_fill(terrain: Terrain) -> (u16, u16) {
    match terrain {
        Terrain::Grass | Terrain::Forest | Terrain::Hills => (8, 7),
        Terrain::Swamp => (8, 10),
        Terrain::Sand => (1, 16),
        Terrain::Snow => (15, 16),
        Terrain::Mountain => (1, 25),
        // Water is taken from the pit sheets instead.
        Terrain::Water => (1, 15),
    }
}

/// Details from `Ground0.png` scattered over each ground variant.
fn ground_decor(terrain: Terrain) -> [Option<(u16, u16)>; GROUND_VARIANTS as usize] {
    const NONE: Option<(u16, u16)> = None;
    match terrain {
        Terrain::Grass => [NONE, NONE, Some((1, 0)), Some((1, 1)), NONE, Some((3, 2))],
        Terrain::Forest => [NONE, Some((1, 0)), NONE, Some((1, 1)), Some((0, 1)), NONE],
        Terrain::Hills => [NONE, NONE, Some((7, 0)), NONE, Some((1, 0)), NONE],
        Terrain::Sand => [NONE, NONE, Some((7, 0)), NONE, NONE, Some((3, 0))],
        Terrain::Snow => [NONE, NONE, Some((5, 0)), NONE, NONE, Some((7, 2))],
        Terrain::Swamp => [
            Some((3, 5)),
            Some((1, 0)),
            Some((2, 5)),
            NONE,
            Some((3, 5)),
            Some((1, 1)),
        ],
        Terrain::Water | Terrain::Mountain => [NONE; GROUND_VARIANTS as usize],
    }
}

const TERRAINS: [Terrain; 8] = [
    Terrain::Grass,
    Terrain::Forest,
    Terrain::Hills,
    Terrain::Sand,
    Terrain::Snow,
    Terrain::Swamp,
    Terrain::Water,
    Terrain::Mountain,
];

/// Builds the composed two-frame sheet.
fn bake() -> Image {
    let floor = decode(png!("dawnlike/Objects/Floor.png"));
    let ground = decode(png!("dawnlike/Objects/Ground0.png"));
    let water = [
        decode(png!("dawnlike/Objects/Pit0.png")),
        decode(png!("dawnlike/Objects/Pit1.png")),
    ];
    let town = decode(png!("kenney-tiny-town/Tilemap/tilemap_packed.png"));
    let hill = decode(png!("dawnlike/Objects/Hill0.png"));
    let money = decode(png!("dawnlike/Items/Money.png"));
    let rock = decode(png!("dawnlike/Items/Rock.png"));
    let log = grid(10, 8);

    let half = u32::from(BAKED_COLS * CELL);
    let mut out = Image::gen_image_color(BAKED_COLS * CELL * 2, BAKED_ROWS * CELL, BLANK);
    for frame in 0..2u16 {
        let left = u32::from(frame) * half;
        let at = |col: u16, row: u16| (left + u32::from(col * CELL), u32::from(row * CELL));

        for terrain in TERRAINS {
            for (col, decor) in (0u16..).zip(ground_decor(terrain)) {
                let (x, y) = at(col, terrain_row(terrain));
                let (fill_col, fill_row) = floor_fill(terrain);
                let sheet = match terrain {
                    Terrain::Water => &water[usize::from(frame)],
                    _ => &floor,
                };
                blit(&mut out, sheet, grid(fill_col, fill_row), x, y);
                if let Some((c, r)) = decor {
                    blit(&mut out, &ground, grid(c, r), x, y);
                }
            }
        }

        // Mines: a rocky mound with a shaft, marked with what comes out of it.
        for (col, kind) in (0u16..).zip(ResourceKind::ALL) {
            let (x, y) = at(col, ROW_MINES);
            blit(&mut out, &hill, grid(3, 0), x, y);
            paint_shaft(&mut out, x, y);
            let (sheet, from) = match kind {
                ResourceKind::Timber => (&town, log),
                ResourceKind::Stone => (&rock, grid(2, 1)),
                other => {
                    let c = pile_cell(other);
                    (&money, grid(c.col, c.row))
                }
            };
            blit(
                &mut out,
                &shrink(sheet, from, 10),
                grid_of(10),
                x + 6,
                y + 6,
            );
        }

        let (x, y) = at(0, ROW_TIMBER);
        blit(&mut out, &town, log, x, y);

        let (x, y) = at(0, ROW_FLAG);
        paint_flag(&mut out, x, y, u32::from(frame));
    }
    out
}

fn grid_of(side: u16) -> Rect {
    Rect::new(0.0, 0.0, side.into(), side.into())
}

/// A nearest-neighbour copy of `from`, `side` pixels square.
fn shrink(src: &Image, from: Rect, side: u16) -> Image {
    let mut out = Image::gen_image_color(side, side, BLANK);
    for y in 0..u32::from(side) {
        for x in 0..u32::from(side) {
            let sx = from.x as u32 + (x * from.w as u32 + from.w as u32 / 2) / u32::from(side);
            let sy = from.y as u32 + (y * from.h as u32 + from.h as u32 / 2) / u32::from(side);
            if sx < src.width.into() && sy < src.height.into() {
                out.set_pixel(x, y, src.get_pixel(sx, sy));
            }
        }
    }
    out
}

fn paint_rect(out: &mut Image, x: u32, y: u32, w: u32, h: u32, color: Color) {
    for py in y..y + h {
        for px in x..x + w {
            out.set_pixel(px, py, color);
        }
    }
}

/// A timber-framed mine entrance in the lower left of a cell.
fn paint_shaft(out: &mut Image, x: u32, y: u32) {
    let timber = color_u8!(210, 125, 44, 255);
    let dark = color_u8!(20, 12, 28, 255);
    paint_rect(out, x + 2, y + 8, 7, 8, dark);
    paint_rect(out, x + 3, y + 9, 5, 1, timber);
    paint_rect(out, x + 3, y + 10, 1, 6, timber);
    paint_rect(out, x + 7, y + 10, 1, 6, timber);
}

/// A pole with a white pennant, so a player colour can be applied as a tint.
fn paint_flag(out: &mut Image, x: u32, y: u32, frame: u32) {
    let outline = color_u8!(20, 12, 28, 255);
    let pole = color_u8!(117, 113, 97, 255);
    let cloth = WHITE;
    let shade = color_u8!(190, 190, 190, 255);

    paint_rect(out, x + 2, y + 1, 3, 15, outline);
    paint_rect(out, x + 3, y + 2, 1, 13, pole);
    for column in 0..9 {
        // The cloth ripples: its outer part sits one pixel lower, alternating with the frame.
        let drop = u32::from((column + frame * 3) % 6 >= 3);
        let top = y + 2 + drop + column / 4;
        let height = 8 - column / 2;
        let px = x + 5 + column;
        paint_rect(out, px, top - 1, 1, height + 2, outline);
        let color = if drop == 1 { shade } else { cloth };
        paint_rect(out, px, top, 1, height, color);
    }
}

// ---------------------------------------------------------------------------------------------
// Textures and drawing
// ---------------------------------------------------------------------------------------------

/// One drawable sprite. Pass it to [`Sprites::draw_sprite`].
#[derive(Clone, Copy)]
pub struct SpriteRef<'a> {
    pub texture: &'a Texture2D,
    /// The first (still) frame inside `texture`.
    pub src: Rect,
    /// Both animation frames; `frames[0] == src`. Still art shows the same picture twice.
    pub frames: [Rect; 2],
    /// Size in source pixels. All art is 16x16, so draw `Large` units at a bigger scale.
    pub size: Vec2,
}

/// How a button currently looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonState {
    Normal,
    Hover,
    Pressed,
}

/// All textures and fonts. Load once at start-up, after the window exists.
pub struct Sprites {
    /// Indexed by `Sheet as usize`.
    sheets: Vec<Texture2D>,
    panel: Texture2D,
    button: Texture2D,
    button_hover: Texture2D,
    button_pressed: Texture2D,
    display_font: Option<Font>,
    title_font: Option<Font>,
    body_font: Option<Font>,
}

fn ui_texture(bytes: &[u8]) -> Texture2D {
    let texture = Texture2D::from_file_with_format(bytes, Some(ImageFormat::Png));
    texture.set_filter(FilterMode::Nearest);
    texture
}

fn font(bytes: &[u8], filter: FilterMode) -> Option<Font> {
    let mut font = load_ttf_font_from_bytes(bytes).ok()?;
    font.set_filter(filter);
    Some(font)
}

impl Sprites {
    /// Uploads every embedded image and parses the fonts. Reads no files.
    pub fn load() -> Sprites {
        let sheets = Sheet::ALL
            .iter()
            .map(|sheet| {
                let texture = Texture2D::from_image(&sheet.image());
                texture.set_filter(FilterMode::Nearest);
                texture
            })
            .collect();
        Sprites {
            sheets,
            panel: ui_texture(png!("kenney-pixel-ui-pack/9-Slice/Ancient/brown.png")),
            button: ui_texture(png!("kenney-pixel-ui-pack/9-Slice/Ancient/tan.png")),
            button_hover: ui_texture(png!("kenney-pixel-ui-pack/9-Slice/Ancient/white.png")),
            button_pressed: ui_texture(png!(
                "kenney-pixel-ui-pack/9-Slice/Ancient/tan_pressed.png"
            )),
            display_font: font(
                include_bytes!("../assets/font-jacquard12/Jacquard12-Regular.ttf"),
                FilterMode::Nearest,
            ),
            // Headings and text use a clear humanist face: the pixel fonts were hard to read at
            // panel sizes. Smooth filtering suits these outline fonts.
            title_font: font(
                include_bytes!("../assets/font-alegreya/AlegreyaSansSC-Bold.ttf"),
                FilterMode::Linear,
            ),
            body_font: font(
                include_bytes!("../assets/font-alegreya/AlegreyaSans-Medium.ttf"),
                FilterMode::Linear,
            ),
        }
    }

    fn sprite(&self, cell: Cell) -> SpriteRef<'_> {
        let texture = &self.sheets[cell.sheet as usize];
        let frames = cell.frames(texture.width());
        SpriteRef {
            texture,
            src: frames[0],
            frames,
            size: vec2(CELL.into(), CELL.into()),
        }
    }

    /// The creature's sprite, or the fallback for an unknown id.
    pub fn unit(&self, id: &UnitId) -> SpriteRef<'_> {
        self.sprite(unit_cell(id.as_str()).unwrap_or(UNKNOWN))
    }

    /// A question mark, for creatures without art.
    pub fn unit_fallback(&self) -> SpriteRef<'_> {
        self.sprite(UNKNOWN)
    }

    /// The hero's sprite, or the fallback for an unknown id.
    pub fn hero(&self, id: &HeroDefId) -> SpriteRef<'_> {
        self.sprite(hero_cell(id.as_str()).unwrap_or(UNKNOWN))
    }

    /// Opaque ground for a tile. Pass any stable per-tile number as `variant`.
    pub fn terrain(&self, terrain: Terrain, variant: u32) -> SpriteRef<'_> {
        self.sprite(ground_cell(terrain, variant))
    }

    /// Transparent trees, hill or peak to draw over [`Sprites::terrain`]. Skip it on roads.
    pub fn terrain_overlay(&self, terrain: Terrain, variant: u32) -> Option<SpriteRef<'_>> {
        overlay_cell(terrain, variant).map(|c| self.sprite(c))
    }

    /// Transparent road piece for a mask of [`ROAD_NORTH`]-style bits.
    pub fn road(&self, mask: u8) -> SpriteRef<'_> {
        self.sprite(road_cell(mask))
    }

    /// A faction's town; unknown factions get plain houses.
    pub fn town(&self, faction: &FactionId) -> SpriteRef<'_> {
        self.sprite(town_cell(faction.as_str()))
    }

    /// The mine producing `kind`.
    pub fn mine(&self, kind: ResourceKind) -> SpriteRef<'_> {
        self.sprite(mine_cell(kind))
    }

    /// A loose pile of `kind` lying on the map.
    pub fn pile(&self, kind: ResourceKind) -> SpriteRef<'_> {
        self.sprite(pile_cell(kind))
    }

    /// The icon for `kind` in resource bars and costs; the same art as [`Sprites::pile`].
    pub fn resource_icon(&self, kind: ResourceKind) -> SpriteRef<'_> {
        self.sprite(pile_cell(kind))
    }

    pub fn chest(&self) -> SpriteRef<'_> {
        self.sprite(CHEST)
    }

    pub fn shrine(&self) -> SpriteRef<'_> {
        self.sprite(SHRINE)
    }

    /// A tiny hidden creature to tuck beside a shrine, rarely or at a small scale.
    pub fn shrine_guardian(&self) -> SpriteRef<'_> {
        self.sprite(PLATINO)
    }

    pub fn portal(&self) -> SpriteRef<'_> {
        self.sprite(PORTAL)
    }

    /// A white waving flag; tint it with the owner's colour.
    pub fn flag(&self) -> SpriteRef<'_> {
        self.sprite(FLAG)
    }

    /// The blackletter logo font, for the game's name and other large display lettering only.
    pub fn display_font(&self) -> Option<&Font> {
        self.display_font.as_ref()
    }

    /// The heading font, if it loaded; `None` means macroquad's default.
    pub fn title_font(&self) -> Option<&Font> {
        self.title_font.as_ref()
    }

    /// The text font, if it loaded; `None` means macroquad's default.
    pub fn body_font(&self) -> Option<&Font> {
        self.body_font.as_ref()
    }

    /// Draws a sprite with its top-left corner at `(x, y)`, `scale` screen pixels per source
    /// pixel. `frame_time` is a running clock in seconds; pass 0.0 to hold the first frame.
    pub fn draw_sprite(
        &self,
        r: &SpriteRef<'_>,
        x: f32,
        y: f32,
        scale: f32,
        frame_time: f32,
        tint: Color,
    ) {
        draw_texture_ex(
            r.texture,
            x,
            y,
            tint,
            DrawTextureParams {
                dest_size: Some(r.size * scale),
                source: Some(r.frames[frame_index(frame_time)]),
                ..Default::default()
            },
        );
    }

    /// A framed dark wooden panel filling `rect`.
    pub fn draw_panel(&self, rect: Rect) {
        draw_nine_slice(&self.panel, rect, WHITE);
    }

    /// A button background filling `rect`.
    pub fn draw_button(&self, rect: Rect, state: ButtonState) {
        let texture = match state {
            ButtonState::Normal => &self.button,
            ButtonState::Hover => &self.button_hover,
            ButtonState::Pressed => &self.button_pressed,
        };
        // The pack's pressed art is nearly identical to the normal one, so darken it too.
        let tint = match state {
            ButtonState::Pressed => Color::new(0.82, 0.82, 0.82, 1.0),
            _ => WHITE,
        };
        draw_nine_slice(texture, rect, tint);
    }
}

fn frame_index(frame_time: f32) -> usize {
    (frame_time.max(0.0) / FRAME_SECONDS) as usize % 2
}

/// The nine `(source, destination)` rects that stretch a square nine-slice over `rect`.
/// Corners shrink if `rect` is too small to hold them.
fn nine_slice(texture_side: f32, rect: Rect) -> [(Rect, Rect); 9] {
    let edge = (UI_CORNER * UI_SCALE)
        .min(rect.w / 2.0)
        .min(rect.h / 2.0)
        .max(0.0);
    let source = [
        (0.0, UI_CORNER),
        (UI_CORNER, texture_side - 2.0 * UI_CORNER),
        (texture_side - UI_CORNER, UI_CORNER),
    ];
    let spans = |start: f32, length: f32| {
        [
            (start, edge),
            (start + edge, (length - 2.0 * edge).max(0.0)),
            (start + length - edge, edge),
        ]
    };
    let (xs, ys) = (spans(rect.x, rect.w), spans(rect.y, rect.h));
    std::array::from_fn(|i| {
        let (col, row) = (i % 3, i / 3);
        (
            Rect::new(source[col].0, source[row].0, source[col].1, source[row].1),
            Rect::new(xs[col].0, ys[row].0, xs[col].1, ys[row].1),
        )
    })
}

fn draw_nine_slice(texture: &Texture2D, rect: Rect, tint: Color) {
    for (source, dest) in nine_slice(texture.width(), rect) {
        if dest.w > 0.0 && dest.h > 0.0 {
            draw_texture_ex(
                texture,
                dest.x,
                dest.y,
                tint,
                DrawTextureParams {
                    dest_size: Some(vec2(dest.w, dest.h)),
                    source: Some(source),
                    ..Default::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use realm_content::Content;
    use std::collections::HashSet;

    fn content() -> Content {
        Content::load_embedded().expect("embedded content")
    }

    /// Width and height from a PNG's IHDR chunk, independent of the decoder under test.
    fn png_size(bytes: &[u8]) -> (u32, u32) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let word = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("4 bytes"));
        (word(16), word(20))
    }

    struct Atlas(Vec<Image>);

    impl Atlas {
        fn new() -> Self {
            Atlas(Sheet::ALL.iter().map(|s| s.image()).collect())
        }

        /// Opaque pixels in each frame; panics if a frame leaves its half of the sheet.
        fn coverage(&self, c: Cell) -> [usize; 2] {
            let image = &self.0[c.sheet as usize];
            let half = f32::from(image.width) / 2.0;
            let frames = c.frames(image.width.into());
            assert!(frames[0].right() <= half, "{c:?} is off the sheet");
            frames.map(|f| {
                assert!(
                    f.right() <= f32::from(image.width) && f.bottom() <= f32::from(image.height),
                    "{c:?} is off the sheet"
                );
                (0..u32::from(CELL))
                    .flat_map(|y| (0..u32::from(CELL)).map(move |x| (x, y)))
                    .filter(|&(x, y)| image.get_pixel(f.x as u32 + x, f.y as u32 + y).a > 0.0)
                    .count()
            })
        }

        fn assert_drawn(&self, c: Cell) {
            // Anything smaller than this is an empty or wrong cell, not a picture.
            let coverage = self.coverage(c);
            assert!(
                coverage.iter().all(|&n| n >= 20),
                "{c:?} is blank: {coverage:?}"
            );
        }
    }

    #[test]
    fn sheet_list_matches_texture_indices() {
        for (index, sheet) in Sheet::ALL.iter().enumerate() {
            assert_eq!(*sheet as usize, index);
        }
    }

    #[test]
    fn every_source_decodes_at_its_header_size() {
        for sheet in Sheet::ALL {
            let Some((first, second)) = sheet.sources() else {
                continue;
            };
            let (w, h) = png_size(first);
            assert_eq!(png_size(second), (w, h), "{sheet:?} frames differ in size");
            let image = sheet.image();
            assert_eq!(
                (u32::from(image.width), u32::from(image.height)),
                (w * 2, h),
                "{sheet:?}"
            );
        }
        // `bake` reads sheets that have no texture of their own.
        for bytes in [
            png!("dawnlike/Objects/Floor.png"),
            png!("dawnlike/Objects/Ground0.png"),
            png!("dawnlike/Objects/Pit0.png"),
            png!("dawnlike/Objects/Pit1.png"),
            png!("kenney-tiny-town/Tilemap/tilemap_packed.png"),
        ] {
            let image = decode(bytes);
            assert_eq!(
                (u32::from(image.width), u32::from(image.height)),
                png_size(bytes)
            );
        }
    }

    #[test]
    fn every_unit_has_its_own_picture() {
        let atlas = Atlas::new();
        let content = content();
        let mut seen = Vec::new();
        assert_eq!(content.units.len(), 21);
        for unit in &content.units {
            let c = unit_cell(unit.id.as_str()).unwrap_or_else(|| panic!("no art for {}", unit.id));
            atlas.assert_drawn(c);
            assert!(!seen.contains(&c), "{} shares its art", unit.id);
            seen.push(c);
        }
    }

    #[test]
    fn every_hero_has_its_own_picture() {
        let atlas = Atlas::new();
        let content = content();
        let mut seen = Vec::new();
        assert_eq!(content.heroes.len(), 8);
        for hero in &content.heroes {
            let c = hero_cell(hero.id.as_str()).unwrap_or_else(|| panic!("no art for {}", hero.id));
            atlas.assert_drawn(c);
            assert!(!seen.contains(&c), "{} shares its art", hero.id);
            seen.push(c);
        }
    }

    #[test]
    fn unknown_ids_have_no_cell() {
        assert_eq!(unit_cell("nobody.nothing"), None);
        assert_eq!(hero_cell("nobody"), None);
        Atlas::new().assert_drawn(UNKNOWN);
    }

    #[test]
    fn every_object_is_drawn() {
        let atlas = Atlas::new();
        let mut towns = Vec::new();
        for faction in &content().factions {
            let c = town_cell(faction.id.as_str());
            atlas.assert_drawn(c);
            assert!(!towns.contains(&c), "{} shares a town", faction.id);
            towns.push(c);
        }
        atlas.assert_drawn(town_cell("unknown"));
        for kind in ResourceKind::ALL {
            atlas.assert_drawn(mine_cell(kind));
            atlas.assert_drawn(pile_cell(kind));
        }
        for c in [CHEST, SHRINE, PLATINO, PORTAL, FLAG] {
            atlas.assert_drawn(c);
        }
    }

    #[test]
    fn ground_is_opaque_and_varied() {
        let atlas = Atlas::new();
        let baked = &atlas.0[Sheet::Baked as usize];
        for terrain in TERRAINS {
            let mut looks = HashSet::new();
            for variant in 0..GROUND_VARIANTS {
                let c = ground_cell(terrain, variant);
                assert_eq!(atlas.coverage(c), [256, 256], "{terrain:?} {variant}");
                looks.insert(baked.sub_image(c.frames(baked.width.into())[0]).bytes);
            }
            // Water moves instead, and mountains are hidden under their peaks.
            if !matches!(terrain, Terrain::Water | Terrain::Mountain) {
                assert!(looks.len() >= 3, "{terrain:?} has {} looks", looks.len());
            }
            assert_eq!(
                ground_cell(terrain, GROUND_VARIANTS),
                ground_cell(terrain, 0)
            );
        }
    }

    #[test]
    fn overlays_and_roads_are_drawn() {
        let atlas = Atlas::new();
        for terrain in TERRAINS {
            for variant in 0..64 {
                if let Some(c) = overlay_cell(terrain, variant) {
                    atlas.assert_drawn(c);
                }
            }
        }
        assert!(overlay_cell(Terrain::Forest, u32::MAX).is_some());
        assert!(overlay_cell(Terrain::Mountain, 7).is_some());
        for mask in 0..16 {
            atlas.assert_drawn(road_cell(mask));
        }
    }

    /// A road piece must reach exactly the edges its mask names (for two or more exits).
    #[test]
    fn road_pieces_connect_the_edges_in_their_mask() {
        let atlas = Atlas::new();
        let map = &atlas.0[Sheet::Map as usize];
        for mask in (0u8..16).filter(|m| m.count_ones() >= 2) {
            let f = road_cell(mask).frames(map.width.into())[0];
            let opaque = |x: u32, y: u32| map.get_pixel(f.x as u32 + x, f.y as u32 + y).a > 0.0;
            let reaches = |edge: u8| {
                (5..11).any(|i| match edge {
                    ROAD_NORTH => opaque(i, 0),
                    ROAD_EAST => opaque(15, i),
                    ROAD_SOUTH => opaque(i, 15),
                    _ => opaque(0, i),
                })
            };
            for edge in [ROAD_NORTH, ROAD_EAST, ROAD_SOUTH, ROAD_WEST] {
                assert_eq!(reaches(edge), mask & edge != 0, "mask {mask}, edge {edge}");
            }
        }
    }

    #[test]
    fn animation_alternates_every_half_second() {
        let times = [0.0, 0.49, 0.5, 0.99, 1.0, -3.0];
        assert_eq!(times.map(frame_index), [0, 0, 1, 1, 0, 0]);
    }

    #[test]
    fn nine_slice_covers_its_rect_even_when_tiny() {
        for rect in [
            Rect::new(10.0, 20.0, 300.0, 100.0),
            Rect::new(0.0, 0.0, 12.0, 6.0),
        ] {
            let parts = nine_slice(48.0, rect);
            let area: f32 = parts.iter().map(|(_, d)| d.w * d.h).sum();
            assert_eq!(area, rect.w * rect.h);
            assert!(parts.iter().all(|(s, d)| s.right() <= 48.0
                && s.bottom() <= 48.0
                && d.x >= rect.x
                && d.right() <= rect.right()));
        }
    }
}
