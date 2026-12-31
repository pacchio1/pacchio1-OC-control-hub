//! OC Router UI (rune) - layout allineato alla preview HTML.
//! Logica routing modellata in Blood in ../clone-batle/hello/main.blood.

#![forbid(unsafe_code)]

use rune::{AppSpec, Cx, El, col, el, row, text};
use rune::{
    Color, Cursor, Curve, Easing, Pixels, ScrollSpec, Shape, SurfaceFit, SvgRasterOptions,
    TextStyle, Tx,
};
use std::path::{Path, PathBuf};

const MOCK_MODELS: [&[&str]; 3] = [
    &[
        "opencode/mimo-v2.6-flash-free",
        "opencode/muse-ember-1.1-free",
        "opencode/deepseek-v4.1-flash-free",
        "opencode/hy4-flash-free",
    ],
    &[
        "console-openrouter/xiaomi/mimo-v2.6-flash",
        "console-openrouter/meta/muse-ember-1.1",
        "console-openrouter/deepseek/deepseek-v4.1-flash-1214",
        "console-openrouter/tencent/hy4.1-flash",
    ],
    &[
        "opencode/subq-savant-1.4-free",
        "console-openrouter/nvidia/nemotron-3.5-lightning:free",
    ],
];
const DEFAULT_SLOT_MODEL_IDX: [[usize; 5]; 3] = [[0, 1, 2, 3, 2], [0, 1, 2, 3, 2], [0, 1, 0, 1, 0]];

const TIERS: &[(&str, &str)] = &[
    ("opencode", "OpenCode"),
    ("openrouter", "OpenRouter"),
    ("free", "complete free"),
];
// DATA contiene anche review-final, mentre SLOTS nel mock ne visualizza quattro.
const SLOTS: &[&str] = &["coding", "coding-fast", "review", "search", "review-final"];
const VISIBLE_SLOTS: usize = 4;

