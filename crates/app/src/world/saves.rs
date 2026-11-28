//! Save files on disk.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// How many autosaves are kept; older ones are deleted as new ones are written.
pub const AUTOSAVES_KEPT: usize = 3;
const AUTOSAVE_PREFIX: &str = "autosave-";

/// `save-YYYYMMDD-HHMMSS-dayN`, from seconds since the Unix epoch (UTC).
pub fn save_stem(unix_secs: u64, day: u32) -> String {
    format!("save-{}", stamp(unix_secs, day))
}

/// `autosave-YYYYMMDD-HHMMSS-dayN`, like [`save_stem`].
pub fn autosave_stem(unix_secs: u64, day: u32) -> String {
    format!("{AUTOSAVE_PREFIX}{}", stamp(unix_secs, day))
}

fn stamp(unix_secs: u64, day: u32) -> String {
    let (year, month, day_of_month) = civil_date(unix_secs / 86_400);
    let secs = unix_secs % 86_400;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    format!("{year:04}{month:02}{day_of_month:02}-{h:02}{m:02}{s:02}-day{day}")
}

/// Seconds since the Unix epoch, now.
pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn is_autosave(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n.to_string_lossy().starts_with(AUTOSAVE_PREFIX))
}

/// Writes an autosave named `stem` and deletes all but the newest [`AUTOSAVES_KEPT`].
pub fn write_autosave(dir: &Path, stem: &str, json: &str) -> io::Result<PathBuf> {
    let path = write_save(dir, stem, json)?;
    let autosaves: Vec<PathBuf> = list_saves(dir).into_iter().filter(|p| is_autosave(p)).collect();
    // The one just written stays, whatever the clock says of the others.
    let older = autosaves.into_iter().filter(|p| *p != path);
    for stale in older.skip(AUTOSAVES_KEPT - 1) {
        std::fs::remove_file(stale)?;
    }
    Ok(path)
}

/// The save to continue from: the newest, manual or automatic.
pub fn latest_save(dir: &Path) -> Option<PathBuf> {
    list_saves(dir).into_iter().next()
}

/// A save's name as the load list shows it: "Day 12  ·  2024-02-29 13:45", with
/// "Autosave" before it for an autosave. Names of another shape are shown as they are.
pub fn label(path: &Path) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (kind, rest) = match stem.strip_prefix(AUTOSAVE_PREFIX) {
        Some(rest) => ("Autosave  ·  ", rest),
        None => match stem.strip_prefix("save-") {
            Some(rest) => ("", rest),
            None => return stem,
        },
    };
    let mut parts = rest.splitn(4, '-');
    let (Some(date), Some(time), Some(day)) = (parts.next(), parts.next(), parts.next()) else { return stem };
    let Some(day) = day.strip_prefix("day").filter(|d| !d.is_empty() && d.chars().all(|c| c.is_ascii_digit())) else {
        return stem;
    };
    if date.len() != 8 || time.len() != 6 || !date.chars().chain(time.chars()).all(|c| c.is_ascii_digit()) {
        return stem;
    }
    let copy = parts.next().map(|n| format!("  ({n})")).unwrap_or_default();
    format!("{kind}Day {day}  ·  {}-{}-{} {}:{}{copy}", &date[..4], &date[4..6], &date[6..], &time[..2], &time[2..4])
}

/// Writes `json` as `<stem>.json` in `dir`, creating the directory. Never overwrites.
pub fn write_save(dir: &Path, stem: &str, json: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let mut path = dir.join(format!("{stem}.json"));
    let mut copy = 1;
    loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(json.as_bytes())?;
                return Ok(path);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                copy += 1;
                path = dir.join(format!("{stem}-{copy}.json"));
            }
            Err(e) => return Err(e),
        }
    }
}

/// Every save (`*.json` but the settings) in `dir`, newest first by when it was written,
/// then by name. A missing directory has none.
pub fn list_saves(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let settings = crate::settings::file_in(dir);
    let mut saves: Vec<(std::time::SystemTime, PathBuf)> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json") && *p != settings)
        .map(|p| (std::fs::metadata(&p).and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH), p))
        .collect();
    saves.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.file_name().cmp(&a.1.file_name())));
    saves.into_iter().map(|(_, p)| p).collect()
}

/// Gregorian (year, month, day) for a count of days since 1970-01-01.
fn civil_date(days: u64) -> (u64, u64, u64) {
    // Count from 0000-03-01 so that the leap day falls at the end of each year.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + u64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("realmforge-ui-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn stem_is_a_readable_utc_timestamp() {
        assert_eq!(save_stem(0, 1), "save-19700101-000000-day1");
        // 2024-02-29 13:45:07 UTC
        assert_eq!(save_stem(1_709_214_307, 12), "save-20240229-134507-day12");
    }

    #[test]
    fn write_creates_the_directory_and_never_overwrites() {
        let dir = temp_dir("write");
        let a = write_save(&dir, "slot", "a").unwrap();
        let b = write_save(&dir, "slot", "b").unwrap();
        assert_ne!(a, b);
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "a");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "b");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn autosaves_keep_only_the_newest_three() {
        let dir = temp_dir("autosave");
        write_save(&dir, "save-20260101-000000-day1", "manual").unwrap();
        let mut written = Vec::new();
        for day in 1..=5 {
            written.push(write_autosave(&dir, &autosave_stem(1_800_000_000 + u64::from(day), day), "auto").unwrap());
        }
        let left = list_saves(&dir);
        let autos: Vec<_> = left.iter().filter(|p| is_autosave(p)).cloned().collect();
        assert_eq!(autos.len(), AUTOSAVES_KEPT);
        for p in &written[2..] {
            assert!(autos.contains(p), "{} kept", p.display());
        }
        // A manual save is never rotated away.
        assert!(left.iter().any(|p| p.file_name().unwrap() == "save-20260101-000000-day1.json"));
        // The last written is the one to continue from.
        assert_eq!(latest_save(&dir).as_ref(), written.last());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn autosaves_on_the_same_second_still_rotate() {
        let dir = temp_dir("same-second");
        let mut last = None;
        for _ in 0..5 {
            last = Some(write_autosave(&dir, &autosave_stem(1_800_000_000, 4), "auto").unwrap());
        }
        let left = list_saves(&dir);
        assert_eq!(left.len(), AUTOSAVES_KEPT);
        assert!(left.contains(&last.unwrap()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_saves_means_nothing_to_continue() {
        let dir = temp_dir("none");
        assert_eq!(latest_save(&dir), None);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(crate::settings::file_in(&dir), "{}").unwrap();
        assert_eq!(latest_save(&dir), None, "the settings file is not a save");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn labels_read_as_day_and_time() {
        assert_eq!(label(Path::new("/x/save-20240229-134507-day12.json")), "Day 12  ·  2024-02-29 13:45");
        assert_eq!(
            label(Path::new("/x/autosave-20240229-134507-day3-2.json")),
            "Autosave  ·  Day 3  ·  2024-02-29 13:45  (2)"
        );
        assert_eq!(label(Path::new("/x/my-game.json")), "my-game");
    }

    #[test]
    fn list_has_only_json_files_newest_name_first() {
        let dir = temp_dir("list");
        assert!(list_saves(&dir).is_empty());
        write_save(&dir, "save-20260101-000000-day1", "x").unwrap();
        write_save(&dir, "save-20260301-000000-day1", "x").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        let names: Vec<_> = list_saves(&dir)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["save-20260301-000000-day1.json", "save-20260101-000000-day1.json"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
