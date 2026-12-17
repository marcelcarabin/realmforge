//! Painted art, loaded from disk while the game runs. Owned by `art-pipeline`.
//!
//! The files are made by `assets-src/gen/post.py`, which also writes `manifest.txt`: one line
//! per picture with its file, size and anchor (foot point). Every accessor returns `None` for
//! art that is missing or unreadable, so callers can fall back to code-drawn shapes.
//!
//! A picture is decoded the first time it is asked for. macroquad has no safe way to build GPU
//! mipmaps, so each [`Sprite`] keeps its own half-size copies and the draw helpers pick the one
//! closest to the size on screen.

// The UI does not use all of the art API yet.
#![allow(dead_code)]

use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::{Component, Path, PathBuf};

use macroquad::prelude::*;
use realm_adventure::Terrain;
use realm_core::{ArtifactId, FactionId, HeroDefId, UnitId};

const MANIFEST: &str = "manifest.txt";
/// No half-size copy is made of a picture whose shorter side is already this small.
const SMALLEST_LEVEL: u16 = 32;

/// What the manifest says about one picture.
#[derive(Clone, Debug, PartialEq)]
struct Info {
    /// Path relative to the art folder.
    file: String,
    width: u32,
    height: u32,
    /// Foot point in pixels from the top-left corner.
    anchor: (f32, f32),
}

/// `id file width height anchor_x anchor_y`, space separated.
fn parse_line(line: &str) -> Option<(String, Info)> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let [id, file, width, height, x, y] = fields[..] else {
        return None;
    };
    let size = |s: &str| s.parse::<u32>().ok().filter(|n| *n > 0);
    let coordinate = |s: &str| s.parse::<f32>().ok().filter(|n| n.is_finite());
    let inside = Path::new(file)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    let info = Info {
        file: file.to_owned(),
        width: size(width)?,
        height: size(height)?,
        anchor: (coordinate(x)?, coordinate(y)?),
    };
    (inside && !id.starts_with('#')).then(|| (id.to_owned(), info))
}

/// Every well-formed line of a manifest; comments and broken lines are skipped.
/// The picture files a manifest lists, relative to the art folder.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn manifest_files(text: &str) -> Vec<String> {
    parse_manifest(text).into_iter().map(|(_, info)| info.file).collect()
}

/// The manifest's file name inside the art folder.
pub const MANIFEST_FILE: &str = MANIFEST;

fn parse_manifest(text: &str) -> Vec<(String, Info)> {
    text.lines().filter_map(parse_line).collect()
}

/// Where the art folder may be, best first: inside the `.app` bundle that holds `exe`, then in
/// the source tree of the crate at `manifest_dir`.
fn search_paths(exe: Option<&Path>, manifest_dir: &Path) -> Vec<PathBuf> {
    let bundle = exe
        .and_then(Path::parent)
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources/art"));
    bundle
        .into_iter()
        .chain([manifest_dir.join("assets/art")])
        .collect()
}

/// The first candidate holding a manifest.
fn find_root(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates
        .iter()
        .find(|dir| dir.join(MANIFEST).is_file())
        .cloned()
}

fn unit_id(unit: &UnitId) -> String {
    format!("unit/{unit}")
}

fn portrait_id(hero: &HeroDefId) -> String {
    format!("portrait/{hero}")
}

fn building_id(faction: &FactionId, key: &str) -> String {
    format!("building/{faction}.{key}")
}

/// The [`Art::texture`] key for a kind of ground.
pub fn terrain_key(terrain: Terrain) -> &'static str {
    match terrain {
        Terrain::Grass => "grass",
        Terrain::Forest => "forest",
        Terrain::Hills => "hills",
        Terrain::Sand => "sand",
        Terrain::Snow => "snow",
        Terrain::Swamp => "swamp",
        Terrain::Water => "water",
        Terrain::Mountain => "mountain",
        Terrain::CaveFloor => "cavefloor",
        Terrain::Fungus => "fungus",
        Terrain::Rock => "caverock",
    }
}

