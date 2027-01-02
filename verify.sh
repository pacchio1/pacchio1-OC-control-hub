#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
echo '432a98f6f315cb2ca126dacfd93c6b0aecdf71100c76cab9d3c22c121de1518d  ui-preview.html' | sha256sum -c -
sed -n '/^#\[cfg(test)\]/,$p' src/main.rs | sha256sum -c <(echo '69335b3c67f6b8d4366a05abd7d4df43bd60bdd8a614d9d1625476c79ad3ed4c  -')
sed -n '/^# Controlli Rune/,$p' "$0" | sha256sum -c <(echo '2e3a66281ea27898b291569694e4535eee72aa29b1491852812fe704059280d9  -')
python3 -B -m unittest discover -s tests
cargo test --locked --offline
cargo build --release --locked --offline
cargo build --locked --offline
python3 -I tests/worker_click.py "${CARGO_TARGET_DIR:-target}/debug/routing-ui"
python3 -I tests/desktop.py "${CARGO_TARGET_DIR:-target}/debug/routing-ui"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export OC_ROUTER_SNAPSHOT=1

# I tre elenchi del mock hanno lo stesso layout e stati indipendenti dal routing.
python3 -I - "$tmp" "${CARGO_TARGET_DIR:-target}/debug/routing-ui" <<'PY'
import json
import os
import re
import subprocess
import sys
from pathlib import Path

tmp = Path(sys.argv[1])
html = Path("ui-preview.html").read_text()
titles = ["INFO sessioni", "OC Router", "Skill", "Plugin", "Agents", "Statistiche"]
card_width = (940 - 2 * 21 - 2 * 10) / 3

def data(name):
    return json.loads(re.search(rf"const {name} = (.*);", html)[1])

def switches(nodes):
    return [e for e in nodes if e["role"] == "switch" and e["label"] != "Routing"]

