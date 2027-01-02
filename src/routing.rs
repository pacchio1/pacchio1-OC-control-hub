//! Gestione nativa dei profili incorporati e del blocco JSONC di OpenCode.
use super::{SLOTS, TIERS, files};
use jsonc_parser::{ParseOptions, ast::Value, common::Ranged, parse_to_ast};
use std::{
    fs,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const WORKER: &str = concat!(include_str!("../routing/worker.inc.jsonc"), "\n");

macro_rules! profile {
    ($tier:literal) => {
        profile!($tier, "coding", "coding-fast", "coding-hard", "search", "review", "review-final")
    };
    ($tier:literal, $($slot:literal),+) => {
        ($tier, [$(($slot, include_str!(concat!("../routing/", $tier, "/", $slot)))),+])
    };
}

const PROFILES: [(&str, [(&str, &str); SLOTS.len()]); TIERS.len()] = [
    profile!("opencode"),
    profile!("openrouter"),
    profile!("free"),
];

pub enum Change {
    Worker(bool),
    Tier(&'static str),
    Model {
        tier: &'static str,
        slot: &'static str,
        model: String,
    },
}

fn lock(dir: &Path) -> Result<fs::File> {
    let root = dir.parent().ok_or("Percorso di routing non valido")?;
    fs::create_dir_all(root)?;
    // Su Unix lo stesso lock di oc-tier protegge anche i cambi dal tray.
    #[cfg(unix)]
    let file = fs::File::open(root)?;
    #[cfg(windows)]
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(".oc-router.lock"))?;
    file.try_lock()
        .map_err(|_| "Configurazione occupata. Riprova tra poco.")?;
    Ok(file)
}

pub fn linked(dir: &Path) -> bool {
    dir.is_symlink() || dir.with_file_name("opencode.jsonc").is_symlink()
}

fn local_only(dir: &Path) -> Result<()> {
    if linked(dir) {
        return Err("Configurazione collegata. Crea copie locali per gestire il routing.".into());
    }
    for (tier, _) in TIERS {
        let path = dir.join(tier);
        if path.is_symlink() || SLOTS.iter().any(|slot| path.join(slot).is_symlink()) {
            return Err(format!("Profilo {tier} collegato. Usa file locali per gli slot.").into());
        }
    }
    Ok(())
}

pub fn prepare(dir: &Path, migrate: bool) -> std::result::Result<(), String> {
    prepare_inner(dir, migrate).map_err(|e| e.to_string())
}

fn prepare_inner(dir: &Path, migrate: bool) -> Result<()> {
    let _lock = lock(dir)?;
    let config = dir.with_file_name("opencode.jsonc");
    if migrate && linked(dir) {
        // Leggere e verificare prima di scollegare qualsiasi percorso.
        let original = fs::read_to_string(&config).or_else(|e| {
            if !config.is_symlink() && e.kind() == std::io::ErrorKind::NotFound {
                Ok("{\n}\n".to_string())
            } else {
                Err(e)
            }
        })?;
        if dir.is_symlink() {
            if !dir.is_dir() {
                return Err("Collegamento alla cartella routing interrotto.".into());
            }
            let stage = tempfile::tempdir_in(dir.parent().unwrap())?;
            let copy = stage.path().join("routing");
            fs::create_dir(&copy)?;
            for (tier, slots) in PROFILES {
                fs::create_dir(copy.join(tier))?;
                for (slot, default) in slots {
                    let source = dir.join(tier).join(slot);
                    let dest = copy.join(tier).join(slot);
                    if source.try_exists()? || source.is_symlink() {
                        files::create(&dest, &fs::read_to_string(source)?)?;
                    } else {
                        files::create(&dest, default)?;
                    }
                }
            }
            let tier = if dir.join("active").symlink_metadata().is_ok() {
                active(dir)?
            } else {
                "opencode"
            };
            create_active(&copy, tier)?;
            let previous = stage.path().join("previous");
            fs::rename(dir, &previous)?;
            if let Err(e) = fs::rename(&copy, dir) {
                fs::rename(previous, dir)?;
                return Err(e.into());
            }
        }
        if config.is_symlink() {
            files::replace(&config, &original)?;
        }
    }
    local_only(dir)?;
    files::create(&config, "{\n}\n")?;
    for (tier, slots) in PROFILES {
        let profile = dir.join(tier);
        fs::create_dir_all(&profile)?;
        for (slot, value) in slots {
            files::create(&profile.join(slot), value)?;
        }
    }
    let marker = dir.join("active");
    if !marker.is_symlink() && !marker.try_exists()? {
        create_active(dir, "opencode")?;
    }
    active(dir)?;
    Ok(())
}

fn create_active(dir: &Path, tier: &str) -> Result<()> {
    #[cfg(unix)]
    std::os::unix::fs::symlink(tier, dir.join("active"))?;
    #[cfg(windows)]
    files::create(&dir.join("active"), tier)?;
    Ok(())
}

pub fn active(dir: &Path) -> Result<&'static str> {
    let marker = dir.join("active");
    let target = if marker.is_symlink() {
        fs::read_link(marker)?
    } else {
        PathBuf::from(fs::read_to_string(marker)?.trim())
    };
    TIERS
        .iter()
        .find(|(tier, _)| target == Path::new(tier))
        .map(|(tier, _)| *tier)
        .ok_or_else(|| "Profilo attivo non valido.".into())
}

