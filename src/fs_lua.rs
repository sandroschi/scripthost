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

pub fn register(lua: &Lua) -> Result<()> {
    let fs: Table = lua.create_table()?;

    fs.set(
        "ensure_dir",
        lua.create_function(|_, path: String| {
            fs::create_dir_all(&path).map_err(mlua::Error::external)?;
            Ok(true)
        })?,
    )?;

    fs.set(
        "copy_dir",
        lua.create_function(|_, (src, dst): (String, String)| {
            copy_dir_all(Path::new(&src), Path::new(&dst)).map_err(mlua::Error::external)?;
            Ok(true)
        })?,
    )?;

    fs.set(
        "move_dir",
        lua.create_function(|_, (src, dst): (String, String)| {
            move_dir(Path::new(&src), Path::new(&dst)).map_err(mlua::Error::external)?;
            Ok(true)
        })?,
    )?;

    fs.set(
        "list_dirs",
        lua.create_function(|lua, path: String| {
            let mut entries = Vec::new();
            for entry in fs::read_dir(&path).map_err(mlua::Error::external)? {
                let entry = entry.map_err(mlua::Error::external)?;
                if entry.file_type().map_err(mlua::Error::external)?.is_dir() {
                    entries.push((
                        entry.file_name().to_string_lossy().into_owned(),
                        entry.path().to_string_lossy().into_owned(),
                    ));
                }
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));

            let result = lua.create_table()?;
            for (i, (name, full_path)) in entries.into_iter().enumerate() {
                let t = lua.create_table()?;
                t.set("name", name)?;
                t.set("full_path", full_path)?;
                result.set(i + 1, t)?;
            }
            Ok(result)
        })?,
    )?;

    fs.set(
        "list_files",
        lua.create_function(|lua, path: String| {
            let mut entries = Vec::new();
            for entry in fs::read_dir(&path).map_err(mlua::Error::external)? {
                let entry = entry.map_err(mlua::Error::external)?;
                if entry.file_type().map_err(mlua::Error::external)?.is_file() {
                    entries.push((
                        entry.file_name().to_string_lossy().into_owned(),
                        entry.path().to_string_lossy().into_owned(),
                    ));
                }
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));

            let result = lua.create_table()?;
            for (i, (name, full_path)) in entries.into_iter().enumerate() {
                let t = lua.create_table()?;
                t.set("name", name)?;
                t.set("full_path", full_path)?;
                result.set(i + 1, t)?;
            }
            Ok(result)
        })?,
    )?;

    fs.set(
        "exe_path",
        lua.create_function(|lua, path: String| {
            let mut entries = Vec::new();
            for entry in fs::read_dir(&path).map_err(mlua::Error::external)? {
                let entry = entry.map_err(mlua::Error::external)?;
                if entry.file_type().map_err(mlua::Error::external)?.is_file() {
                    entries.push((
                        entry.file_name().to_string_lossy().into_owned(),
                        entry.path().to_string_lossy().into_owned(),
                    ));
                }
            }
            entries.sort_by(|a, b| a.0.cmp(&b.0));

            let result = lua.create_table()?;
            for (i, (name, full_path)) in entries.into_iter().enumerate() {
                let t = lua.create_table()?;
                t.set("name", name)?;
                t.set("full_path", full_path)?;
                result.set(i + 1, t)?;
            }
            Ok(result)
        })?,
    )?;

    fs.set(
        "exe_dir",
        lua.create_function(|_, ()| {
            let p = std::env::current_exe().map_err(mlua::Error::external)?;
            let dir = p.parent().ok_or_else(|| mlua::Error::external("kein Elternordner"))?;
            Ok(dir.to_string_lossy().into_owned())
        })?,
    )?;

    fs.set(
        "path_join",
        lua.create_function(|_, parts: Variadic<String>| {
            let mut p = PathBuf::new();
            for part in parts.iter() {
                p.push(part);
            }
            Ok(p.to_string_lossy().into_owned())
        })?,
    )?;

    fs.set(
        "copy_file",
        lua.create_function(|_, (src, dst): (String, String)| {
            fs::copy(&src, &dst).map_err(mlua::Error::external)?;
            Ok(true)
        })?,
    )?;

    fs.set(
        "remove_dir",
        lua.create_function(|_, path: String| {
            std::fs::remove_dir_all(&path).map_err(mlua::Error::external)
        })?,
    )?;

    fs.set(
        "remove_file",
        lua.create_function(|_, path: String| {
            std::fs::remove_file(&path).map_err(mlua::Error::external)
        })?,
    )?;

    fs.set(
        "zip",
        lua.create_function(|_, (src, dst): (String, String)| {
            zip_dir(Path::new(&src), Path::new(&dst)).map_err(mlua::Error::external)
        })?,
    )?;

    lua.globals().set("fs", fs)?;

    Ok(())
}

fn copy_dir_all(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?; // überschreibt vorhandene Dateien
        }
    }
    Ok(())
}

fn move_dir(src: &Path, dst: &Path) -> io::Result<()> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    // Schnell: Umbenennen, geht nur auf demselben Laufwerk/Dateisystem
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Fallback: kopieren, dann Quelle löschen
    copy_dir_all(src, dst)?;
    fs::remove_dir_all(src)
}

fn zip_dir(src: &Path, dst: &Path) -> anyhow::Result<()> {
    let mut zip = ZipWriter::new(File::create(dst)?);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for entry in WalkDir::new(src) {
        let entry = entry?;
        let path = entry.path();
        let rel = path.strip_prefix(src)?;
        if rel.as_os_str().is_empty() {
            continue; // Wurzelverzeichnis selbst
        }
        // ZIP erwartet "/" als Trenner, auch unter Windows
        let name = rel.to_string_lossy().replace('\\', "/");

        if entry.file_type().is_dir() {
            zip.add_directory(name, opts)?;
        } else {
            zip.start_file(name, opts)?;
            io::copy(&mut File::open(path)?, &mut zip)?;
        }
    }
    zip.finish()?;
    Ok(())
}