fn snapshot_mode() -> bool {
    std::env::var_os("OC_ROUTER_SNAPSHOT").is_some()
}
const NAV: &[(Page, &str, &str)] = &[
    (
        Page::Sessions,
        "INFO sessioni",
        include_str!("../ICONS/info-octagon.svg"),
    ),
    (
        Page::Router,
        "OC Router",
        include_str!("../ICONS/route-alt-left.svg"),
    ),
    (Page::Skills, "Skill", include_str!("../ICONS/ad-2.svg")),
    (Page::Plugins, "Plugin", include_str!("../ICONS/puzzle.svg")),
    (Page::Agents, "Agents", include_str!("../ICONS/bot-id.svg")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Router,
    Sessions,
    Skills,
    Plugins,
    Agents,
}

#[derive(Clone, Debug)]
struct Catalog {
    title: &'static str,
    on_path: &'static str,
    off_path: &'static str,
    on: Vec<&'static str>,
    off: Vec<&'static str>,
    action: Option<String>,
}

impl Catalog {
    fn new(
        title: &'static str,
        on_path: &'static str,
        off_path: &'static str,
        on: Vec<&'static str>,
    ) -> Self {
        Self {
            title,
            on_path,
            off_path,
            on,
            off: vec![],
            action: None,
        }
    }

    fn toggle(&mut self, name: &str) {
        let (from, to, src, dst) = if self.on.contains(&name) {
            (&mut self.on, &mut self.off, self.on_path, self.off_path)
        } else {
            (&mut self.off, &mut self.on, self.off_path, self.on_path)
        };
        if let Some(index) = from.iter().position(|&item| item == name) {
            to.push(from.remove(index));
            self.action = Some(format!(r#"Azione: mv "{src}/{name}" "{dst}/{name}""#));
        }
    }
}

#[derive(Clone, Debug)]
struct SessionRow {
    live: bool,
    project: &'static str,
    path: &'static str,
    model: &'static str,
    detail: &'static str,
    seen: &'static str,
}

#[derive(Clone, Debug)]
struct State {
    enabled: bool,
    page: Page,
    routing_dir: PathBuf,
    models_by_tier: Vec<Vec<String>>,
    routing_error: Option<String>,
    tier_idx: usize,
    open_slot: Option<usize>,
    slot_model_idx: [[usize; SLOTS.len()]; TIERS.len()],
    selected_session: usize,
    // shortcut: sessioni del mock, sostituire quando sarà disponibile il listener.
    sessions: Vec<SessionRow>,
    skills: Catalog,
    plugins: Catalog,
    agents: Catalog,
}

impl Default for State {
    fn default() -> Self {
        let routing_dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config")
            })
            .join("opencode/routing");
        let snapshots = cfg!(test) || snapshot_mode();
        let (models_by_tier, model_error) = if snapshots {
            (
                MOCK_MODELS
                    .iter()
                    .map(|models| models.iter().map(|model| (*model).to_string()).collect())
                    .collect(),
                None,
            )
        } else {
            discover_model_catalog(&routing_dir)
        };
        let mut state = Self {
            enabled: true,
            page: Page::Sessions,
            routing_dir: routing_dir.clone(),
            models_by_tier,
            routing_error: model_error,
            tier_idx: 0,
            open_slot: None,
            slot_model_idx: if snapshots {
                DEFAULT_SLOT_MODEL_IDX
            } else {
                [[0; SLOTS.len()]; TIERS.len()]
            },
            selected_session: 0,
            // shortcut: elenchi e spostamenti simulati come nella preview, collegarli al gestore di OpenCode quando disponibile.
            skills: Catalog::new(
                "Skills",
                "/home/mark/git/DotFiles/.config/opencode/skills",
                "/home/mark/git/DotFiles/.config/opencode/backup-skill/off",
                vec![
                    "agentic-coding-dogma",
                    "bloodbrowser-docs-scrape",
                    "security-audit-skill",
                    "skill-creator",
                    "ui-visual-check",
                    "vibecode-rescue",
                ],
            ),
            plugins: Catalog::new(
                "Plugin",
                "/home/mark/.config/opencode/plugins",
                "/home/mark/.config/opencode/plugins-off",
                vec!["enforce-edit.ts", "opencode-tray.js"],
            ),
            agents: Catalog::new(
                "Agents",
                "/home/mark/.config/opencode/agents",
                "/home/mark/.config/opencode/agents-off",
                vec![
                    "agentic-coding-dogma.md",
                    "bluefin-linux-pro.md",
                    "harness-auditor.md",
                    "harness-evolver.md",
                    "security-auditor.md",
                    "vibecode-rescue.md",
                    "vibe-phase-reviewer.md",
                ],
            ),
            sessions: vec![
                SessionRow {
                    live: true,
                    project: "oc-router",
                    path: "/home/mark/git/oc-router",
                    model: "opencode/mimo-v2.6-flash-free",
                    detail: "coding",
                    seen: "ora",
                },
                SessionRow {
                    live: true,
                    project: "opencode_tray",
                    path: "/home/mark/git/opencode_tray",
                    model: "opencode/hy4-flash-free",
                    detail: "subagenti",
                    seen: "12s fa",
                },
                SessionRow {
                    live: false,
                    project: "clone-batle/hello",
                    path: "/home/mark/git/clone-batle/hello",
                    model: "opencode/deepseek-v4.1-flash-free",
                    detail: "review",
                    seen: "2h fa",
                },
                SessionRow {
                    live: false,
                    project: "rune",
                    path: "/home/mark/git/rune",
                    model: "opencode/muse-ember-1.1-free",
                    detail: "misti",
                    seen: "ieri",
                },
            ],
        };
        if !cfg!(test) && !snapshot_mode() {
            state.load_routing();
        }
        state
    }
}

fn discover_model_catalog(routing_dir: &Path) -> (Vec<Vec<String>>, Option<String>) {
    let command = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join(".opencode/bin/opencode");
    let result = if command.is_file() {
        std::process::Command::new(command).arg("models").output()
    } else {
        std::process::Command::new("opencode")
            .arg("models")
            .output()
    };
    let (available, error) = match result {
        Ok(output) if output.status.success() => (
            parse_model_list(&String::from_utf8_lossy(&output.stdout)),
            None,
        ),
        Ok(output) => (
            Vec::new(),
            Some(format!(
                "opencode models non disponibile ({}); mostro i modelli già configurati",
                output.status
            )),
        ),
        Err(error) => (
            Vec::new(),
            Some(format!(
                "opencode models non disponibile ({error}); mostro i modelli già configurati"
            )),
        ),
    };

    let catalogs = TIERS
        .iter()
        .map(|(tier, _)| {
            let configured = SLOTS
                .iter()
                .filter_map(|slot| std::fs::read_to_string(routing_dir.join(tier).join(slot)).ok())
                .map(|model| model.trim().to_string())
                .filter(|model| !model.is_empty())
                .collect::<Vec<_>>();
            let providers = configured
                .iter()
                .filter_map(|model| model.split_once('/').map(|(provider, _)| provider))
                .collect::<Vec<_>>();
            let mut catalog = available
                .iter()
                .filter(|model| {
                    let provider = model.split_once('/').map(|(provider, _)| provider);
                    let configured_here = configured.iter().any(|entry| entry == *model);
                    let provider_matches =
                        provider.is_some_and(|provider| providers.contains(&provider));
                    let free = model.ends_with(":free") || model.ends_with("-free");
                    provider_matches && (*tier != "free" || free || configured_here)
                })
                .cloned()
                .collect::<Vec<_>>();
            for model in configured {
                if !catalog.contains(&model) {
                    catalog.push(model);
                }
            }
            catalog
        })
        .collect();
    (catalogs, error)
}

fn parse_model_list(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for line in output.lines() {
        let Some(token) = line.split_whitespace().find(|token| token.contains('/')) else {
            continue;
        };
        let candidate =
            token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && !"._:/@+-".contains(c));
        if candidate.contains('/')
            && candidate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:/@+-".contains(c))
            && !models.iter().any(|model| model == candidate)
        {
            models.push(candidate.to_string());
        }
    }
    models
}