pub fn validate(model: &str) -> Result<()> {
    if !model.split_once('/').is_some_and(|(provider, name)| {
        !provider.starts_with('-')
            && !provider.is_empty()
            && !name.is_empty()
            && provider
                .chars()
                .all(|c| c.is_alphanumeric() || "._-".contains(c))
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || "._:~+/@-".contains(c))
    }) {
        return Err("Modello non valido".into());
    }
    Ok(())
}

// Il frammento di Linux resta compatibile con oc-tier. Con un normale file
// active (Windows) OpenCode legge direttamente gli slot del profilo scelto.
fn block(link: bool, tier: &str) -> String {
    let worker = WORKER.replace("\r\n", "\n");
    if link {
        worker
    } else {
        worker
            .replace("routing/active/", &format!("routing/{tier}/"))
            .replace(" (symlink)", "")
    }
}

fn without_worker(text: &str) -> Result<Option<String>> {
    if !text.contains("routing/") {
        return Ok(None);
    }
    let mut base = text.to_string();
    for suffix in ["active", "opencode", "openrouter", "free"] {
        let fragment = block(suffix == "active", suffix);
        for content in [fragment.clone(), fragment.replace('\n', "\r\n")] {
            if base.contains(&content) {
                base = base.replacen(&content, "", 1);
                break;
            }
        }
        if base != text {
            break;
        }
    }
    if base.contains("{file:routing/") || base.contains("routing/active/") {
        return Err("Routing personalizzato in opencode.jsonc. Modifica annullata.".into());
    }
    Ok((base != text).then_some(base))
}

fn with_worker(base: &str, link: bool, tier: &str) -> Result<String> {
    let options = ParseOptions {
        allow_loose_object_property_names: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
        allow_bare_decimal_point_numbers: false,
        allow_non_finite_numbers: false,
        allow_extended_string_escapes: false,
        ..Default::default()
    };
    let parsed = parse_to_ast(base, &Default::default(), &options)
        .map_err(|_| "Configurazione opencode.jsonc non valida.")?;
    let Some(Value::Object(root)) = parsed.value else {
        return Err("Configurazione opencode.jsonc non valida.".into());
    };
    if ["model", "agents", "providers"]
        .iter()
        .any(|k| root.get(k).is_some())
    {
        return Err("Conflitto con model, agents o providers in opencode.jsonc.".into());
    }
    let mut start = root.range.start + 1;
    if base[start..].starts_with("\r\n") {
        start += 2;
    } else if base[start..].starts_with('\n') {
        start += 1;
    }
    // Mantiene l'ordine della configurazione dei DotFiles.
    if let Some(mcp) = root.get("mcp")
        && let Some(nl) = base[..mcp.start()].rfind('\n')
        && base[nl + 1..mcp.start()].trim().is_empty()
    {
        start = nl + 1;
    }
    let mut text = base.to_owned();
    text.insert_str(start, &block(link, tier));
    parse_to_ast(&text, &Default::default(), &options)
        .map_err(|_| "Blocco di routing non valido.")?;
    Ok(text)
}

