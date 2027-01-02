use super::*;
use rune::{SecretInput, SecretString, TextEdit, secret_input, text_input};
use std::fs;

const TEMPLATE: &str = include_str!("../.env.example");
const KEY: &str = "OPENROUTER_API_KEY";
const MODEL: &str = "OPENROUTER_MODEL";

fn portable_path(exe: &Path) -> PathBuf {
    let dir = exe.parent().unwrap_or(Path::new("."));
    // Anche una build locale usa la radice del progetto, senza incorporare il
    // percorso della macchina che ha compilato la release.
    if exe.file_stem().is_some_and(|s| s == "routing-ui")
        && (dir.ends_with("target/debug") || dir.ends_with("target/release"))
        && let Some(root) = dir.parent().and_then(Path::parent)
        && root.join("Cargo.toml").is_file()
    {
        return root.join(".env");
    }
    dir.join(".env")
}

fn initialize(portable: PathBuf, fallback: PathBuf) -> (PathBuf, bool) {
    for path in [&portable, &fallback] {
        if path.is_symlink() || path.try_exists().unwrap_or(true) {
            return (path.to_owned(), false);
        }
    }
    if let Ok(created) = files::create(&portable, TEMPLATE) {
        return (portable, created);
    }
    let created = fs::create_dir_all(fallback.parent().unwrap())
        .and_then(|_| files::create(&fallback, TEMPLATE));
    (fallback, created.unwrap_or(false))
}

fn location() -> (PathBuf, bool) {
    if let Some(path) = files::env_path("OC_ROUTER_ENV") {
        let created = files::create(&path, TEMPLATE).unwrap_or(false);
        return (path, created);
    }
    // APPIMAGE punta al file originale, current_exe al montaggio temporaneo.
    let fallback = files::config().join("oc-router/.env");
    let portable = files::env_path("APPIMAGE")
        .or_else(|| std::env::current_exe().ok())
        .map(|p| portable_path(&p))
        .unwrap_or_else(|| fallback.clone());
    initialize(portable, fallback)
}

fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.trim_start_matches('\u{feff}').trim_start();
    let (name, value) = line
        .strip_prefix("export ")
        .unwrap_or(line)
        .split_once('=')?;
    let value = value.split_once(" #").map_or(value, |(v, _)| v);
    Some((name.trim(), value.trim().trim_matches(['\'', '"'])))
}

fn get<'a>(text: &'a str, key: &str) -> &'a str {
    text.lines()
        .rev()
        .filter_map(entry)
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v)
        .unwrap_or_default()
}

fn update(text: &str, key: &str, value: &str) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut result = String::new();
    let mut found = false;
    for line in text.split_inclusive('\n') {
        if entry(line).is_some_and(|(k, _)| k == key) {
            found = true;
            let (prefix, rest) = line.split_once('=').unwrap();
            result.push_str(prefix);
            result.push('=');
            result.push_str(value);
            if let Some((_, comment)) = rest.split_once(" #") {
                result.push_str(" #");
                result.push_str(comment);
            } else if line.ends_with('\n') {
                result.push_str(if line.ends_with("\r\n") { "\r\n" } else { "\n" });
            }
        } else {
            result.push_str(line);
        }
    }
    if !found {
        if !result.is_empty() && !result.ends_with('\n') {
            result.push_str(newline);
        }
        result.push_str(&format!("{key}={value}{newline}"));
    }
    result
}

pub fn model_id(value: &str) -> Result<&str, String> {
    let id = value
        .strip_prefix("console-openrouter/")
        .or_else(|| value.strip_prefix("openrouter/"))
        .unwrap_or(value);
    if !id.split_once('/').is_some_and(|(provider, name)| {
        !provider.is_empty()
            && !name.is_empty()
            && provider
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:+-".contains(c))
    }) {
        return Err("Modello OpenRouter non valido. Usa il formato autore/modello.".into());
    }
    Ok(id)
}

pub fn valid_key(key: &str) -> bool {
    key.bytes()
        .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
}

pub struct Options {
    pub key: SecretString,
    pub model: String,
}

pub fn read(path: &Path) -> Result<Options, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("Lettura di .env non riuscita · {e}")),
    };
    let mut key = SecretString::new(get(&text, KEY));
    if key.is_empty()
        && let Ok(value) = std::env::var(KEY)
    {
        key = SecretString::new(value.trim());
    }
    Ok(Options {
        key,
        model: get(&text, MODEL).into(),
    })
}

