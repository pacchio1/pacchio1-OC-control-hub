//! Comando integrato. Anche il collegamento facoltativo oc-tier usa lo stesso
//! eseguibile e le stesse transizioni dell'interfaccia.
use crate::{
    SLOTS, TIERS, files, opencode,
    routing::{self, Change},
};
use std::{env, fs, path::Path};

const HELP: &str =
    "oc-tier status | on | off | opencode | openrouter | free | set PROFILO SLOT MODELLO";

pub fn requested() -> bool {
    let name = files::env_path("ARGV0")
        .filter(|_| files::env_path("APPIMAGE").is_some())
        .or_else(|| env::args_os().next().map(Into::into));
    name.as_deref()
        .and_then(Path::file_name)
        .is_some_and(|s| s == "oc-tier")
        || env::args_os().nth(1).is_some_and(|s| s == "--oc-tier")
}

fn tier(name: &str) -> Result<&'static str, String> {
    TIERS
        .iter()
        .find(|(t, _)| *t == name)
        .map(|(t, _)| *t)
        .ok_or_else(|| HELP.into())
}

pub fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut args: Vec<_> = args.iter().map(String::as_str).collect();
    if args.first() == Some(&"--oc-tier") {
        args.remove(0);
    }
    let change = match args.as_slice() {
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            return Ok(());
        }
        [] | ["status" | "show"] => None,
        ["on"] => Some(Change::Worker(true)),
        ["off"] => Some(Change::Worker(false)),
        ["set", profile, slot, model] => {
            let slot = SLOTS.iter().copied().find(|s| s == slot).ok_or(HELP)?;
            Some(Change::Model {
                tier: tier(profile)?,
                slot,
                model: (*model).into(),
            })
        }
        [name] => Some(Change::Tier(tier(match *name {
            "credits" => "opencode",
            "or" => "openrouter",
            "complete-free" | "cf" => "free",
            name => name,
        })?)),
        _ => return Err(HELP.into()),
    };
    let dir = files::config().join("opencode/routing");
    routing::prepare(&dir, false)?;
    if let Some(action) = change {
        return routing::apply(&dir, action, opencode::reload);
    }
    let enabled = routing::worker_enabled(&dir)?;
    let active = routing::active(&dir).map_err(|e| e.to_string())?;
    println!("Worker {}", if enabled { "ON" } else { "OFF" });
    println!(
        "tier {}: {active}\n",
        if enabled { "attivo" } else { "salvato" }
    );
    for slot in SLOTS {
        let model = fs::read_to_string(dir.join(active).join(slot)).map_err(|e| e.to_string())?;
        println!("  {slot:16} {}", model.trim());
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn link() -> std::io::Result<()> {
    use std::{io, os::unix::fs::symlink};
    let program = files::env_path("APPIMAGE")
        .map(Ok)
        .unwrap_or_else(env::current_exe)?;
    let dir = files::home().join(".local/bin");
    fs::create_dir_all(&dir)?;
    let dest = dir.join("oc-tier");
    if !dest.is_symlink() {
        if dest.try_exists()? {
            return Err(io::Error::other(
                "oc-tier esiste già. Il file è stato conservato.",
            ));
        }
        return symlink(program, dest);
    }
    let stage = tempfile::tempdir_in(dir)?;
    let new = stage.path().join("oc-tier");
    symlink(program, &new)?;
    fs::rename(new, dest)
}