pub fn worker_enabled(dir: &Path) -> std::result::Result<bool, String> {
    let path = dir.with_file_name("opencode.jsonc");
    let text = fs::read_to_string(&path).map_err(|e| format!("{} · {e}", path.display()))?;
    without_worker(&text)
        .map(|base| base.is_some())
        .map_err(|e| e.to_string())
}

struct Edit {
    path: PathBuf,
    old: String,
    new: String,
    link: bool,
}

impl Edit {
    fn file(path: PathBuf, old: String, new: String) -> Self {
        Self {
            path,
            old,
            new,
            link: false,
        }
    }

    fn write(&self, value: &str) -> Result<()> {
        #[cfg(unix)]
        if self.link {
            let stage = tempfile::tempdir_in(self.path.parent().unwrap())?;
            let next = stage.path().join("active");
            std::os::unix::fs::symlink(value, &next)?;
            fs::rename(next, &self.path)?;
            return Ok(());
        }
        if self.link {
            return Err("Usa un file active locale per la selezione del profilo.".into());
        }
        files::replace(&self.path, value)?;
        Ok(())
    }
}

fn changes(dir: &Path, change: Change) -> Result<Vec<Edit>> {
    local_only(dir)?;
    let path = dir.with_file_name("opencode.jsonc");
    let text = fs::read_to_string(&path)?;
    let base = without_worker(&text)?;
    if matches!(change, Change::Worker(false)) {
        return Ok(match base {
            Some(original) => vec![Edit::file(path, text, original)],
            None => Vec::new(),
        });
    }
    if base.is_none() && !matches!(change, Change::Worker(true)) {
        return Err("Worker OFF. Riattiva il routing per cambiare modello.".into());
    }
    let marker = dir.join("active");
    let link = marker.is_symlink();
    let current = active(dir)?;
    let target = match change {
        Change::Tier(name) if TIERS.iter().any(|(t, _)| *t == name) => name,
        Change::Tier(_) => return Err("Profilo non valido.".into()),
        Change::Model { tier, slot, .. } if tier != current || !SLOTS.contains(&slot) => {
            return Err("Profilo cambiato o slot non valido.".into());
        }
        _ => current,
    };
    for name in SLOTS {
        if let Change::Model {
            slot, ref model, ..
        } = change
            && slot == *name
        {
            validate(model)?;
        } else {
            validate(fs::read_to_string(dir.join(target).join(name))?.trim())?;
        }
    }
    let mut edits = Vec::new();
    match change {
        Change::Worker(_) if base.is_none() => {
            let enabled = with_worker(&text, link, current)?;
            edits.push(Edit::file(path, text, enabled));
        }
        Change::Tier(_) if target != current => {
            if !link {
                let enabled = with_worker(&base.unwrap(), false, target)?;
                edits.push(Edit::file(path, text, enabled));
            }
            edits.push(Edit {
                path: marker,
                old: current.into(),
                new: target.into(),
                link,
            });
        }
        Change::Model { slot, model, .. } => {
            let file = dir.join(current).join(slot);
            let old = fs::read_to_string(&file)?;
            if old.trim() != model {
                edits.push(Edit::file(file, old, format!("{model}\n")));
            }
        }
        _ => {}
    }
    Ok(edits)
}