fn save(path: &Path, replacement: Option<&str>, model: &str) -> Result<(), String> {
    if path.is_symlink() {
        return Err("Il file .env è un collegamento. Usa un file locale per salvare.".into());
    }
    let model = if model.is_empty() {
        ""
    } else {
        model_id(model)?
    };
    if replacement.is_some_and(|s| !valid_key(s)) {
        return Err("Chiave API non valida. Incolla solo la chiave, senza spazi.".into());
    }
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => TEMPLATE.into(),
        Err(e) => return Err(format!("Impossibile leggere .env · {e}")),
    };
    let mut text = update(&text, MODEL, model);
    if let Some(value) = replacement {
        text = update(&text, KEY, value);
    }
    files::replace(path, &text).map_err(|e| format!("Impossibile salvare .env · {e}"))
}

pub struct Settings {
    pub path: PathBuf,
    key: SecretInput,
    model: TextEdit,
    #[cfg(target_os = "linux")]
    cli_notice: Option<String>,
    stored: bool,
    remove: bool,
    notice: Option<Result<&'static str, String>>,
}

impl Settings {
    pub fn new(preview: bool) -> Self {
        let (path, created) = if preview {
            ("OC Router/.env".into(), false)
        } else {
            location()
        };
        let mut settings = Self {
            path,
            key: SecretInput::empty(),
            model: TextEdit::new(""),
            #[cfg(target_os = "linux")]
            cli_notice: None,
            stored: false,
            remove: false,
            notice: None,
        };
        if !preview {
            settings.reload();
            if created && settings.notice.is_none() {
                settings.notice = Some(Ok("File .env creato"));
            }
        }
        settings
    }

    pub fn open(&mut self) {
        let created = self.notice == Some(Ok("File .env creato"));
        self.reload();
        if created && self.notice.is_none() {
            self.notice = Some(Ok("File .env creato"));
        }
    }

    pub fn close(&mut self) {
        self.key.clear_and_hide();
        self.remove = false;
        self.notice = None;
    }

    fn reload(&mut self) {
        self.close();
        if snapshot_mode() || cfg!(test) {
            self.model = TextEdit::new("");
            return;
        }
        match fs::read_to_string(&self.path) {
            Ok(text) => {
                self.stored = !get(&text, KEY).is_empty();
                self.model = TextEdit::new(get(&text, MODEL));
            }
            Err(e) => {
                self.stored = false;
                self.model = TextEdit::new("");
                self.notice = Some(Err(format!("Impossibile leggere .env · {e}")));
            }
        }
    }

    fn submit(&mut self) {
        let result = self.key.expose_secret(|key| {
            let model = self.model.text.trim();
            let replacement = if !key.is_empty() {
                Some(key)
            } else if self.remove {
                Some("")
            } else {
                None
            };
            if cfg!(test) || snapshot_mode() {
                return Ok(());
            }
            save(&self.path, replacement, model)
        });
        if let Err(e) = result {
            self.notice = Some(Err(e));
        } else {
            self.reload();
            if self.notice.is_none() {
                self.notice = Some(Ok("Impostazioni salvate"));
            }
        }
    }
}

pub fn action(
    key: &'static str,
    name: &'static str,
    primary: bool,
    press: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .h(34.)
        .px(14.)
        .items_center()
        .radius(6.)
        .fill(rgb(if primary { 0x2764bd } else { 0x374051 }))
        .hover_fill(rgb(0x3c76c8))
        .on_press(press)
        .child(heading(name))
}

// Con alcuni layout Win32 (es. Wine) Rune scambia lettere e cifre per tasti
// multimediali. Recupera il carattere solo se manca la normale mappatura.
fn recover_character(base: Option<char>, mods: rune::Mods, text: &str) -> bool {
    base.is_none()
        && (mods == rune::Mods::NONE || mods == rune::Mods::SHIFT)
        && matches!(text.as_bytes(), [b] if b.is_ascii_graphic())
}

fn field(input: El, insert: fn(&mut Settings, &str)) -> El {
    let input = if cfg!(windows) {
        input.on_physical_input(move |s: &mut State, event, tx| {
            let rune::PhysicalInput::Key {
                pressed: true,
                mods,
                text: Some(text),
                ..
            } = event
            else {
                return false;
            };
            if !recover_character(tx.key_base(), *mods, text) {
                return false;
            }
            insert(&mut s.settings, text);
            s.settings.notice = None;
            true
        })
    } else {
        input
    };
    input
        .w_full()
        .h(36.)
        .px(10.)
        .align_y(rune::Align::Center)
        .color(rgb(TEXT))
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .radius(6.)
        .focus_ring(1., 0., rgb(ACCENT))
        .focus_ring_always()
        .on_input_change(|s: &mut State, _| s.settings.notice = None)
}