const BG: u32 = 0x1c1c1e;
const TEXT: u32 = 0xf2f2f2;
const MUTED: u32 = 0xb8b8b8;
const ACCENT: u32 = 0x3b82f6;
const PANEL: u32 = 0x252528;
const BORDER: u32 = 0x3a3a3d;
const SELECTED: u32 = 0x2a2f3a;
// In Rune il bordo viene disegnato all'interno del padding.
const INSET: f32 = 20. + 1.;
const CARD_X: f32 = 12. + 1.;
const SLOT_GAP: f32 = 12.;

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle {
            line_height: size * 1.2,
            ..TextStyle::new(size, weight)
        })
        .color(rgb(color))
}
fn body(value: &str) -> El {
    label(value, 13., 400., TEXT)
}
fn heading(value: impl Into<String>) -> El {
    label(value, 13., 600., TEXT)
}
fn note(value: &str) -> El {
    label(value, 12., 400., 0x888888).wrap().w_full()
}
fn section(title: &str) -> El {
    col()
        .w_full()
        .pt(6.)
        .child(heading(title).min_h(17.))
        .child(el().h(8.))
}
fn card(layout: El) -> El {
    layout
        .w_full()
        .px(CARD_X)
        .py(10. + 1.)
        .radius(8.)
        .fill(rgb(PANEL))
        .border(1., rgb(BORDER))
}

fn detail_color(kind: &str) -> (u32, u32) {
    match kind {
        "coding" => (0x1e3a5f, 0x8ec5ff),
        "coding-fast" => (0x3a2a12, 0xffcc7a),
        "review" => (0x2a1f4a, 0xc3a6ff),
        "search" => (0x123a2a, 0x7ee0b0),
        "subagenti" => (0x3a1a2a, 0xff9fc0),
        "misti" => (0x3a3520, 0xf0e08a),
        _ => (0x333333, 0xeeeeee),
    }
}