pub fn apply(
    dir: &Path,
    change: Change,
    reload: impl FnOnce() -> std::result::Result<(), String>,
) -> std::result::Result<(), String> {
    let _lock = lock(dir).map_err(|e| e.to_string())?;
    let edits = changes(dir, change).map_err(|e| e.to_string())?;
    if edits.is_empty() {
        return Ok(());
    }
    let mut count = 0;
    let result = (|| {
        for edit in &edits {
            edit.write(&edit.new).map_err(|e| e.to_string())?;
            count += 1;
        }
        reload()
    })();
    if let Err(error) = result {
        let mut failed = Vec::new();
        for edit in edits[..count].iter().rev() {
            if edit.write(&edit.old).is_err() {
                failed.push(edit.path.display().to_string());
            }
        }
        return if failed.is_empty() {
            Err(format!("{error} · Modifica annullata."))
        } else {
            Err(format!(
                "{error} · Ripristino incompleto per {}",
                failed.join(", ")
            ))
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    const BASE: &str =
        "// { personale è }\r\n{\r\n  \"theme\": \"dark\",\r\n  \"mcp\": {},\r\n}\r\n";

    fn run(dir: &Path, change: Change) {
        apply(dir, change, || Ok(())).unwrap();
    }

    fn set(tier: &'static str, slot: &'static str, model: &str) -> Change {
        Change::Model {
            tier,
            slot,
            model: model.to_string(),
        }
    }

    #[test]
    fn first_start_and_round_trip() {
        let home = tempdir().unwrap();
        let dir = home.path().join("opencode/routing");
        prepare(&dir, false).unwrap();
        assert_eq!(worker_enabled(&dir), Ok(false));
        assert_eq!(active(&dir).unwrap(), "opencode");
        for (tier, _) in TIERS {
            for slot in SLOTS {
                let model = fs::read_to_string(dir.join(tier).join(slot)).unwrap();
                validate(model.trim()).unwrap();
            }
        }
        let config = dir.with_file_name("opencode.jsonc");
        fs::write(&config, BASE).unwrap();
        assert!(apply(&dir, Change::Tier("free"), || panic!()).is_err());
        run(&dir, Change::Worker(true));
        assert_eq!(worker_enabled(&dir), Ok(true));
        for (tier, _) in TIERS {
            run(&dir, Change::Tier(tier));
            assert_eq!(active(&dir).unwrap(), *tier);
            let worker = fs::read_to_string(&config).unwrap();
            let target = if cfg!(windows) { tier } else { &"active" };
            for slot in SLOTS {
                assert!(worker.contains(&format!("{{file:routing/{target}/{slot}}}")));
            }
        }
        run(&dir, set("free", "search", "demo/test:free"));
        run(&dir, Change::Worker(false));
        assert_eq!(fs::read_to_string(config).unwrap(), BASE);
        fs::remove_file(dir.join("opencode/review")).unwrap();
        prepare(&dir, false).unwrap();
        assert!(dir.join("opencode/review").is_file());
        assert_eq!(active(&dir).unwrap(), "free");
        assert_eq!(
            fs::read_to_string(dir.join("free/search")).unwrap(),
            "demo/test:free\n"
        );
    }

    #[test]
    fn regular_marker_without_symlink_privileges() {
        let home = tempdir().unwrap();
        let dir = home.path().join("routing");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("active"), "opencode").unwrap();
        prepare(&dir, false).unwrap();
        run(&dir, Change::Worker(true));
        run(&dir, Change::Tier("openrouter"));
        let config = dir.with_file_name("opencode.jsonc");
        let text = fs::read_to_string(&config).unwrap();
        assert!(text.contains("{file:routing/openrouter/coding}"));
        assert!(!text.contains("routing/active"));
        assert!(apply(&dir, Change::Tier("free"), || Err("reload".into())).is_err());
        assert_eq!(fs::read_to_string(&config).unwrap(), text);
        assert_eq!(active(&dir).unwrap(), "openrouter");
        run(&dir, Change::Worker(false));
        assert_eq!(fs::read_to_string(&config).unwrap(), "{\n}\n");
        run(&dir, Change::Worker(true));
        assert_eq!(fs::read_to_string(config).unwrap(), text);
    }

    #[test]
    fn reload_failure_and_bad_inputs_preserve_files() {
        let home = tempdir().unwrap();
        let dir = home.path().join("routing");
        prepare(&dir, false).unwrap();
        let config = dir.with_file_name("opencode.jsonc");
        let slot = dir.join("opencode/coding");
        let old_model = fs::read(&slot).unwrap();
        let fail = || Err("Ricarica fallita".into());
        assert!(apply(&dir, Change::Worker(true), fail).is_err());
        assert_eq!(worker_enabled(&dir), Ok(false));
        run(&dir, Change::Worker(true));
        let enabled = fs::read(&config).unwrap();
        for change in [
            Change::Worker(false),
            Change::Tier("free"),
            set("opencode", "coding", "demo/other"),
        ] {
            assert!(apply(&dir, change, fail).is_err());
            assert_eq!(fs::read(&config).unwrap(), enabled);
            assert_eq!(active(&dir).unwrap(), "opencode");
            assert_eq!(fs::read(&slot).unwrap(), old_model);
        }
        for change in [
            set("free", "coding", "demo/other"),
            set("opencode", "../config", "demo/other"),
            set("opencode", "coding", "-bad"),
            Change::Tier("../outside"),
        ] {
            assert!(apply(&dir, change, || panic!()).is_err());
        }
        fs::remove_file(dir.join("active")).unwrap();
        run(&dir, Change::Worker(false));
        assert_eq!(worker_enabled(&dir), Ok(false));
    }

    #[test]
    fn conflicts_and_custom_blocks_are_preserved() {
        let home = tempdir().unwrap();
        let dir = home.path().join("routing");
        prepare(&dir, false).unwrap();
        let config = dir.with_file_name("opencode.jsonc");
        for text in [
            r#"{"agents":{"my-agent":{}}}"#,
            r#"{"model":"demo/test"}"#,
            r#"{"providers":{}}"#,
            r#"{"a":1 "b":2}"#,
            "[]",
            "{",
            r#"{"x":"{file:routing/active/custom}"}"#,
        ] {
            fs::write(&config, text).unwrap();
            assert!(apply(&dir, Change::Worker(true), || panic!()).is_err());
            assert_eq!(fs::read_to_string(&config).unwrap(), text);
        }
    }

    #[cfg(unix)]
    #[test]
    fn migration_requires_click_and_keeps_dotfiles_untouched() {
        use std::os::unix::fs::symlink;
        let home = tempdir().unwrap();
        let dir = home.path().join("routing");
        let legacy = home.path().join("DotFiles");
        let config = dir.with_file_name("opencode.jsonc");
        fs::create_dir_all(legacy.join("routing/free")).unwrap();
        fs::write(legacy.join("routing/free/search"), "test/custom\n").unwrap();
        symlink("free", legacy.join("routing/active")).unwrap();
        fs::write(legacy.join("opencode.jsonc"), BASE).unwrap();
        symlink(legacy.join("routing"), &dir).unwrap();
        symlink(legacy.join("opencode.jsonc"), &config).unwrap();
        assert!(prepare(&dir, false).is_err());
        assert!(linked(&dir));
        assert!(!legacy.join("routing/opencode").exists());
        prepare(&dir, true).unwrap();
        assert!(!linked(&dir));
        assert_eq!(active(&dir).unwrap(), "free");
        assert_eq!(
            fs::read_to_string(dir.join("active/search")).unwrap(),
            "test/custom\n"
        );
        run(&dir, Change::Worker(true));
        run(&dir, set("free", "search", "test/new"));
        assert_eq!(
            fs::read_to_string(legacy.join("opencode.jsonc")).unwrap(),
            BASE
        );
        assert_eq!(
            fs::read_to_string(legacy.join("routing/free/search")).unwrap(),
            "test/custom\n"
        );
    }
}
