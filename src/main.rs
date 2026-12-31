//! OC Router UI (rune) - layout allineato alla preview HTML.
//! Logica routing modellata in Blood in ../clone-batle/hello/main.blood.

#![forbid(unsafe_code)]

use rune::{AppSpec, Cx, El, col, el, row, text};
use rune::{Color, Pixels, ScrollSpec, SurfaceFit, SvgRasterOptions, TextStyle};

// shortcut: modelli statici del mock, leggere la configurazione quando sarà collegato il router.
const OPENCODE_MODELS: &[&str] = &[
    "opencode/mimo-v2.6-flash-free",
    "opencode/muse-ember-1.1-free",
    "opencode/deepseek-v4.1-flash-free",
    "opencode/hy4-flash-free",
];
const OPENROUTER_MODELS: &[&str] = &[
    "console-openrouter/xiaomi/mimo-v2.6-flash",
    "console-openrouter/meta/muse-ember-1.1",
    "console-openrouter/deepseek/deepseek-v4.1-flash-1214",
    "console-openrouter/tencent/hy4.1-flash",
];
const FREE_MODELS: &[&str] = &[
    "opencode/subq-savant-1.4-free",
    "console-openrouter/nvidia/nemotron-3.5-lightning:free",
];

const TIERS: &[(&str, &str)] = &[
    ("opencode", "OpenCode"),
    ("openrouter", "OpenRouter"),
    ("free", "complete free"),
];
// DATA contiene anche review-final, mentre SLOTS nel mock ne visualizza quattro.
const SLOTS: &[&str] = &["coding", "coding-fast", "review", "search", "review-final"];
const VISIBLE_SLOTS: usize = 4;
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
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Router,
    Sessions,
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
    tier_idx: usize,
    open_slot: Option<usize>,
    slot_model_idx: [[usize; SLOTS.len()]; TIERS.len()],
    selected_session: usize,
    // shortcut: sessioni del mock, sostituire quando sarà disponibile il listener.
    sessions: Vec<SessionRow>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            enabled: true,
            page: Page::Sessions,
            tier_idx: 0,
            open_slot: None,
            slot_model_idx: [[0, 1, 2, 3, 2], [0, 1, 2, 3, 2], [0, 1, 0, 1, 0]],
            selected_session: 0,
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
        }
    }
}

fn models_for_tier(tier_id: &str) -> &'static [&'static str] {
    match tier_id {
        "opencode" => OPENCODE_MODELS,
        "openrouter" => OPENROUTER_MODELS,
        "free" => FREE_MODELS,
        _ => OPENCODE_MODELS,
    }
}

const BG: u32 = 0x1c1c1e;
const TEXT: u32 = 0xf2f2f2;
const MUTED: u32 = 0xb8b8b8;
const ACCENT: u32 = 0x3b82f6;
const PANEL: u32 = 0x252528;
const BORDER: u32 = 0x3a3a3d;
const SELECTED: u32 = 0x2a2f3a;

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
fn card() -> El {
    col()
        .w_full()
        .px(12.)
        .py(10.)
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
    let mut list = col()
        .w_full()
        .child(el().h(6.))
        .child(heading("Sessioni OpenCode (attive e non)"))
        .child(el().h(8.))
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
    let detail = card()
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

fn header(s: &State) -> El {
    static ICONS: std::sync::LazyLock<Vec<[Pixels; 2]>> = std::sync::LazyLock::new(|| {
        NAV.iter()
            .map(|(_, _, svg)| [icon(svg, false), icon(svg, true)])
            .collect()
    });
    let mut nav = row().gap(6.);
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
            .role("button")
            .focusable(true)
            .border(1., rgb(if active { 0x4b6ea8 } else { BORDER }))
            .on_press(move |st: &mut State| st.navigate(page))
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
    let switch = el()
        .key("toggle")
        .size(42., 24.)
        .radius(12.)
        .fill(rgb(if s.enabled { ACCENT } else { 0x555555 }))
        .child(
            el().key("knob")
                .size(18., 18.)
                .radius(9.)
                .fill(rgb(0xffffff))
                .absolute(if s.enabled { 21. } else { 3. }, 3.),
        );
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
                .child(switch),
        )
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
    fn select_session(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.selected_session = index;
        }
    }
    fn select_tier(&mut self, index: usize) {
        if self.enabled && index < TIERS.len() {
            self.tier_idx = index;
            self.open_slot = None;
        }
    }
    fn models(&self) -> &'static [&'static str] {
        models_for_tier(TIERS[self.tier_idx].0)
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
            self.slot_model_idx[self.tier_idx][slot] = index;
            self.open_slot = None;
        }
    }
}