fn chip(kind: &str) -> El {
    let (bg, fg) = detail_color(kind);
    row()
        .px(10.)
        .py(4.)
        .radius(999.)
        .fill(rgb(bg))
        .child(label(kind, 13., 600., fg))
}

fn pill(live: bool) -> El {
    let (name, bg, fg) = if live {
        ("attiva", 0x1f4d2a, 0x9be3a6)
    } else {
        ("non attiva", BORDER, 0xcfcfcf)
    };
    row()
        .px(8.)
        .py(2.)
        .radius(999.)
        .fill(rgb(bg))
        .child(label(name, 11., 400., fg))
}

fn table_row(cells: [El; 5]) -> El {
    let mut line = row().w_full().items_center().py(8.);
    // Larghezze CSS del contenuto più 10 px per lato.
    for (i, (cell, width)) in cells
        .into_iter()
        .zip([100., 144., 340., 190., 124.])
        .enumerate()
    {
        let column = row().w(width).px(10.).child(cell);
        line = line.child(if i == 1 { column.grow(1.) } else { column });
    }
    col()
        .w_full()
        .child(line)
        .child(el().w_full().h(1.).fill(rgb(BORDER)))
}

fn sessions_page(s: &State) -> El {
    let titles = [
        "Stato",
        "Progetto",
        "Path (sessione)",
        "Cosa sta facendo",
        "Ultimo segnale",
    ];
    let mut list = section("Sessioni OpenCode (attive e non)")
        .child(table_row(titles.map(|t| label(t, 12., 600., MUTED))));
    for (i, sess) in s.sessions.iter().enumerate() {
        let line = table_row([
            pill(sess.live),
            body(sess.project),
            body(sess.path),
            chip(sess.detail),
            body(sess.seen),
        ])
        .key(sess.project)
        .focusable(true)
        .checked(i == s.selected_session)
        .on_press(move |st: &mut State| st.select_session(i));
        list = list.child(if i == s.selected_session {
            line.fill(rgb(SELECTED))
        } else {
            line
        });
    }
    let Some(sess) = s.sessions.get(s.selected_session) else {
        return list.child(body("Nessuna sessione selezionata."));
    };
    let detail = card(col())
        .child(heading(format!(
            "Dettaglio sessione: {} ({})",
            sess.project, sess.path
        )))
        .child(el().h(10.))
        .child(
            row()
                .gap(4.)
                .child(label("Modello attivo:", 16., 400., TEXT))
                .child(label(sess.model, 16., 700., TEXT)),
        )
        .child(el().h(8.))
        .child(
            row()
                .items_center()
                .gap(10.)
                .child(label("Cosa sta facendo:", 16., 400., TEXT))
                .child(chip(sess.detail)),
        );
    list.child(el().h(12.)).child(detail).child(el().h(4.))
        .child(note("Preview: dati mock basati sul modello sessioni di opencode_tray (sessione live = heartbeat recente; altrimenti inattiva). Clicca una sessione per il dettaglio. Fonte logica: /home/mark/git/opencode_tray (core.js/README)."))
}

fn icon(svg: &str, active: bool) -> Pixels {
    let source = svg.replace("currentColor", if active { "#f2f2f2" } else { "#b8b8b8" });
    let (w, h, rgba) = rune::svg_rgba_with_options(source.as_bytes(), &SvgRasterOptions::new(40))
        .expect("SVG della navigazione");
    Pixels::from_rgba(w, h, rgba)
}

fn switch(on: bool) -> El {
    el().size(42., 24.)
        .radius(12.)
        .fill(rgb(if on { ACCENT } else { 0x555555 }))
        .child(
            el().key("knob")
                .size(18., 18.)
                .radius(9.)
                .fill(rgb(0xffffff))
                .frame_motion(Curve::tween(0.15, Easing::EASE))
                .absolute(if on { 21. } else { 3. }, 3.),
        )
}