/// `src` at half the size. Colours are weighted by alpha so clear pixels do not darken or tint
/// the edges; fully clear blocks keep their plain average colour for the sampler to blend with.
fn halve(src: &Image) -> Image {
    let (sw, sh) = (usize::from(src.width), usize::from(src.height));
    let (width, height) = ((src.width / 2).max(1), (src.height / 2).max(1));
    let mut bytes = Vec::with_capacity(usize::from(width) * usize::from(height) * 4);
    for y in 0..usize::from(height) {
        for x in 0..usize::from(width) {
            let mut weighted = [0u32; 3];
            let mut plain = [0u32; 3];
            let mut alpha = 0u32;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let at = ((y * 2 + dy).min(sh - 1) * sw + (x * 2 + dx).min(sw - 1)) * 4;
                let a = u32::from(src.bytes[at + 3]);
                alpha += a;
                for c in 0..3 {
                    let value = u32::from(src.bytes[at + c]);
                    weighted[c] += value * a;
                    plain[c] += value;
                }
            }
            for c in 0..3 {
                let value = (weighted[c] + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or((plain[c] + 2) / 4);
                bytes.push(value as u8);
            }
            bytes.push(((alpha + 2) / 4) as u8);
        }
    }
    Image {
        bytes,
        width,
        height,
    }
}

/// Index of the smallest level still at least `wanted` pixels wide. `widths` shrink.
fn pick_level(widths: &[f32], wanted: f32) -> usize {
    widths.iter().rposition(|w| *w >= wanted).unwrap_or(0)
}

/// The largest rectangle of `size`'s shape centred inside `rect`.
fn fit_rect(size: Vec2, rect: Rect) -> Rect {
    let scale = (rect.w / size.x).min(rect.h / size.y);
    let (w, h) = (size.x * scale, size.y * scale);
    Rect::new(
        rect.x + (rect.w - w) / 2.0,
        rect.y + (rect.h - h) / 2.0,
        w,
        h,
    )
}

/// The centred part of a `size` picture that has `rect`'s shape.
fn cover_source(size: Vec2, rect: Rect) -> Rect {
    let scale = (rect.w / size.x).max(rect.h / size.y);
    let (w, h) = (rect.w / scale, rect.h / scale);
    Rect::new((size.x - w) / 2.0, (size.y - h) / 2.0, w, h)
}

/// Where a picture lands when drawn `height` tall with its anchor on `foot`.
fn anchored_rect(size: Vec2, anchor: Vec2, foot: Vec2, height: f32, flip_x: bool) -> Rect {
    let scale = height / size.y;
    let anchor_x = if flip_x { size.x - anchor.x } else { anchor.x };
    Rect::new(
        foot.x - anchor_x * scale,
        foot.y - anchor.y * scale,
        size.x * scale,
        height,
    )
}

/// One loaded picture. Derefs to its full-size [`Texture2D`].
pub struct Sprite {
    /// Full size first, each following one half as large.
    levels: Vec<Texture2D>,
    anchor: Vec2,
    /// The coverage of a small level of the picture, for pointing at its shape.
    mask: Mask,
    /// The picture's shape in plain white, made on first use (for glows and outlines).
    silhouette: OnceCell<Texture2D>,
}

/// One alpha value per pixel of a shrunken copy of a picture.
struct Mask {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

impl Mask {
    fn of(image: &Image) -> Mask {
        Mask {
            width: usize::from(image.width),
            height: usize::from(image.height),
            alpha: image.bytes.as_chunks::<4>().0.iter().map(|p| p[3]).collect(),
        }
    }

    /// The alpha at `uv` (0..1 across the picture); outside it, clear.
    fn at(&self, uv: Vec2) -> u8 {
        if !(0.0..1.0).contains(&uv.x) || !(0.0..1.0).contains(&uv.y) || self.alpha.is_empty() {
            return 0;
        }
        let x = ((uv.x * self.width as f32) as usize).min(self.width - 1);
        let y = ((uv.y * self.height as f32) as usize).min(self.height - 1);
        self.alpha[y * self.width + x]
    }
}

/// Pictures are pointed at on a copy at most this many pixels on a side.
const MASK_SIDE: u16 = 256;

impl Deref for Sprite {
    type Target = Texture2D;

    fn deref(&self) -> &Texture2D {
        &self.levels[0]
    }
}

impl Sprite {
    fn new(image: Image, anchor: Vec2) -> Sprite {
        let upload = |image: &Image| {
            let texture = Texture2D::from_image(image);
            texture.set_filter(FilterMode::Linear);
            texture
        };
        let mut levels = vec![upload(&image)];
        let mut mask = (image.width.max(image.height) <= MASK_SIDE).then(|| Mask::of(&image));
        let mut current = image;
        while current.width.min(current.height) > SMALLEST_LEVEL {
            current = halve(&current);
            levels.push(upload(&current));
            if mask.is_none() && current.width.max(current.height) <= MASK_SIDE {
                mask = Some(Mask::of(&current));
            }
        }
        let mask = mask.unwrap_or_else(|| Mask::of(&current));
        Sprite { levels, anchor, mask, silhouette: OnceCell::new() }
    }

