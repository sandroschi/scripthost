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
    lua.globals().set(
        "run",
        lua.create_function(
            |lua, (exe, args, cwd): (String, Option<Vec<String>>, Option<String>)| {
                let mut cmd = Command::new(&exe);
                cmd.args(args.unwrap_or_default());
                if let Some(dir) = cwd {
                    cmd.current_dir(dir);
                }
                let out = cmd.output().map_err(mlua::Error::external)?;

                let t = lua.create_table()?;
                t.set("code", out.status.code())?;
                t.set("success", out.status.success())?;
                t.set("stdout", String::from_utf8_lossy(&out.stdout).into_owned())?;
                t.set("stderr", String::from_utf8_lossy(&out.stderr).into_owned())?;
                Ok(t)
            },
        )?,
    )?;

    Ok(())
}