for i, page in enumerate(("Skills", "Plugins", "Agents"), 2):
    prefix = page.upper()
    names = data(prefix + "_ON")
    src, dst = data(prefix + "_ON_PATH"), data(prefix + "_OFF_PATH")
    tab, first = "tab-" + page, names[0]
    clicks = [tab, first, "routing", "tab-Sessions", tab, first]
    script, tree = tmp / f"{page}-clicks.json", tmp / f"{page}.json"
    script.write_text(json.dumps([{"t": 0.1 + n * 0.3, "type": "click", "key": key}
                                  for n, key in enumerate(clicks)]))
    result = subprocess.run([sys.argv[2], "--scale", "1", "--script", script,
                             "--tree", tree, "--tree-at", "0.2,1.4", "--at", "2", "--settle"],
                            stderr=subprocess.PIPE, text=True)
    assert result.returncode == 0, result.stderr
    before, off, on = [json.loads(path.read_text())["elements"]
                       for path in (tmp / f"{page}.0.json", tmp / f"{page}.1.json", tree)]
    tabs = [e for e in before if e["role"] == "tab"]
    assert [e["label"] for e in tabs] == titles
    assert tabs[i]["rect"] == [21 + 42*i, 21, 36, 36] and tabs[i]["fill"] == "#2a2f3aff"
    assert tabs[i]["borderColor"] == "#4b6ea8ff"
    assert any(e.get("text") == titles[i] and e["textStyle"]["size"] == 20 for e in before)
    assert any(e.get("text") == f"ON: {src} · OFF: {dst}" for e in before)
    assert [e["label"] for e in switches(before)] == names
    assert [e["text"] for e in before if e.get("text") in names] == names
    cards = [e for e in before if e["fill"] == "#252528ff"]
    assert len(cards) == len(names)
    for j, (card, control) in enumerate(zip(cards, switches(before))):
        x, y, w, h = card["rect"]
        assert abs(x - 21 - (j % 3) * (card_width + 10)) < 0.02
        assert abs(w - card_width) < 0.02
        assert y == 128 + (j // 3) * 56 and h == 46
        assert control["rect"][2:] == [42, 24] and control["fill"] == "#3b82f6ff"
    for nodes, start, end, color, opacity in ((off, src, dst, "#555555ff", 0.55),
                                               (on, dst, src, "#3b82f6ff", 1.0)):
        assert [e["label"] for e in switches(nodes)] == names[1:] + [first]
        assert switches(nodes)[-1]["fill"] == color
        card = next(e for e in nodes if e["path"].endswith("/card-" + first))
        assert abs(card["opacity"] - opacity) < 0.001
        assert any(e.get("text") == "Worker OFF" for e in nodes)
        assert any(e.get("text") == f'Azione: mv "{start}/{first}" "{end}/{first}"' for e in nodes)
    print("OK", page, "ON → OFF → ON")
PY

python3 -I - "$tmp" "${CARGO_TARGET_DIR:-target}/debug/routing-ui" <<'PY'
import json, subprocess, sys
from pathlib import Path

tmp = Path(sys.argv[1])
for keys, expected in [
    ([], ["14.660", "1.664", "19.350", "opencode/hy4-flash-free"]),
    (["group-3"], ["Subagente", "explore", "2.010"]),
    (["period-0", "group-1", "scope"], ["Sessione e subagenti", "12.650", "18.500"]),
    (["group-4"], ["2027-01-01", "2026-12-30", "2.134", "56,9%", "$ 0,0020"]),
    (["group-5","pair-0-baseline","pair-1-oc-router"], ["+22,3%", "+4.676 token · sessioni intere"]),
]:
    script = tmp / "stats-input.json"
    tree = tmp / "stats-tree.json"
    script.write_text(json.dumps([{"t": i * .4, "type": "click", "key": key}
                                  for i,key in enumerate(["tab-Stats"] + keys,1)]))
    subprocess.run([sys.argv[2], "--tree", tree, "--script", script, "--at", "2", "--settle"],
                   check=True, stderr=subprocess.PIPE)
    texts = {e.get("text") for e in json.loads(tree.read_text())["elements"]}
    assert set(expected) <= texts, (keys, set(expected) - texts)
print("OK Statistiche")
PY

# Controlli Rune su viewport, albero e clic reali. Solo libreria standard.
python3 -I - "$tmp" "${CARGO_TARGET_DIR:-target}/debug/routing-ui" <<'PY'
import json
import os
import re
import subprocess
import sys
from pathlib import Path

tmp = Path(sys.argv[1])
html = Path("ui-preview.html").read_text()
data, possible = [json.loads(re.search(rf"const {name} = (.*);", html)[1])
                  for name in ("DATA", "POSSIBLE")]
notes = re.findall(r'<div class="note">([^<]+)</div>', html)
titles = ["INFO sessioni", "OC Router"]

def render(*clicks, height=460):
    events = [{"t": i * 0.5, "type": "click", "key": key}
              for i, key in enumerate(clicks, 1)]
    script = tmp / "input.json"
    script.write_text(json.dumps(events))
    png, tree = tmp / "snap.png", tmp / "tree.json"
    cmd = [sys.argv[2], "--scale", "1", "--snap", png, "--tree", tree, "--settle"]
    if clicks:
        cmd.extend(["--script", script, "--at", str(len(events)*0.5 + 1)])
    cmd.extend(["--size", f"940x{height}"])
    result = subprocess.run(cmd, stderr=subprocess.PIPE, text=True,
                            env={**os.environ, "OC_ROUTER_SNAPSHOT": "1"})
    assert result.returncode == 0, result.stderr
    assert png.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"
    doc = json.loads(tree.read_text())
    assert doc["viewport"] == [940, height]
    nodes = doc["elements"]
    assert nodes[0]["fill"] == "#1c1c1eff" and nodes[0]["borderColor"] == "#333333ff"
    print("OK", *clicks or ["sessions"])
    return nodes

def key(nodes, name):
    return next(e for e in nodes if e["path"].endswith("/" + name))

def typography(nodes, text, size, weight=400, color="#f2f2f2"):
    matches = [e for e in nodes if e.get("text") == text]
    assert matches, text
    for e in matches:
        assert e["color"] == color+"ff", text
        assert (e["textStyle"]["size"], e["textStyle"]["weight"]) == (size, weight), text
    return matches[0]["rect"]

def header(nodes, active, on=True):
    typography(nodes, titles[active], 20, 600)
    buttons = [e for e in nodes if e.get("label") in titles]
    assert len(buttons) == len(titles)
    for i, b in enumerate(buttons):
        assert b["rect"] == [21+42*i, 21, 36, 36] and b["radius"] == 8
        assert b["borderColor"] == ("#4b6ea8ff" if i == active else "#3a3a3dff")
        assert b["fill"] == ("#2a2f3aff" if i == active else "#00000000")
        assert any(e["rect"] == [29+42*i, 29, 20, 20] for e in nodes)
    toggle = key(nodes, "toggle")
    assert toggle["rect"] == [877, 27, 42, 24]
    assert toggle["fill"] == ("#3b82f6ff" if on else "#555555ff")
    assert key(nodes, "knob")["rect"] == [898 if on else 880, 30, 18, 18]
    typography(nodes, "Worker ON" if on else "Worker OFF", 13)

sessions = render()
header(sessions, 0)
typography(sessions, "Progetti · 4", 13, 600)
typography(sessions, "In corso", 11, 500, "#9be3a6")
assert any(e.get("text") == "Aggiornamento delle statistiche" and e["textStyle"]["weight"] == 600 for e in sessions)
assert key(sessions,"projects")["rect"][0] < key(sessions,"demo-0")["rect"][0]
typography(sessions, "coding", 13, 600, "#8ec5ff")
for action, title in [("summary","Riassunto"),("review","Avvia review")]:
    assert key(sessions,action)["role"] == "button"
    typography(sessions,title,13,600)
assert key(sessions,"review")["rect"][0] > key(sessions,"summary")["rect"][0]
assert key(sessions, "oc-router")["fill"] == "#2a2f3aff"
selected = render("opencode_tray")
assert key(selected, "opencode_tray")["fill"] == "#2a2f3aff"
typography(selected, "opencode/hy4-flash-free", 12, 500, "#b8b8b8")

router = render("tab-Router", height=540)
header(router, 1)
typography(router, "Tier", 13, 600)
typography(router, "Modello", 12, 400, "#b8b8b8")
typography(router, "Catalogo da `opencode models`; i modelli dei file routing restano sempre disponibili.", 12, 400, "#888888")
cards = [e for e in router if e["fill"] == "#252528ff"]
slots = ["coding", "coding-fast", "review", "search"]
advanced = ["review-final", "coding-hard"]
assert key(router, "advanced")["role"] == "button"
typography(router, "Avanzate", 13, 600)
assert [e["label"] for e in router if e["role"] == "combobox"] == slots
assert len(cards) == len(slots)
router = render("tab-Router", "advanced", height=640)
slots += advanced
cards = [e for e in router if e["fill"] == "#252528ff"]
assert len(cards) == len(slots)
assert [e["label"] for e in router if e["role"] == "combobox"] == slots
for i, (slot, card) in enumerate(zip(slots, cards)):
    typography(router, slot, 13, 600)
    x, y, w, h = card["rect"]
    assert (x, w, card["radius"], card["borderColor"]) == (21+455*(i%2), 443, 8, "#3a3a3dff")
    expected_y = cards[0]["rect"][1] + (i//2)*(h+12)
    if slot in advanced:
        expected_y += key(router, "advanced")["rect"][3]
    assert abs(y - expected_y) < 0.02
    select = key(router, slot)
    assert select["rect"][3] == 32 and select["radius"] == 6
    assert select["fill"] == "#1a1a1cff" and select["borderColor"] == "#555555ff"
for tier in data:
    nodes = render("tab-Router", tier, "advanced", "coding", height=640)
    for slot in slots:
        assert key(nodes, slot+"/#0")["text"] == data[tier]["review" if slot == "coding-hard" else slot]
    options = [e["text"] for e in nodes if "text" in e and "/model-" in e["path"]]
    assert options == possible[tier], options
    for slot in advanced:
        changed = render("tab-Router", tier, "advanced", slot, "model-1",
                         "advanced", "advanced", height=640)
        assert key(changed, slot+"/#0")["text"] == possible[tier][1]
collapsed = render("tab-Router", "advanced", "advanced")
assert [e["label"] for e in collapsed if e["role"] == "combobox"] == slots[:4]
picked = render("tab-Router", "coding", "model-1")
assert key(picked, "coding/#0")["text"] == possible["opencode"][1]
off = render("tab-Router", "routing")
header(off, 1, False)
assert abs(key(off, "Router/#0")["opacity"] - 0.45) < 1e-7
assert not any(e.get("text") == "(routing disattivato)" for e in off)
sessions_off = render("routing")
for action in ("summary", "review"):
    assert abs(key(sessions_off, action)["opacity"] - 0.45) < 1e-7
back = render("tab-Router", "free", "routing", "openrouter", "routing")
header(back, 1)
assert key(back, "coding/#0")["text"] == data["free"]["coding"]
PY