fn header(s: &State) -> El {
    static ICONS: std::sync::LazyLock<Vec<[Pixels; 2]>> = std::sync::LazyLock::new(|| {
        NAV.iter()
            .map(|(_, _, svg)| [icon(svg, false), icon(svg, true)])
            .collect()
    });
    let mut nav = row().gap(6.).role("tablist");
    let mut title = "";
    for (&(page, name, _), images) in NAV.iter().zip(ICONS.iter()) {
        let active = s.page == page;
        if active {
            title = name;
        }
        let button = el()
            .key(format!("tab-{page:?}"))
            .size(36., 36.)
            .radius(8.)
            .center()
            .label(name)
            .help(name)
            .role("tab")
            .checked(active)
            .focusable(true)
            .border(1., rgb(if active { 0x4b6ea8 } else { BORDER }))
            .on_press(move |st: &mut State, tx: &mut Tx| {
                tx.instant();
                st.navigate(page);
            })
            .child(
                el().size(20., 20.)
                    .pixels_fit(&images[active as usize], SurfaceFit::Fit),
            );
        nav = nav.child(if active {
            button.fill(rgb(SELECTED))
        } else {
            button
        });
    }
    row()
        .w_full()
        .items_center()
        .gap(14.)
        .child(nav)
        .child(label(title, 20., 600., TEXT).grow(1.))
        .child(
            row()
                .key("routing")
                .gap(10.)
                .items_center()
                .role("switch")
                .label("Routing")
                .checked(s.enabled)
                .focusable(true)
                .on_press(State::toggle)
                .child(body(if s.enabled {
                    "Routing attivo"
                } else {
                    "Routing disattivato"
                }))
                .child(switch(s.enabled).key("toggle")),
        )
}

fn catalog_page(catalog: &Catalog, width: f32) -> El {
    const GAP: f32 = 10.;
    const MIN_WIDTH: f32 = 260.;
    let columns = ((width + GAP) / (MIN_WIDTH + GAP)).floor().max(1.) as usize;
    let mut grid = col().w_full().equal_columns(columns).gap(GAP);
    for (items, on) in [(&catalog.on, true), (&catalog.off, false)] {
        for &name in items {
            let control = switch(on)
                .key(name)
                .role("switch")
                .checked(on)
                .label(name)
                .help(if on { "ON" } else { "OFF" })
                .focusable(true)
                .on_press(move |st: &mut State, tx: &mut Tx| {
                    // Il riordino ON/OFF può spostare la scheda su un'altra riga.
                    tx.instant();
                    st.toggle_item(name);
                });
            grid = grid.child(
                card(row())
                    .key(format!("card-{name}"))
                    .items_center()
                    .gap(GAP)
                    .opacity(if on { 1. } else { 0.55 })
                    .child(heading(name).grow(1.).wrap_anywhere())
                    .child(control),
            );
        }
    }
    let paths = format!("ON: {} · OFF: {}", catalog.on_path, catalog.off_path);
    let mut page = section(catalog.title)
        .child(label(paths, 12., 400., MUTED).wrap().w_full().min_h(18.))
        .child(el().h(8.))
        .child(grid)
        .child(el().h(4.));
    if let Some(action) = &catalog.action {
        page = page.child(note(action)).child(el().h(4.));
    }
    page.child(note("Preview: il toggle simula lo spostamento; integrazione reale = mv tra i due path (vedi commento HTML)."))
}