    /// Whether the picture is solid at `uv` (0..1 across it): what pointing at it hits.
    pub fn solid_at(&self, uv: Vec2) -> bool {
        self.mask.at(uv) >= 96
    }

    /// The solid part of the picture's shape in white, at the mask's size. Half-clear
    /// pixels are left out: a glow drawn behind the picture would show through them.
    pub fn silhouette(&self) -> &Texture2D {
        self.silhouette.get_or_init(|| {
            let solid = |a: u8| (u32::from(a.saturating_sub(150)) * 255 / 80).min(255) as u8;
            let bytes = self.mask.alpha.iter().flat_map(|&a| [255, 255, 255, solid(a)]).collect();
            let image = Image { bytes, width: self.mask.width as u16, height: self.mask.height as u16 };
            let texture = Texture2D::from_image(&image);
            texture.set_filter(FilterMode::Linear);
            texture
        })
    }

    /// Foot point in full-size pixels from the top-left corner.
    pub fn anchor(&self) -> Vec2 {
        self.anchor
    }

    /// Draws the part `source` (in full-size pixels) stretched over `dest`.
    fn draw_part(&self, source: Rect, dest: Rect, flip_x: bool) {
        self.draw_part_tinted(source, dest, flip_x, WHITE);
    }

    fn draw_part_tinted(&self, source: Rect, dest: Rect, flip_x: bool, tint: Color) {
        let full = self.levels[0].size();
        let widths: Vec<f32> = self.levels.iter().map(Texture2D::width).collect();
        let wanted = dest.w.abs() * full.x / source.w * screen_dpi_scale();
        let level = &self.levels[pick_level(&widths, wanted)];
        let shrink = level.size() / full;
        draw_texture_ex(
            level,
            dest.x,
            dest.y,
            tint,
            DrawTextureParams {
                dest_size: Some(dest.size()),
                source: Some(Rect::new(
                    source.x * shrink.x,
                    source.y * shrink.y,
                    source.w * shrink.x,
                    source.h * shrink.y,
                )),
                flip_x,
                ..Default::default()
            },
        );
    }

    fn whole(&self) -> Rect {
        Rect::new(0.0, 0.0, self.width(), self.height())
    }
}

/// Draws the whole picture as large as fits inside `rect`, centred, keeping its shape.
pub fn draw_fit(sprite: &Sprite, rect: Rect) {
    sprite.draw_part(sprite.whole(), fit_rect(sprite.size(), rect), false);
}

/// [`draw_fit`] with the picture's colours multiplied by `tint` (its alpha fades it).
pub fn draw_fit_tinted(sprite: &Sprite, rect: Rect, tint: Color) {
    sprite.draw_part_tinted(sprite.whole(), fit_rect(sprite.size(), rect), false, tint);
}

/// Where [`draw_fit`] puts the picture inside `rect`.
pub fn fitted(sprite: &Sprite, rect: Rect) -> Rect {
    fit_rect(sprite.size(), rect)
}

/// Fills `rect` completely, cropping what does not fit (for backdrops).
pub fn draw_cover(sprite: &Sprite, rect: Rect) {
    sprite.draw_part(cover_source(sprite.size(), rect), rect, false);
}

/// Draws the picture `height_px` tall with its foot point on `foot_pos`. `flip_x` mirrors it
/// around that point (unit art faces right).
pub fn draw_anchored(sprite: &Sprite, foot_pos: Vec2, height_px: f32, flip_x: bool) {
    let dest = anchored_rect(sprite.size(), sprite.anchor, foot_pos, height_px, flip_x);
    sprite.draw_part(sprite.whole(), dest, flip_x);
}

/// [`draw_anchored`] with the picture's colours multiplied by `tint`.
pub fn draw_anchored_tinted(sprite: &Sprite, foot_pos: Vec2, height_px: f32, flip_x: bool, tint: Color) {
    let dest = anchored_rect(sprite.size(), sprite.anchor, foot_pos, height_px, flip_x);
    sprite.draw_part_tinted(sprite.whole(), dest, flip_x, tint);
}

/// [`draw_anchored`] with a rim of `outline` `width` pixels wide around the picture's shape,
/// so that a small thing stands out from busy ground.
pub fn draw_anchored_outlined(sprite: &Sprite, foot_pos: Vec2, height_px: f32, outline: Color, width: f32) {
    let dest = anchored_rect(sprite.size(), sprite.anchor, foot_pos, height_px, false);
    // Eight copies in the outline colour, nudged around the picture, make its silhouette.
    for step in 0..8 {
        let angle = step as f32 * std::f32::consts::FRAC_PI_4;
        let nudge = vec2(angle.cos(), angle.sin()) * width;
        let rim = Rect::new(dest.x + nudge.x, dest.y + nudge.y, dest.w, dest.h);
        sprite.draw_part_tinted(sprite.whole(), rim, false, outline);
    }
    sprite.draw_part(sprite.whole(), dest, false);
}

struct Entry {
    info: Info,
    /// Filled on first use; `None` inside means loading failed and is not retried.
    sprite: OnceCell<Option<Sprite>>,
}

/// All painted art. Create it after the window exists: pictures become GPU textures.
pub struct Art {
    root: PathBuf,
    entries: HashMap<String, Entry>,
}

impl Art {
    /// Finds the art folder and reads its manifest. Quick: no picture is decoded yet.
    pub fn load() -> Art {
        if cfg!(target_arch = "wasm32") {
            return Art::from_root(Some(PathBuf::from("art")));
        }
        let exe = std::env::current_exe().ok();
        let candidates = search_paths(exe.as_deref(), Path::new(env!("CARGO_MANIFEST_DIR")));
        Art::from_root(find_root(&candidates))
    }

