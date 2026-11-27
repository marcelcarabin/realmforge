//! Save files on disk.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// `save-YYYYMMDD-HHMMSS-dayN`, from seconds since the Unix epoch (UTC).
pub fn save_stem(unix_secs: u64, day: u32) -> String {
    let (year, month, day_of_month) = civil_date(unix_secs / 86_400);
    let secs = unix_secs % 86_400;
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    format!("save-{year:04}{month:02}{day_of_month:02}-{h:02}{m:02}{s:02}-day{day}")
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

/// Every `*.json` file in `dir`, newest first. A missing directory has none.
pub fn list_saves(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut saves: Vec<PathBuf> = entries
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "json"))
        .collect();
    // Timestamped names sort by age.
    saves.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    saves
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