impl State {
    fn navigate(&mut self, page: Page) {
        self.page = page;
        self.open_slot = None;
    }
    fn toggle(&mut self) {
        self.enabled = !self.enabled;
        self.open_slot = None;
    }
    fn toggle_item(&mut self, name: &str) {
        match self.page {
            Page::Skills => self.skills.toggle(name),
            Page::Plugins => self.plugins.toggle(name),
            Page::Agents => self.agents.toggle(name),
            Page::Sessions | Page::Router => {}
        }
    }
    fn select_session(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.selected_session = index;
        }
    }
    fn load_routing(&mut self) {
        if let Ok(target) = std::fs::read_link(self.routing_dir.join("active")) {
            if let Some(name) = target.file_name().and_then(|n| n.to_str()) {
                if let Some(index) = TIERS.iter().position(|tier| tier.0 == name) {
                    self.tier_idx = index;
                }
            }
        }
        for (tier_idx, (tier, _)) in TIERS.iter().enumerate() {
            for (slot_idx, slot) in SLOTS.iter().enumerate() {
                if let Ok(value) = std::fs::read_to_string(self.routing_dir.join(tier).join(slot)) {
                    let model = value.trim();
                    if let Some(index) = self.models_by_tier[tier_idx]
                        .iter()
                        .position(|candidate| candidate == model)
                    {
                        self.slot_model_idx[tier_idx][slot_idx] = index;
                    }
                }
            }
        }
    }

    #[cfg_attr(test, allow(dead_code))]
    fn write_slot(&mut self, slot: usize, model: &str) -> Result<(), String> {
        let tier = TIERS[self.tier_idx].0;
        let path = self.routing_dir.join(tier).join(SLOTS[slot]);
        let temp = path.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::write(&temp, format!("{model}\n")).map_err(|e| e.to_string())?;
        std::fs::rename(&temp, &path).map_err(|e| e.to_string())?;
        let _ = std::process::Command::new("opencode").arg("reload").spawn();
        Ok(())
    }

    fn select_tier(&mut self, index: usize) {
        if !self.enabled || index >= TIERS.len() {
            return;
        }
        if cfg!(test) || snapshot_mode() {
            self.tier_idx = index;
            self.open_slot = None;
            return;
        }
        let tier = TIERS[index].0;
        let script = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join(".local/bin/oc-tier");
        let result = if script.is_file() {
            std::process::Command::new(script).arg(tier).status()
        } else {
            std::process::Command::new("oc-tier").arg(tier).status()
        };
        match result {
            Ok(status) if status.success() => {
                self.tier_idx = index;
                self.routing_error = None;
                self.open_slot = None;
                self.load_routing();
            }
            Ok(status) => self.routing_error = Some(format!("oc-tier: {status}")),
            Err(error) => self.routing_error = Some(format!("oc-tier: {error}")),
        }
    }
    fn models(&self) -> &[String] {
        &self.models_by_tier[self.tier_idx]
    }
    fn open(&mut self, slot: usize) {
        if self.enabled && self.page == Page::Router && slot < SLOTS.len() {
            self.open_slot = Some(slot);
        }
    }
    fn choose(&mut self, index: usize) {
        if let Some(slot) = self.open_slot
            && self.enabled
            && index < self.models().len()
        {
            let model = self.models()[index].clone();
            if cfg!(test) || snapshot_mode() {
                self.slot_model_idx[self.tier_idx][slot] = index;
                self.open_slot = None;
                return;
            }
            match self.write_slot(slot, &model) {
                Ok(()) => {
                    self.slot_model_idx[self.tier_idx][slot] = index;
                    self.routing_error = None;
                }
                Err(error) => self.routing_error = Some(format!("Salvataggio modello: {error}")),
            }
            self.open_slot = None;
        }
    }
}