pub fn button(active: bool) -> El {
    static ICON: std::sync::LazyLock<Pixels> =
        std::sync::LazyLock::new(|| icon(include_str!("../ICONS/settings.svg"), true));
    row()
        .key("settings")
        .role("button")
        .label("Impostazioni")
        .help("Configura la chiave e il modello OpenRouter")
        .focusable(true)
        .checked(active)
        .gap(7.)
        .h(36.)
        .px(10.)
        .items_center()
        .border(1., rgb(if active { 0x4b6ea8 } else { BORDER }))
        .fill(rgb(if active { SELECTED } else { BG }))
        .hover_fill(rgb(0x36435a))
        .radius(8.)
        .on_press(|s: &mut State, tx: &mut Tx| {
            tx.instant();
            s.navigate(Page::Settings);
        })
        .child(el().size(18., 18.).pixels_fit(&ICON, SurfaceFit::Fit))
        .child(body("Impostazioni"))
}

pub fn page(s: &State) -> El {
    let settings = &s.settings;
    let key_status = if !settings.key.is_empty() {
        "Nuova chiave da salvare"
    } else if settings.remove {
        "Verrà rimossa al salvataggio"
    } else if settings.stored {
        "Chiave salvata"
    } else if !snapshot_mode() && std::env::var(KEY).is_ok_and(|s| !s.trim().is_empty()) {
        "Chiave dall’ambiente"
    } else {
        "Nessuna chiave"
    };
    let mut key_row = row().w_full().gap(10.).items_center().child(
        col().w(0.).grow(1.).child(field(
            secret_input(&settings.key, TextStyle::new(13., 400.))
                .key("api-key")
                .label("Chiave API OpenRouter")
                .placeholder(
                    if settings.stored && !settings.remove {
                        "Incolla una nuova chiave per sostituire quella salvata"
                    } else {
                        "Incolla la chiave API di OpenRouter"
                    },
                    rgb(MUTED),
                )
                .on_secret_edit(|s: &mut State| &mut s.settings.key)
                .on_submit(|s: &mut State, _| s.settings.submit()),
            |s, text| s.key.insert(text),
        )),
    );
    if settings.stored {
        key_row = key_row.child(action(
            "remove-key",
            if settings.remove {
                "Mantieni chiave"
            } else {
                "Rimuovi chiave"
            },
            false,
            |s| {
                s.settings.key.clear_and_hide();
                s.settings.remove = !s.settings.remove;
                s.settings.notice = None;
            },
        ));
    }
    let mut buttons = row()
        .w_full()
        .items_center()
        .gap(10.)
        .child(action("save-settings", "Salva impostazioni", true, |s| {
            s.settings.submit()
        }))
        .child(action("reset-settings", "Annulla", false, |s| {
            s.settings.reload()
        }));
    if let Some(result) = &settings.notice {
        let (message, color) = match result {
            Ok(msg) => (*msg, 0x9be3a6),
            Err(error) => (error.as_str(), 0xff9999),
        };
        buttons = buttons.child(label(message, 12., 500., color).grow(1.).wrap_anywhere());
    }
    let page = col().w_full().gap(12.)
        .child(card(col()).gap(10.)
            .child(label("OpenRouter", 16., 600., TEXT))
            .child(label("Usato da «Analizza con il modello» per inviare gli estratti della sessione. Il riassunto locale funziona senza chiave.", 13., 400., MUTED).w_full().wrap())
            .child(row().w_full().items_center().gap(10.).child(heading("Chiave API"))
                .child(label(key_status, 12., 500., if settings.remove { 0xffcc7a } else { MUTED })))
            .child(key_row)
            .child(heading("Modello per l’analisi · facoltativo"))
            .child(field(text_input(&settings.model, TextStyle::new(13., 400.)).single_line().key("analysis-model")
                .label("Modello OpenRouter").placeholder("Segui lo slot Search", rgb(MUTED))
                .on_edit(|s: &mut State| &mut s.settings.model)
                .on_submit(|s: &mut State, _| s.settings.submit()), |s, text| s.model.insert(text)))
            .child(label("Usa autore/modello, ad esempio nvidia/nemotron-3.5-lightning:free. Lascia vuoto per seguire lo slot Search.", 12., 400., MUTED).w_full().wrap())
            .child(buttons))
        .child(card(col()).gap(6.)
            .child(heading("File di configurazione"))
            .child(label(settings.path.display().to_string(), 13., 400., 0x8ec5ff).w_full().wrap_anywhere())
            .child(label("La chiave viene salvata in chiaro nel file .env. Non condividerlo.", 12., 400., MUTED).w_full().wrap()));
    #[cfg(target_os = "linux")]
    let page = page.child(card(row()).items_center().gap(12.)
        .child(col().w(0.).grow(1.).gap(6.)
            .child(heading("Comando da terminale · facoltativo"))
            .child(label(settings.cli_notice.as_deref().unwrap_or(
                "Crea o aggiorna il collegamento ~/.local/bin/oc-tier a questa app."
            ), 12., 400., MUTED).w_full().wrap_anywhere()))
        .child(action("link-cli", "Collega oc-tier", false, |s| {
            if !snapshot_mode() && !cfg!(test) {
                s.settings.cli_notice = Some(match tier::link() {
                    Ok(()) => "Collegamento creato. Prova oc-tier status dal terminale.".into(),
                    Err(e) => e.to_string(),
                });
            }
        })));
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;
    use tempfile::tempdir;

    #[test]
    fn unmapped_characters_preserve_normal_typing_and_shortcuts() {
        assert!(recover_character(None, Mods::NONE, "b"));
        assert!(recover_character(None, Mods::SHIFT, "B"));
        assert!(!recover_character(Some('b'), Mods::NONE, "b"));
        for mods in [Mods::CTRL, Mods::CMD, Mods::ALT, Mods::LOGO] {
            assert!(!recover_character(None, mods, "v"));
        }
        for value in ["", "\r", "\t", "test"] {
            assert!(!recover_character(None, Mods::NONE, value));
        }
    }

    #[test]
    fn first_start_is_portable_and_private() {
        let home = tempdir().unwrap();
        let image = home.path().join("OC Router.AppImage");
        let path = portable_path(&image);
        let fallback = home.path().join("config/.env");
        assert_eq!(path, home.path().join(".env"));
        assert_eq!(
            initialize(path.clone(), fallback.clone()),
            (path.clone(), true)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);
        save(&path, Some("demo_test-key"), "openrouter/demo/model:free").unwrap();
        assert_eq!(initialize(path.clone(), fallback), (path.clone(), false));
        let current = read(&path).unwrap();
        assert!(current.key.ct_eq_str("demo_test-key"));
        assert_eq!(current.model, "demo/model:free");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
    }

    #[test]
    fn fallback_stays_selected_when_portable_directory_becomes_writable() {
        let home = tempdir().unwrap();
        let path = home.path().join("nonexistent/.env");
        let fallback = home.path().join("config/.env");
        assert_eq!(
            initialize(path.clone(), fallback.clone()),
            (fallback.clone(), true)
        );
        fs::create_dir(path.parent().unwrap()).unwrap();
        assert_eq!(
            initialize(path.clone(), fallback.clone()),
            (fallback, false)
        );
        assert!(!path.exists());
    }

    #[test]
    fn edit_preserves_other_settings_comments_and_key_unless_removed() {
        let home = tempdir().unwrap();
        let path = home.path().join(".env");
        let original = "# altra app\r\nA=B\r\nexport OPENROUTER_API_KEY='dummy' # conserva\r\nOPENROUTER_MODEL=demo/old";
        fs::write(&path, original).unwrap();
        save(&path, None, "console-openrouter/demo/new:free").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            original.replace("old", "new:free")
        );
        assert!(read(&path).unwrap().key.ct_eq_str("dummy"));
        save(&path, Some(""), "").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# altra app\r\nA=B\r\nexport OPENROUTER_API_KEY= # conserva\r\nOPENROUTER_MODEL="
        );
    }

    #[test]
    fn invalid_fields_never_overwrite_existing_file() {
        let home = tempdir().unwrap();
        let path = home.path().join(".env");
        fs::write(&path, TEMPLATE).unwrap();
        for (key, model) in [
            ("bad\nKEY=other", ""),
            ("bad key", ""),
            ("demo", "missing"),
            ("demo", "one/two/three"),
            ("demo", "demo/model\nKEY=other"),
        ] {
            assert!(save(&path, Some(key), model).is_err());
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), TEMPLATE);
    }
}
