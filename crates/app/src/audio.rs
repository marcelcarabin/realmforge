//! Sound effects and music, loaded from disk while the game runs. Owned by `audio`.
//!
//! Every file is made by `tools/audio/synth.py`. Anything missing or unreadable is silent, so
//! sound can never stop the game.
//!
//! Keep one [`Audio`] and await [`Audio::update`] once a frame: it loads what is needed, runs
//! the crossfade between music tracks and plays the effects asked for with [`cue`].

// The UI does not use all of the audio API yet.
#![allow(dead_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use macroquad::audio::{
    load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound,
};

/// How long one music track takes to give way to another.
const FADE_SECONDS: f32 = 1.5;
/// The longest step the fade takes in one frame, so a stalled frame does not skip it.
const MAX_STEP: f32 = 0.1;
// The files leave headroom for these: music and an effect at full peak still do not clip.
pub const DEFAULT_MUSIC: f32 = 0.6;
pub const DEFAULT_SFX: f32 = 0.7;

/// A one-shot sound effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    /// A button press.
    Click,
    /// Turning to another tab, list or screen.
    Page,
    /// A building goes up: hammer and chime.
    Build,
    /// Troops or a hero join: coins.
    Recruit,
    /// A hero walks.
    Step,
    /// The turn is over: a horn.
    EndTurn,
    /// A blow lands in battle.
    Melee,
    /// An arrow or other missile.
    Shot,
    /// A spell is cast.
    Spell,
    /// A stack of creatures dies.
    Death,
    /// A battle or the game is won.
    Victory,
    /// A battle or the game is lost.
    Defeat,
    /// Treasure is picked up.
    Gold,
    /// Something cannot be done.
    Error,
    /// A creature rakes with claws.
    Claw,
    /// A creature cuts with a blade.
    Blade,
    /// A heavy blow: a great beast, a ram or a wall giving way.
    Impact,
    /// An arcane bolt.
    Magic,
}

impl Sfx {
    /// Every effect, in declaration order.
    pub const ALL: [Sfx; 18] = [
        Sfx::Click,
        Sfx::Page,
        Sfx::Build,
        Sfx::Recruit,
        Sfx::Step,
        Sfx::EndTurn,
        Sfx::Melee,
        Sfx::Shot,
        Sfx::Spell,
        Sfx::Death,
        Sfx::Victory,
        Sfx::Defeat,
        Sfx::Gold,
        Sfx::Error,
        Sfx::Claw,
        Sfx::Blade,
        Sfx::Impact,
        Sfx::Magic,
    ];

    fn file(self) -> &'static str {
        match self {
            Sfx::Click => "sfx/click.wav",
            Sfx::Page => "sfx/page.wav",
            Sfx::Build => "sfx/build.wav",
            Sfx::Recruit => "sfx/recruit.wav",
            Sfx::Step => "sfx/step.wav",
            Sfx::EndTurn => "sfx/end_turn.wav",
            Sfx::Melee => "sfx/melee.wav",
            Sfx::Shot => "sfx/shot.wav",
            Sfx::Spell => "sfx/spell.wav",
            Sfx::Death => "sfx/death.wav",
            Sfx::Victory => "sfx/victory.wav",
            Sfx::Defeat => "sfx/defeat.wav",
            Sfx::Gold => "sfx/gold.wav",
            Sfx::Error => "sfx/error.wav",
            Sfx::Claw => "sfx/claw.wav",
            Sfx::Blade => "sfx/blade.wav",
            Sfx::Impact => "sfx/impact.wav",
            Sfx::Magic => "sfx/magic.wav",
        }
    }
}

/// A looping piece of music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    /// The title screen and game setup.
    Menu,
    /// Calm music for towns.
    Adventure,
    /// Restful music for the adventure map.
    Meadow,
    /// Tense music for battles.
    Battle,
    /// The fanfare for a game that has been won.
    Victory,
    /// Adventure music for the Emberkin: a warm forge beat under a reed tune.
    AdventureEmberkin,
    /// Adventure music for the Tidewardens: sea pads, surf and bells.
    AdventureTidewardens,
    /// Adventure music for the Thornfolk: knocking plucks and a dry hand drum.
    AdventureThornfolk,
}