    fn from_root(root: Option<PathBuf>) -> Art {
        let root = root.unwrap_or_default();
        let manifest = if root.as_os_str().is_empty() {
            String::new()
        } else {
            crate::vfs::read_to_string(&root.join(MANIFEST)).unwrap_or_else(|e| {
                eprintln!("art: cannot read {}: {e}", root.display());
                String::new()
            })
        };
        let entries = parse_manifest(&manifest)
            .into_iter()
            .map(|(id, info)| {
                let sprite = OnceCell::new();
                (id, Entry { info, sprite })
            })
            .collect();
        Art { root, entries }
    }

    /// True when no painted art was found at all.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Ids listed in the manifest, in no particular order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// The picture with a manifest id such as `object/chest`, loading it if needed.
    pub fn get(&self, id: &str) -> Option<&Sprite> {
        let entry = self.entries.get(id)?;
        entry.sprite.get_or_init(|| self.read(&entry.info)).as_ref()
    }

    fn read(&self, info: &Info) -> Option<Sprite> {
        let path = self.root.join(&info.file);
        let image = crate::vfs::read(&path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| Image::from_file_with_format(&bytes, None).map_err(|e| e.to_string()))
            .and_then(|image| {
                let size = (u32::from(image.width), u32::from(image.height));
                if size == (info.width, info.height) {
                    Ok(image)
                } else {
                    Err(format!("size {size:?} does not match the manifest"))
                }
            });
        match image {
            Ok(image) => Some(Sprite::new(image, Vec2::from(info.anchor))),
            Err(e) => {
                eprintln!("art: {}: {e}", path.display());
                None
            }
        }
    }

    /// A creature, facing right; anchored at its feet. An upgraded creature without art of its
    /// own borrows its base creature's picture (drawn with a badge, see [`upgraded_from`]).
    pub fn unit(&self, id: &UnitId) -> Option<&Sprite> {
        self.get(&unit_id(id)).or_else(|| upgraded_from(id).and_then(|base| self.get(&unit_id(base))))
    }

    /// A hero's square portrait.
    pub fn portrait(&self, id: &HeroDefId) -> Option<&Sprite> {
        self.get(&portrait_id(id))
    }

    /// A treasure's inventory icon, if one has been painted.
    pub fn artifact(&self, id: &ArtifactId) -> Option<&Sprite> {
        self.get(&format!("artifact/{id}"))
    }

    /// The armour stand behind the hero screen's slots.
    pub fn doll(&self) -> Option<&Sprite> {
        self.get("doll/mannequin")
    }

