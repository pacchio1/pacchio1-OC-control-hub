# Spec: allineamento `ui-preview.html` all'app Rune (`src/main.rs`)

Scritta prima del codice. Fonte di verità: `src/main.rs` (non modificabile).
Stato: approvata, con due eccezioni tema confermate dall'utente (§8).

## 1. Scope

- Cambiano solo: `ui-preview.html`, questa spec, l'entrypoint di verifica (`verify.sh` + `tests/check_preview.py`).
- Restano intatti: `src/main.rs`, `Cargo.toml`, `Cargo.lock`, `AGENTS.md`, asset.
- Nessuna dipendenza nuova, nessuna rete: la verifica gira in locale con `cargo test`, `python3` (stdlib) e `sha256sum`.

## 2. Colori di tema (`tok::theme(true)`) — dedotti dal checkout pinnato e verificati con `--snap`

Conversione OKLCH→sRGB (OKLab, matrice CSS Color 4, encode sRGB) + campione pixel su
`cargo run -- --snap /tmp/opencode/snap.png` (finestra 1960x1240 = 2x):

| token sorgente (rune-core `tok.rs`) | definizione | valore |
|---|---|---|
| `t.bg` | `oklch(0.185, 0.004, 265.0)` | `#121314` (pixel (5,5) = `#121314`) |
| `t.text` | `oklch(0.955, 0.003, 265.0)` | `#eff0f2` |
| `t.knob` | `oklch(0.985, 0.0, 0.0)` | `#fafafa` |
| `t.control_off` | `oklcha(1.0,0,0,0.085)` su `t.bg` | `#262728` (blend sRGB: le finestre desktop usano `srgb_blend = true` di default) |
| `tok::accent(0, true)` | `oklch(0.66, 0.17, 256.0)` | `#4392f7` (pixel del toggle ON = `#4392f7`) |

`control_off` non è osservabile in snapshot (lo stato default ha `enabled = true`): è l'unico
valore non misurato, derivato dalla formula + default di blending documentato.

## 3. Font (`tok::type_*`) — l'ipotesi "h1 20 / label 13 / section 12" è falsificata

| stile | definizione | CSS |
|---|---|---|
| `type_::TITLE` | `TextStyle::new(13.0, 600.0)` | 13px / 600 |
| `type_::LABEL` | `TextStyle::new(12.0, 500.0)` | 12px / 500 |
| `type_::SECTION` | `TextStyle::new(11.5, 600.0)` | 11.5px / 600 |
| `type_::BODY` | `TextStyle::new(13.0, 400.0)` | 13px / 400 |

`line_px()` con `line_height == 0` → `size * 1.25` → `line-height: 1.25` globale.

## 4. Colori hardcoded in `src/main.rs`

`panel #252528` · `border #3a3a3d` · nav attiva fill `#2a2f3a` / bordo `#4b6ea8` / testo `t.text` ·
nav inattiva fill trasparente / bordo `#3a3a3d` / testo `#b8b8b8` · radio non selezionata bordo
`#888888` (fill trasparente), selezionata `accent` · selettore fill `#1a1a1c` / bordo `#555555` ·
`"Modello:" #b8b8b8` · path `#c9c9c9` · visto `#b8b8b8` · riga selezionata `#2a2f3a` ·
chip stato live `#1f4d2a/#9be3a6`, idle `#3a3a3d/#cfcfcf` · nota spento `#999999` ·
`detail_color`: coding `#1e3a5f/#8ec5ff`, coding-fast `#3a2a12/#ffcc7a`, review `#2a1f4a/#c3a6ff`,
search `#123a2a/#7ee0b0`, subagenti `#3a1a2a/#ff9fc0`, misti `#3a3520/#f0e08a`,
fallback `#333333/#eeeeee`.

## 5. Layout (misurato sulle snapshot, non dedotto)

- Contenitore: finestra 980x620, `padding: 20`, `gap: 14`, fill `t.bg`, `overflow: hidden`;
  `box-sizing: border-box` globale (Taffy misura in border-box).
