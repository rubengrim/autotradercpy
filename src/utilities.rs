use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::{cell::RefCell, fs};

use chrono::{DateTime, MappedLocalTime, TimeZone, Utc};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::Value;

pub mod consts {
    use chrono::TimeDelta;

    pub const DAY: TimeDelta = TimeDelta::days(1);
    pub const HOUR: TimeDelta = TimeDelta::hours(1);
    pub const MINUTE: TimeDelta = TimeDelta::minutes(1);
    pub const SECOND: TimeDelta = TimeDelta::seconds(1);
}

pub fn date_time(
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    min: u32,
    sec: u32,
) -> MappedLocalTime<DateTime<Utc>> {
    Utc.with_ymd_and_hms(year, month, day, hour, min, sec)
}

// Copy files from source to destination recursively.
pub fn copy_dir_rec(
    source: impl AsRef<Path>,
    dest: impl AsRef<Path>,
    override_dest: bool,
) -> Result<(), anyhow::Error> {
    if override_dest {
        let _ = fs::remove_dir_all(&dest);
    }
    fs::create_dir_all(&dest)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let filetype = entry.file_type()?;
        if filetype.is_dir() {
            copy_dir_rec(
                entry.path(),
                dest.as_ref().join(entry.file_name()),
                override_dest,
            )?;
        } else {
            fs::copy(entry.path(), dest.as_ref().join(entry.file_name()))?;
        }
    }
    Ok(())
}

pub fn date_time_to_string(date_time: &DateTime<Utc>) -> String {
    format!("{}", date_time.format("%Y_%m_%d-%H_%M_%S"))
}

// Read toml file and deserialize into T
pub fn toml_to_deserializeable<T: DeserializeOwned>(file_path: &str) -> Result<T, anyhow::Error> {
    let f = std::fs::read_to_string(file_path)?;
    let deserialized = toml::from_str::<T>(f.as_str())?;
    Ok(deserialized)
}

// Read toml file and parse into serde_json::Value
pub fn parse_toml(file_path: &str) -> Result<Value, anyhow::Error> {
    let f = std::fs::read_to_string(file_path)?;
    let parsed = f.parse::<Value>()?;
    Ok(parsed)
}

pub fn rc_refcell<T>(t: T) -> Rc<RefCell<T>> {
    Rc::new(RefCell::new(t))
}

pub fn arc_mutex<T>(t: T) -> Arc<Mutex<T>> {
    Arc::new(Mutex::new(t))
}