    /// A faction's town building; `key` is `keep`, `hall`, `fort`, `market`, `tavern`, `mage`, `forge`
    /// or `dwelling_1` to `dwelling_7`.
    pub fn building(&self, faction: &FactionId, key: &str) -> Option<&Sprite> {
        self.get(&building_id(faction, key))
    }

    /// An adventure map object, e.g. `chest`, `mine.gold`, `town.emberkin`, `tree.oak`.
    pub fn object(&self, key: &str) -> Option<&Sprite> {
        self.get(&format!("object/{key}"))
    }

    /// A seamless square texture: a [`terrain_key`], or `road`, `parchment`, `wood`.
    pub fn texture(&self, key: &str) -> Option<&Sprite> {
        self.get(&format!("texture/{key}"))
    }

    /// A wide scene: `menu`, `town.<faction>` or `battle.<ground>`.
    pub fn backdrop(&self, key: &str) -> Option<&Sprite> {
        self.get(&format!("backdrop/{key}"))
    }
}

/// The base creature an upgraded creature improves on, from the embedded content; `None` for
/// base creatures.
pub fn upgraded_from(id: &UnitId) -> Option<&'static UnitId> {
    static UPGRADES: std::sync::OnceLock<HashMap<UnitId, UnitId>> = std::sync::OnceLock::new();
    UPGRADES
        .get_or_init(|| {
            realm_content::Content::load_embedded()
                .map(|c| c.upgrades.into_iter().map(|u| (u.unit.id, u.from)).collect())
                .unwrap_or_default()
        })
        .get(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("realm-art-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bundle_resources_are_searched_before_the_source_tree() {
        let exe = Path::new("/A/Realmforge.app/Contents/MacOS/Realmforge");
        assert_eq!(
            search_paths(Some(exe), Path::new("/src/crates/app")),
            vec![
                PathBuf::from("/A/Realmforge.app/Contents/Resources/art"),
                PathBuf::from("/src/crates/app/assets/art"),
            ]
        );
    }

    #[test]
    fn outside_a_bundle_only_the_source_tree_is_searched() {
        let dev = vec![PathBuf::from("/src/crates/app/assets/art")];
        let exe = Path::new("/src/target/debug/realmforge");
        assert_eq!(search_paths(Some(exe), Path::new("/src/crates/app")), dev);
        assert_eq!(search_paths(None, Path::new("/src/crates/app")), dev);
    }

    #[test]
    fn the_first_folder_with_a_manifest_wins() {
        let base = temp_dir("root");
        let (empty, second, third) = (base.join("a"), base.join("b"), base.join("c"));
        for dir in [&empty, &second, &third] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(second.join(MANIFEST), "").unwrap();
        fs::write(third.join(MANIFEST), "").unwrap();
        let paths = [base.join("missing"), empty.clone(), second.clone(), third];
        assert_eq!(find_root(&paths), Some(second));
        assert_eq!(find_root(&[empty]), None);
    }

    #[test]
    fn manifest_lines_give_size_anchor_and_file() {
        let text = "# id file width height anchor_x anchor_y\n\n\
                    unit/a.b unit/a.b.png 300 512 140.5 512\n";
        assert_eq!(
            parse_manifest(text),
            vec![(
                "unit/a.b".to_owned(),
                Info {
                    file: "unit/a.b.png".to_owned(),
                    width: 300,
                    height: 512,
                    anchor: (140.5, 512.0),
                }
            )]
        );
    }

    #[test]
    fn bad_manifest_lines_are_skipped() {
        let text = "short a.png 1 2\n\
                    nan a.png 10 10 x 1\n\
                    zero a.png 0 10 0 0\n\
                    inf a.png 10 10 inf 1\n\
                    long a.png 10 10 1 1 extra\n\
                    up ../a.png 10 10 1 1\n\
                    abs /etc/a.png 10 10 1 1\n\
                    ok a.png 10 10 5 10\n";
        let ids: Vec<_> = parse_manifest(text).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, ["ok"]);
    }

    #[test]
    fn missing_art_is_none_and_never_a_crash() {
        let none = Art::from_root(None);
        assert!(none.object("chest").is_none());
        assert!(none.is_empty());

        let dir = temp_dir("broken");
        fs::write(
            dir.join(MANIFEST),
            "object/chest object/chest.png 4 4 2 4\nobject/bad bad.png 4 4 2 4\n",
        )
        .unwrap();
        fs::write(dir.join("bad.png"), b"not a picture").unwrap();
        let art = Art::from_root(Some(dir));
        assert!(!art.is_empty());
        assert!(art.object("chest").is_none(), "listed but file missing");
        assert!(art.object("bad").is_none(), "listed but undecodable");
        assert!(art.object("unlisted").is_none());
    }