- **Riga superiore**: `gap 10`, tutti gli elementi allineati al **top** (`align_items` di Rune è
  `NORMAL` = stretch con cross-start; nessun centraggio verticale).
  - Nav: `gap 6`, due soli bottoni testuali 36x36, radius 8, testo `LABEL` in **alto a sinistra**
    (glifo a x+1, y+3: verificato con la mappa pixel).
  - Titolo `TITLE`, poi gruppo toggle `gap 10`: label `BODY` + switch 38x22 radius 11,
    knob 18px a `left:18px` (on) / `left:2px` (off), `top:2px`.
- **Router** (pagina iniziale): colonna `gap 12` → `"Tier"` (`LABEL`), riga radio `gap 16`
  (pallino 14px, bordo 2px), `"Modelli per slot (tier: <nome>)"` (`LABEL`), colonna slot `gap 10`
  (**colonna singola, non griglia**), 4 card full-width `padding: 10px 12px`, radius 8, bordo 1px,
  interni `gap 12` in fila: etichetta slot (`LABEL`), `"Modello:"` (`SECTION #b8b8b8`),
  selettore `flex:1` h32 `#1a1a1c` bordo `#555555` radius 6 `px 10`, testo `BODY` `"<modello>  ▾"`
  (due spazi, `white-space: pre`), testo in alto nella scatola.
  Se `enabled == false` viene aggiunto in coda `"(routing disattivato)"` (`SECTION #999999`):
  **nessuna opacity/dimming** (in `main.rs` `dim` serve solo a decidere se appendere la nota).
- **Sessions**: colonna `gap 12` → lista `gap 6` (titolo `LABEL`, header `gap 8` `px 10` con 5
  etichette `SECTION #b8b8b8`, **card-row** `gap 8` `px 10` `py 8` radius 6 bordo `#3a3a3d`,
  fill `#252528` o `#2a2f3a` se selezionata) + pannello dettaglio `gap 8` `padding: 10px 12px`
  radius 8: `"Dettaglio sessione: <progetto> (<path>)"` (`LABEL`),
  `"Modello attivo: <modello>"` (`TITLE`), riga `gap 10` `"Cosa sta facendo:"` (`TITLE`) + chip.
- Nessun tabella, nessun SVG, nessuna nota di preview.

## 6. Contenuti = `State::default` + `SLOTS`

`page = Router` (pagina iniziale) · `enabled = true` · `tier_idx = 0` · `slot_model_idx = [0,1,2,3]`
· `selected_session = 0` · `TIERS` 3 (opencode/openrouter/free con le stesse label) ·
`SLOTS` 4 (`coding`, `coding-fast`, `review`, `search`), **nessun `review-final`** ·
modelli 4/4/2 come le costanti di `main.rs` · 4 sessioni con gli stessi campi
(`live`, `project`, `path`, `model`, `detail`, `seen`) e valori.

Comportamenti identici a `main.rs`: cambio tier → clamp `slot_model_idx` a 0 se fuori range;
pressione selettore → `(idx + 1) % len`; pressione riga → `selected_session`.

## 7. Verifica (unico entrypoint locale)

`./verify.sh` → `cargo test` + `python3 tests/check_preview.py`:

1. controlli deterministici su DOM (html.parser), CSS (regex sul `<style>`) e valori JS di
   `ui-preview.html` (struttura, colori, dimensioni, contenuti, stati iniziali, assenza di
   `review-final`/note/opacity/tabella);
2. **test congelati per hash**: sha256 di `ui-preview.html` e dei file protetti
   (`src/main.rs`, `Cargo.toml`, `Cargo.lock`, `AGENTS.md`) confrontati con le costanti
   congelate nel file di test — un cambiamento richiede di aggiornare deliberatamente l'hash.

## 8. ECCEZIONI approvate (trigger ESCALATE risolto con l'utente)

- **Fill contenitore**: la checklist diceva `#1c1c1e` (valore dell'attuale CSS della preview),
  l'app renderizza `#121314`. Confermato dall'utente → `#121314`.
- **Colore testo**: `#f2f2f2` (preview) → `#eff0f2` (`t.text` misurato). Confermato dall'utente.
- Ipotesi font della checklist falsificata (§3): usati i valori reali di `type_::*`.