impl Track {
    /// Every track, in declaration order.
    pub const ALL: [Track; 8] = [
        Track::Menu,
        Track::Adventure,
        Track::Meadow,
        Track::Battle,
        Track::Victory,
        Track::AdventureEmberkin,
        Track::AdventureTidewardens,
        Track::AdventureThornfolk,
    ];

    /// The adventure music for a faction by its id, or [`Track::Meadow`] for one without its own.
    pub fn adventure_for(faction: &str) -> Track {
        match faction {
            "emberkin" => Track::AdventureEmberkin,
            "tidewardens" => Track::AdventureTidewardens,
            "thornfolk" => Track::AdventureThornfolk,
            _ => Track::Meadow,
        }
    }

    fn file(self) -> &'static str {
        match self {
            Track::Menu => "music/main_menu.ogg",
            Track::Adventure => "music/adventure.ogg",
            Track::Meadow => "music/meadow.ogg",
            Track::Battle => "music/battle.ogg",
            Track::Victory => "music/victory.ogg",
            Track::AdventureEmberkin => "music/adventure_emberkin.ogg",
            Track::AdventureTidewardens => "music/adventure_tidewardens.ogg",
            Track::AdventureThornfolk => "music/adventure_thornfolk.ogg",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

thread_local! {
    static CUES: RefCell<Vec<Sfx>> = const { RefCell::new(Vec::new()) };
    /// A mute toggle asked for by code without the [`Audio`] at hand.
    static TOGGLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether sound is muted, as of the last frame, for drawing.
    static MUTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Asks for sound to be muted or unmuted; see [`take_mute_request`].
pub fn request_mute_toggle() {
    TOGGLE.with(|t| t.set(true));
}

/// Whether a mute toggle was asked for since the last call.
pub fn take_mute_request() -> bool {
    TOGGLE.with(|t| t.replace(false))
}

/// Whether sound was muted at the end of the last frame.
pub fn muted() -> bool {
    MUTED.with(std::cell::Cell::get)
}

/// Asks for `sfx` at the next [`Audio::update`], from code that has no [`Audio`] at hand.
/// Asking for the same effect again before then plays it once.
pub fn cue(sfx: Sfx) {
    CUES.with_borrow_mut(|cues| {
        if !cues.contains(&sfx) {
            cues.push(sfx);
        }
    });
}

fn take_cues() -> Vec<Sfx> {
    CUES.with_borrow_mut(std::mem::take)
}

/// The volume settings, each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Volumes {
    master: f32,
    music: f32,
    sfx: f32,
    muted: bool,
}

impl Default for Volumes {
    fn default() -> Volumes {
        Volumes {
            master: 1.0,
            music: DEFAULT_MUSIC,
            sfx: DEFAULT_SFX,
            muted: false,
        }
    }
}

impl Volumes {
    fn heard(&self, channel: f32) -> f32 {
        if self.muted {
            0.0
        } else {
            self.master * channel
        }
    }
}

fn unit_range(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Which track is wanted and how far each has faded in. Gains are linear, so two tracks
/// crossing over are never louder than one.
#[derive(Clone, Copy, Debug, Default)]
struct Crossfade {
    target: Option<Track>,
    gains: [f32; Track::ALL.len()],
}

impl Crossfade {
    fn step(&mut self, seconds: f32) {
        let change = seconds.clamp(0.0, MAX_STEP) / FADE_SECONDS;
        for track in Track::ALL {
            let gain = &mut self.gains[track.index()];
            *gain = if self.target == Some(track) {
                (*gain + change).min(1.0)
            } else {
                (*gain - change).max(0.0)
            };
        }
    }

    fn gain(&self, track: Track) -> f32 {
        self.gains[track.index()]
    }

    /// True while `track` should be running, even if it cannot be heard yet.
    fn sounding(&self, track: Track) -> bool {
        self.target == Some(track) || self.gain(track) > 0.0
    }
}

/// Where the audio folder may be, best first: inside the `.app` bundle that holds `exe`, then
/// in the source tree of the crate at `manifest_dir`.
fn search_paths(exe: Option<&Path>, manifest_dir: &Path) -> Vec<PathBuf> {
    let bundle = exe
        .and_then(Path::parent)
        .filter(|dir| dir.ends_with("Contents/MacOS"))
        .and_then(Path::parent)
        .map(|contents| contents.join("Resources/audio"));
    bundle
        .into_iter()
        .chain([manifest_dir.join("assets/audio")])
        .collect()
}

/// True for data that starts like an Ogg or WAV file. The decoder panics on other formats.
fn looks_like_sound(bytes: &[u8]) -> bool {
    bytes.starts_with(b"OggS")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE".as_slice()))
}

async fn read_sound(root: &Path, file: &str) -> Option<Sound> {
    let path = root.join(file);
    let loaded = match crate::vfs::read_async(&path).await {
        Ok(bytes) if looks_like_sound(&bytes) => load_sound_from_bytes(&bytes)
            .await
            .map_err(|e| e.to_string()),
        Ok(_) => Err("not an Ogg or WAV file".to_owned()),
        Err(e) => Err(e.to_string()),
    };
    loaded
        .map_err(|e| eprintln!("audio: {}: {e}", path.display()))
        .ok()
}

#[derive(Default)]
struct Music {
    /// `None` until first wanted; `Some(None)` means loading failed and is not retried.
    sound: Option<Option<Sound>>,
    /// The volume last given to the playing loop; `None` while it is stopped.
    playing: Option<f32>,
}

/// All sound. Create it after the window exists.
#[derive(Default)]
pub struct Audio {
    root: Option<PathBuf>,
    /// Indexed like [`Sfx::ALL`]; empty until the first update.
    effects: Vec<Option<Sound>>,
    music: [Music; Track::ALL.len()],
    fade: Crossfade,
    volumes: Volumes,
}

impl Audio {
    /// Finds the audio folder. Quick: nothing is decoded until [`Audio::update`].
    pub fn load() -> Audio {
        if cfg!(target_arch = "wasm32") {
            return Audio { root: Some(PathBuf::from("audio")), ..Audio::default() };
        }
        let exe = std::env::current_exe().ok();
        let root = search_paths(exe.as_deref(), Path::new(env!("CARGO_MANIFEST_DIR")))
            .into_iter()
            .find(|dir| dir.is_dir());
        if root.is_none() {
            eprintln!("audio: no audio folder found");
        }
        Audio {
            root,
            ..Audio::default()
        }
    }

    /// Plays `sfx` now. Before the first [`Audio::update`] nothing is loaded; use [`cue`].
    pub fn play_sfx(&self, sfx: Sfx) {
        let volume = self.volumes.heard(self.volumes.sfx);
        if volume <= 0.0 {
            return;
        }
        if let Some(Some(sound)) = self.effects.get(sfx as usize) {
            play_sound(
                sound,
                PlaySoundParams {
                    looped: false,
                    volume,
                },
            );
        }
    }

    /// Crossfades to `track`. Cheap to call every frame with the same track.
    pub fn set_music(&mut self, track: Track) {
        self.fade.target = Some(track);
    }

    /// The track asked for, if any.
    pub fn music(&self) -> Option<Track> {
        self.fade.target
    }

    /// Fades the music out.
    pub fn stop_music(&mut self) {
        self.fade.target = None;
    }

    /// Call once a frame with the frame time. A track's first use decodes it, which holds
    /// that one frame for a moment.
    pub async fn update(&mut self, seconds: f32) {
        let Some(root) = self.root.clone() else {
            take_cues();
            return;
        };
        if self.effects.is_empty() {
            for sfx in Sfx::ALL {
                self.effects.push(read_sound(&root, sfx.file()).await);
            }
        }
        for sfx in take_cues() {
            self.play_sfx(sfx);
        }
        self.fade.step(seconds);
        let volume = self.volumes.heard(self.volumes.music);
        for track in Track::ALL {
            let slot = &mut self.music[track.index()];
            if !self.fade.sounding(track) {
                if slot.playing.take().is_some() {
                    if let Some(Some(sound)) = &slot.sound {
                        stop_sound(sound);
                    }
                }
                continue;
            }
            if slot.sound.is_none() {
                slot.sound = Some(read_sound(&root, track.file()).await);
            }
            let Some(Some(sound)) = &slot.sound else {
                continue;
            };
            let wanted = volume * self.fade.gain(track);
            match slot.playing {
                None => play_sound(
                    sound,
                    PlaySoundParams {
                        looped: true,
                        volume: wanted,
                    },
                ),
                Some(last) if last != wanted => set_sound_volume(sound, wanted),
                Some(_) => {}
            }
            slot.playing = Some(wanted);
        }
    }

    /// Volume of everything, 0 to 1.
    pub fn master_volume(&self) -> f32 {
        self.volumes.master
    }

    /// Volume of the music, 0 to 1.
    pub fn music_volume(&self) -> f32 {
        self.volumes.music
    }

    /// Volume of the effects, 0 to 1.
    pub fn sfx_volume(&self) -> f32 {
        self.volumes.sfx
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        self.volumes.master = unit_range(volume);
    }

    pub fn set_music_volume(&mut self, volume: f32) {
        self.volumes.music = unit_range(volume);
    }

    /// Applies to effects started from now on.
    pub fn set_sfx_volume(&mut self, volume: f32) {
        self.volumes.sfx = unit_range(volume);
    }

    pub fn is_muted(&self) -> bool {
        self.volumes.muted
    }

    /// Mutes or unmutes everything and returns whether sound is now muted. Music keeps its
    /// place while muted. An effect already playing finishes.
    pub fn toggle_mute(&mut self) -> bool {
        self.set_muted(!self.volumes.muted);
        self.volumes.muted
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.volumes.muted = muted;
        MUTED.with(|m| m.set(muted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio")
    }

    #[test]
    fn every_effect_and_track_has_a_sound_file() {
        let files = Sfx::ALL
            .map(Sfx::file)
            .into_iter()
            .chain(Track::ALL.map(Track::file));
        for file in files {
            let bytes = std::fs::read(assets().join(file)).unwrap();
            assert!(looks_like_sound(&bytes), "{file}");
        }
    }

    #[test]
    fn each_faction_has_its_own_adventure_track() {
        let tracks = ["emberkin", "tidewardens", "thornfolk"].map(Track::adventure_for);
        assert_eq!(tracks[0], Track::AdventureEmberkin);
        assert_eq!(tracks[1], Track::AdventureTidewardens);
        assert_eq!(tracks[2], Track::AdventureThornfolk);
        assert_eq!(Track::adventure_for("no-such-faction"), Track::Meadow);
    }

    #[test]
    fn the_lists_are_in_declaration_order() {
        // Loaded effects and fade gains are indexed by the enum value.
        for (i, sfx) in Sfx::ALL.into_iter().enumerate() {
            assert_eq!(sfx as usize, i);
        }
        for (i, track) in Track::ALL.into_iter().enumerate() {
            assert_eq!(track.index(), i);
        }
    }

    #[test]
    fn only_ogg_and_wav_headers_pass() {
        assert!(looks_like_sound(b"OggS\0\x02"));
        assert!(looks_like_sound(b"RIFF\x24\0\0\0WAVEfmt "));
        assert!(!looks_like_sound(b"RIFF\x24\0\0\0AVI LIST"));
        assert!(!looks_like_sound(b"RIFF"));
        assert!(!looks_like_sound(b"ID3\x03"));
        assert!(!looks_like_sound(b""));
    }

    #[test]
    fn bundle_resources_are_searched_before_the_source_tree() {
        let exe = Path::new("/A/Realmforge.app/Contents/MacOS/Realmforge");
        assert_eq!(
            search_paths(Some(exe), Path::new("/src/crates/app")),
            vec![
                PathBuf::from("/A/Realmforge.app/Contents/Resources/audio"),
                PathBuf::from("/src/crates/app/assets/audio"),
            ]
        );
        assert_eq!(
            search_paths(None, Path::new("/src/crates/app")),
            vec![PathBuf::from("/src/crates/app/assets/audio")]
        );
    }

    /// Runs the fade for `seconds` in frames of 1/60 s.
    fn run(fade: &mut Crossfade, seconds: f32) {
        for _ in 0..(seconds * 60.0).round() as u32 {
            fade.step(1.0 / 60.0);
        }
    }

    #[test]
    fn a_new_track_fades_in_as_the_old_one_fades_out() {
        let mut fade = Crossfade {
            target: Some(Track::Menu),
            ..Crossfade::default()
        };
        assert!(fade.sounding(Track::Menu), "starts before it is audible");
        run(&mut fade, 2.0);
        assert_eq!(fade.gain(Track::Menu), 1.0);

        fade.target = Some(Track::Battle);
        run(&mut fade, FADE_SECONDS / 2.0);
        let (old, new) = (fade.gain(Track::Menu), fade.gain(Track::Battle));
        assert!((old - 0.5).abs() < 0.02 && (new - 0.5).abs() < 0.02);
        assert!(old + new <= 1.001);

        run(&mut fade, FADE_SECONDS);
        assert!(!fade.sounding(Track::Menu));
        assert_eq!(fade.gain(Track::Battle), 1.0);
    }

    #[test]
    fn turning_back_midway_carries_on_from_the_current_level() {
        let mut fade = Crossfade {
            target: Some(Track::Adventure),
            ..Crossfade::default()
        };
        run(&mut fade, 2.0);
        fade.target = Some(Track::Battle);
        run(&mut fade, FADE_SECONDS / 3.0);
        let before = fade.gain(Track::Adventure);
        fade.target = Some(Track::Adventure);
        fade.step(1.0 / 60.0);
        assert!(fade.gain(Track::Adventure) > before);
    }

    #[test]
    fn stopping_fades_everything_out_and_a_stall_cannot_skip_the_fade() {
        let mut fade = Crossfade {
            target: Some(Track::Menu),
            ..Crossfade::default()
        };
        run(&mut fade, 2.0);
        fade.target = None;
        fade.step(30.0);
        assert!(fade.gain(Track::Menu) > 0.9);
        run(&mut fade, 2.0);
        assert!(Track::ALL.into_iter().all(|t| !fade.sounding(t)));
    }

    #[test]
    fn volumes_multiply_clamp_and_mute() {
        let mut audio = Audio::default();
        audio.set_master_volume(0.5);
        audio.set_music_volume(7.0);
        audio.set_sfx_volume(f32::NAN);
        assert_eq!(audio.music_volume(), 1.0);
        assert_eq!(audio.sfx_volume(), 0.0);
        assert_eq!(audio.volumes.heard(audio.music_volume()), 0.5);
        assert!(audio.toggle_mute());
        assert_eq!(audio.volumes.heard(audio.music_volume()), 0.0);
        assert!(!audio.toggle_mute());
        assert_eq!(audio.volumes.heard(audio.music_volume()), 0.5);
    }

    #[test]
    fn repeated_cues_play_once_in_the_order_asked() {
        take_cues();
        cue(Sfx::Melee);
        cue(Sfx::Death);
        cue(Sfx::Melee);
        assert_eq!(take_cues(), [Sfx::Melee, Sfx::Death]);
        assert!(take_cues().is_empty());
    }
}