fn model_menu(s: &State, slot: usize, width: f32) -> El {
    let mut menu = col()
        .w((width - SLOT_GAP) / 2. - 2. * CARD_X)
        .radius(6.)
        .padding(3.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .anchored(SLOTS[slot], rune::Side::Bottom, rune::Align::Start, 2.)
        .role("listbox")
        .modal(true, |s: &mut State| s.open_slot = None);
    for (i, model) in s.models().iter().enumerate() {
        let selected = i == s.slot_model_idx[s.tier_idx][slot];
        let option = row()
            .key(format!("model-{i}"))
            .role("option")
            .checked(selected)
            .w_full()
            .px(8.)
            .py(6.)
            .radius(4.)
            .hover_fill(rgb(0x36435a))
            .focusable(true)
            .on_press(move |st: &mut State| st.choose(i))
            .child(body(model));
        menu = menu.child(if selected {
            option.fill(rgb(SELECTED))
        } else {
            option
        });
    }
    menu
}

fn slot_card(s: &State, slot: usize) -> El {
    let model = &s.models()[s.slot_model_idx[s.tier_idx][slot]];
    let chevron = Shape::new().stroke([[1., 3.], [4.5, 7.], [8., 3.]], 1.25, rgb(TEXT));
    let select = row()
        .key(SLOTS[slot])
        .w_full()
        .h(32.)
        .items_center()
        .pl(9.)
        .pr(5.)
        .radius(6.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .role("combobox")
        .label(SLOTS[slot])
        .focusable(s.enabled)
        .disabled(!s.enabled)
        .on_press(move |st: &mut State| st.open(slot))
        .child(body(model).grow(1.))
        .child(el().size(9., 10.).shape(chevron));
    card(col())
        .gap(6.)
        .child(heading(SLOTS[slot]).min_h(18.))
        .child(label("Modello", 12., 400., MUTED).min_h(17.))
        .child(select)
}

fn router_page(s: &State) -> El {
    let mut options = row().gap(16.).role("radiogroup").label("Tier");
    for (i, &(id, name)) in TIERS.iter().enumerate() {
        let checked = i == s.tier_idx;
        let ring = el()
            .size(14., 14.)
            .radius(7.)
            .center()
            .fill(rgb(if s.enabled { 0xffffff } else { 0x888888 }))
            .border(
                1.,
                rgb(if checked && s.enabled {
                    ACCENT
                } else {
                    0x888888
                }),
            );
        let radio = if checked {
            let dot = if s.enabled { ACCENT } else { MUTED };
            ring.child(el().size(7., 7.).radius(3.5).fill(rgb(dot)))
        } else {
            ring
        };
        options = options.child(
            row()
                .key(id)
                .pl(5.)
                .gap(9.)
                .min_h(18.)
                .items_center()
                .role("radio")
                .checked(checked)
                .focusable(s.enabled)
                .disabled(!s.enabled)
                .on_press(move |st: &mut State| st.select_tier(i))
                .child(radio)
                .child(body(name)),
        );
    }
    let mut grid = col().w_full().equal_columns(2).gap(SLOT_GAP);
    for slot in 0..VISIBLE_SLOTS {
        grid = grid.child(slot_card(s, slot));
    }
    col()
        .w_full()
        .opacity(if s.enabled { 1. } else { 0.45 })
        .child(heading("Tier").min_h(18.))
        .child(el().h(6.))
        .child(options)
        .child(el().h(10.))
        .child(heading(format!("Modelli per slot (tier: {})", TIERS[s.tier_idx].1)).min_h(18.))
        .child(el().h(6.))
        .child(grid)
        .child(el().h(4.))
        .child(note(
            "Catalogo da `opencode models`; i modelli dei file routing restano sempre disponibili.",
        ))
        .child(if let Some(error) = &s.routing_error {
            note(error)
        } else {
            el()
        })
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.press_cursor(Cursor::Pointer);
    let width = cx.window_width() - 2. * INSET;
    let page = match s.page {
        Page::Sessions => sessions_page(s),
        Page::Router => router_page(s),
        Page::Skills => catalog_page(&s.skills, width),
        Page::Plugins => catalog_page(&s.plugins, width),
        Page::Agents => catalog_page(&s.agents, width),
    };
    let viewport = col()
        .key(format!("{:?}", s.page))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(page);
    let root = col()
        .w_full()
        .h_full()
        .padding(INSET)
        .gap(14.)
        .fill(rgb(BG))
        .border(1., rgb(0x333333))
        .child(header(s))
        .child(viewport);
    if let Some(slot) = s.open_slot {
        root.child(model_menu(s, slot, width))
    } else {
        root
    }
}

fn main() {
    rune::run(AppSpec::<State> {
        min_size: Some((940., 460.)),
        scenes: &[
            ("sessions", |s| s.navigate(Page::Sessions)),
            ("working", |s| s.navigate(Page::Sessions)),
            ("router", |s| s.navigate(Page::Router)),
            ("skills", |s| s.navigate(Page::Skills)),
            ("plugins", |s| s.navigate(Page::Plugins)),
            ("agents", |s| s.navigate(Page::Agents)),
            ("off", |s| {
                s.navigate(Page::Router);
                s.toggle();
            }),
        ],
        ..AppSpec::new("OC Router", (940., 460.), State::default, view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_models_non_empty() {
        let state = State::default();
        for tier in 0..TIERS.len() {
            assert!(!state.models_by_tier[tier].is_empty());
        }
    }

    #[test]
    fn model_search_output_keeps_provider_ids() {
        assert_eq!(
            parse_model_list(
                "opencode/mimo-v2.6-free  Mimo\n• console-openrouter/nvidia/nemotron:free\nProvider catalog"
            ),
            [
                "opencode/mimo-v2.6-free",
                "console-openrouter/nvidia/nemotron:free"
            ]
        );
    }

    #[test]
    fn detail_colors_known() {
        for k in [
            "coding",
            "coding-fast",
            "review",
            "search",
            "subagenti",
            "misti",
        ] {
            let (bg, fg) = detail_color(k);
            assert_ne!(format!("{bg:?}"), format!("{fg:?}"));
        }
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;

    #[test]
    fn session_selection_survives_navigation() {
        let mut s = State::default();
        assert_eq!(s.page, Page::Sessions);
        assert!(s.enabled);
        assert_eq!(s.selected_session, 0);
        s.select_session(2);
        s.select_session(usize::MAX);
        for &(page, _, _) in NAV {
            s.navigate(page);
            assert_eq!(s.page, page);
            assert_eq!(s.selected_session, 2);
        }
    }

    #[test]
    fn disabled_router_rejects_changes() {
        let mut s = State::default();
        s.navigate(Page::Router);
        let before = s.slot_model_idx;
        s.open(0);
        s.toggle();
        assert!(!s.enabled);
        assert_eq!(s.open_slot, None);
        s.select_tier(1);
        s.open(0);
        s.choose(1);
        assert_eq!(s.tier_idx, 0);
        assert_eq!(s.slot_model_idx, before);
    }

    #[test]
    fn models_are_independent_per_tier_and_slot() {
        let mut s = State::default();
        s.navigate(Page::Router);
        let mut expected = s.slot_model_idx;
        for tier in 0..TIERS.len() {
            s.select_tier(tier);
            for slot in 0..SLOTS.len() {
                s.open(slot);
                assert_eq!(s.open_slot, Some(slot));
                let next = (expected[tier][slot] + 1) % s.models().len();
                s.choose(next);
                expected[tier][slot] = next;
                assert_eq!(s.open_slot, None);
                assert_eq!(s.slot_model_idx, expected);
            }
        }
        s.select_tier(0);
        assert_eq!(s.slot_model_idx, expected);
    }

    #[test]
    fn review_final_defaults_match_review() {
        let mut s = State::default();
        for tier in 0..TIERS.len() {
            s.select_tier(tier);
            let models = s.slot_model_idx[tier];
            assert_eq!(SLOTS[4], "review-final");
            assert_eq!(s.models()[models[4]], s.models()[models[2]]);
        }
    }

    #[test]
    fn nav_rasterizes_in_both_colors() {
        let assets = NAV.iter().map(|entry| entry.2).chain([
            include_str!("../ICONS/ad-2.svg"),
            include_str!("../ICONS/puzzle.svg"),
            include_str!("../ICONS/bot-id.svg"),
        ]);
        for svg in assets {
            for (active, gray) in [(true, 242), (false, 184)] {
                let pixels = icon(svg, active);
                assert_eq!(pixels.size(), (40, 40));
                assert!(
                    pixels
                        .rgba()
                        .chunks_exact(4)
                        .any(|p| p == [gray, gray, gray, 255])
                );
            }
        }
    }
}