fn model_menu(s: &State, slot: usize) -> El {
    let mut menu = col()
        .w(419.)
        .radius(6.)
        .padding(3.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .anchored(SLOTS[slot], rune::Side::Bottom, rune::Align::Start, 2.)
        .role("listbox")
        .modal(true, |s: &mut State| s.open_slot = None);
    for (i, &model) in s.models().iter().enumerate() {
        let option = row()
            .key(format!("model-{i}"))
            .w_full()
            .px(8.)
            .py(6.)
            .radius(4.)
            .focusable(true)
            .on_press(move |st: &mut State| st.choose(i))
            .child(body(model));
        menu = menu.child(if i == s.slot_model_idx[s.tier_idx][slot] {
            option.fill(rgb(SELECTED))
        } else {
            option
        });
    }
    menu
}

fn slot_card(s: &State, slot: usize) -> El {
    let model = s.models()[s.slot_model_idx[s.tier_idx][slot]];
    let select = row()
        .key(SLOTS[slot])
        .w_full()
        .h(32.)
        .items_center()
        .px(8.)
        .radius(6.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .role("combobox")
        .label(SLOTS[slot])
        .focusable(s.enabled)
        .on_press(move |st: &mut State| st.open(slot))
        .child(body(model).grow(1.))
        .child(body("▾"));
    card()
        .gap(6.)
        .child(heading(SLOTS[slot]))
        .child(label("Modello", 12., 400., MUTED))
        .child(select)
}

fn router_page(s: &State) -> El {
    let mut options = row().gap(16.);
    for (i, &(_, name)) in TIERS.iter().enumerate() {
        let checked = i == s.tier_idx;
        let ring = el()
            .size(13., 13.)
            .radius(6.5)
            .center()
            .border(1., rgb(if checked { ACCENT } else { 0x888888 }));
        let radio = if checked {
            ring.child(el().size(7., 7.).radius(3.5).fill(rgb(ACCENT)))
        } else {
            ring
        };
        options = options.child(
            row()
                .key(TIERS[i].0)
                .gap(6.)
                .items_center()
                .role("radio")
                .checked(checked)
                .focusable(s.enabled)
                .on_press(move |st: &mut State| st.select_tier(i))
                .child(radio)
                .child(body(name)),
        );
    }
    let mut grid = col().w_full().gap(12.);
    for first in (0..VISIBLE_SLOTS).step_by(2) {
        let mut line = row().w_full().gap(12.);
        for slot in first..first + 2 {
            let column = col().w(0.).grow(1.);
            line = line.child(if slot < VISIBLE_SLOTS {
                column.child(slot_card(s, slot))
            } else {
                column
            });
        }
        grid = grid.child(line);
    }
    col().w_full().opacity(if s.enabled{1.}else{0.45})
        .child(heading("Tier")).child(el().h(6.)).child(options).child(el().h(10.))
        .child(heading(format!("Modelli per slot (tier: {})",TIERS[s.tier_idx].1)))
        .child(el().h(6.)).child(grid).child(el().h(4.))
        .child(note(r#"Preview HTML. Liste modelli reali da ~/.config/opencode/routing. "final-review" removibile in Fase 2. App rune aggiornata solo su tua richiesta."#))
}
fn view(s: &State, _: &mut Cx<State>) -> El {
    let page = match s.page {
        Page::Sessions => sessions_page(s),
        Page::Router => router_page(s),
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
    // Rune disegna il bordo dentro il padding.
    let root = col()
        .w_full()
        .h_full()
        .padding(20. + 1.)
        .gap(14.)
        .fill(rgb(BG))
        .border(1., rgb(0x333333))
        .child(header(s))
        .child(viewport);
    if let Some(slot) = s.open_slot {
        root.child(model_menu(s, slot))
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
        for (id, _) in TIERS {
            assert!(!models_for_tier(id).is_empty());
        }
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
