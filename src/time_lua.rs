use std::fmt::Write;
use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, SecondsFormat, Utc};
use mlua::{Lua, Result, Table, Variadic};
use std::{fs, io, path::Path};
use std::fs::File;
use std::path::PathBuf;
use std::process::Command;
use walkdir::WalkDir;
use zip::{CompressionMethod, ZipWriter};
use zip::write::SimpleFileOptions;


enum Parsed {
    Zoned(DateTime<FixedOffset>), // Eingabe enthielt einen Offset (%z)
    Naive(NaiveDateTime),
}

fn parse(s: &str, fmt: &str) -> Option<Parsed> {
    if let Ok(d) = DateTime::parse_from_str(s, fmt) {
        return Some(Parsed::Zoned(d));
    }
    if let Ok(d) = NaiveDateTime::parse_from_str(s, fmt) {
        if fmt.contains("%s") {
            return Some(Parsed::Zoned(d.and_utc().fixed_offset()));
        }
        return Some(Parsed::Naive(d));
    }
    NaiveDate::parse_from_str(s, fmt)
        .ok()
        .map(|d| Parsed::Naive(d.and_time(NaiveTime::MIN)))
}

pub fn register(lua: &Lua) -> Result<()> {
    let time: Table = lua.create_table()?;

    // ISO 8601 mit Millisekunden, z. B. "2026-10-26T14:03:12.345Z"
    time.set(
        "utc_now",
        lua.create_function(|_, ()| {
            Ok(Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true))
        })?,
    )?;

    // Unix-Timestamp in Millisekunden
    time.set(
        "utc_unix",
        lua.create_function(|_, ()| Ok(Utc::now().timestamp_micros()))?,
    )?;

    time.set(
        "unix_to_human",
        lua.create_function(|_, us: i64| {
            let dt = chrono::DateTime::from_timestamp_micros(us)
                .ok_or_else(|| mlua::Error::external("Timestamp außerhalb des gültigen Bereichs"))?;
            Ok(dt.to_rfc3339_opts(SecondsFormat::Micros, true))
        })?,
    )?;

    time.set(
        "db_to_unix",
        lua.create_function(|_, s: String| {
            let dt = chrono::NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%d %H:%M:%S%.f")
                .map_err(mlua::Error::external)?;
            Ok(dt.and_utc().timestamp_micros())
        })?,
    )?;

    time.set(
        "unix_to_db",
        lua.create_function(|_, us: i64| {
            let dt = chrono::DateTime::from_timestamp_micros(us)
                .ok_or_else(|| mlua::Error::external("Timestamp außerhalb des gültigen Bereichs"))?;
            // %.6f = 6 Nachkommastellen, z. B. ".345000"
            Ok(dt.format("%Y-%m-%d %H:%M:%S%.6f").to_string())
        })?,
    )?;

    //convert_time("2026-11-11 14:30:00", "%Y-%m-%d %H:%M:%S", "%d.%m.%Y %H:%M")  -- "11.11.2026 14:30"
    //convert_time("1794321000", "%s", "%Y-%m-%dT%H:%M:%S")  -- Unix-Timestamp
    //convert_time("2026-07-01T12:00:00+0000", "%Y-%m-%dT%H:%M:%S%z", "%d.%m.%Y %H:%M", true) -- Sommerzeit in Deutschland: "01.07.2026 14:00"
    //convert_time("1794321000.123456", "%s%.f", "%Y-%m-%d %H:%M:%S%.6f")
    time.set(
        "convert",
        lua.create_function(
            |_, (s, from, to, to_local): (String, String, String, Option<bool>)| {
                let p = parse(&s, &from).ok_or_else(|| {
                    mlua::Error::runtime(format!("'{s}' passt nicht zum Format '{from}'"))
                })?;

                let mut out = String::new();
                let r = match p {
                    Parsed::Zoned(d) if to_local.unwrap_or(false) => {
                        // Offset → Systemzeitzone, danach naive Lokalzeit
                        write!(out, "{}", d.with_timezone(&Local).naive_local().format(&to))
                    }
                    Parsed::Zoned(d) => write!(out, "{}", d.format(&to)),
                    Parsed::Naive(d) => write!(out, "{}", d.format(&to)),
                };
                r.map_err(|_| mlua::Error::runtime(format!("Ausgabeformat '{to}' ungültig")))?;
                Ok(out)
            },
        )?,
    )?;

    lua.globals().set("time", time)?;
    Ok(())
}