    #[test]
    fn jpeg_files_decode() {
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut bytes)
            .encode(&[128; 8 * 4 * 3], 8, 4, image::ColorType::Rgb8)
            .unwrap();
        let img = Image::from_file_with_format(&bytes, None).unwrap();
        assert_eq!((img.width, img.height), (8, 4));
    }

    #[test]
    fn the_mask_answers_where_the_picture_is_solid() {
        // 2x2: only the lower right pixel is opaque.
        let image = Image { bytes: [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [9, 9, 9, 255]].concat(), width: 2, height: 2 };
        let mask = Mask::of(&image);
        assert_eq!(mask.at(vec2(0.75, 0.75)), 255);
        assert_eq!(mask.at(vec2(0.25, 0.75)), 0);
        assert_eq!(mask.at(vec2(0.25, 0.25)), 0);
        assert_eq!(mask.at(vec2(1.2, 0.75)), 0, "outside the picture");
        assert_eq!(mask.at(vec2(0.75, -0.1)), 0, "outside the picture");
    }

    #[test]
    fn halving_ignores_the_colour_of_transparent_pixels() {
        // One opaque red pixel among three transparent green ones: stays red, quarter alpha.
        let src = Image {
            width: 2,
            height: 2,
            bytes: vec![255, 0, 0, 255, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0],
        };
        let half = halve(&src);
        assert_eq!((half.width, half.height), (1, 1));
        assert_eq!(half.bytes, vec![255, 0, 0, 64]);
    }

    #[test]
    fn halving_clear_pixels_keeps_their_colour_and_handles_odd_sizes() {
        let src = Image {
            width: 3,
            height: 1,
            bytes: [10, 20, 30, 0].repeat(3),
        };
        let half = halve(&src);
        assert_eq!((half.width, half.height), (1, 1));
        assert_eq!(half.bytes, vec![10, 20, 30, 0]);
    }

    #[test]
    fn the_smallest_level_still_covering_the_screen_size_is_drawn() {
        let widths = [512.0, 256.0, 128.0, 64.0];
        assert_eq!(pick_level(&widths, 900.0), 0);
        assert_eq!(pick_level(&widths, 300.0), 0);
        assert_eq!(pick_level(&widths, 256.0), 1);
        assert_eq!(pick_level(&widths, 100.0), 2);
        assert_eq!(pick_level(&widths, 1.0), 3);
    }

    #[test]
    fn fitting_keeps_the_aspect_and_centres() {
        let dest = fit_rect(vec2(200.0, 100.0), Rect::new(10.0, 10.0, 100.0, 100.0));
        assert_eq!(dest, Rect::new(10.0, 35.0, 100.0, 50.0));
    }

    #[test]
    fn covering_crops_the_source_around_its_centre() {
        let src = cover_source(vec2(200.0, 100.0), Rect::new(0.0, 0.0, 50.0, 50.0));
        assert_eq!(src, Rect::new(50.0, 0.0, 100.0, 100.0));
    }

    #[test]
    fn anchoring_puts_the_foot_point_on_the_position_even_when_flipped() {
        let (size, anchor) = (vec2(100.0, 200.0), vec2(30.0, 200.0));
        let foot = vec2(500.0, 400.0);
        assert_eq!(
            anchored_rect(size, anchor, foot, 100.0, false),
            Rect::new(485.0, 300.0, 50.0, 100.0)
        );
        assert_eq!(
            anchored_rect(size, anchor, foot, 100.0, true),
            Rect::new(465.0, 300.0, 50.0, 100.0)
        );
    }

    #[test]
    fn ids_match_the_generator_manifest() {
        assert_eq!(
            unit_id(&UnitId::new("emberkin.anvilguard")),
            "unit/emberkin.anvilguard"
        );
        assert_eq!(
            portrait_id(&HeroDefId::new("kestra_vael")),
            "portrait/kestra_vael"
        );
        assert_eq!(
            building_id(&FactionId::new("thornfolk"), "keep"),
            "building/thornfolk.keep"
        );
        assert_eq!(terrain_key(Terrain::Swamp), "swamp");
    }
}

