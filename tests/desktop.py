"""Impostazioni, storico, analisi e CLI tramite i controlli reali della build debug Rune."""
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=str(home / "config"),
               XDG_DATA_HOME=str(home / "data"), XDG_CACHE_HOME=str(home / "cache"),
               APPIMAGE=str(home / "bin/OC Router.AppImage"), GSETTINGS_BACKEND="memory")
    for key in ("OC_ROUTER_SNAPSHOT", "OC_ROUTER_ENV", "OPENROUTER_API_KEY", "OPENCODE_DB"):
        env.pop(key, None)
    image = Path(env["APPIMAGE"])
    image.parent.mkdir()
    image.symlink_to(app)
    settings = image.parent / ".env"
    work = home / "work"
    work.mkdir()
    cli = home / ".opencode/bin/opencode"
    cli.parent.mkdir(parents=True)
    cli.write_text('''#!/bin/sh
echo "$@" >> "$HOME/calls"
if [ "$1" = run ]; then
    cat > "$HOME/prompt"
    echo "$OPENCODE_CONFIG_CONTENT" > "$HOME/permissions"
    echo "Sintesi di prova"
fi
''')
    cli.chmod(0o700)
    db_path = home / "data/opencode/opencode.db"
    db_path.parent.mkdir(parents=True)
    db = sqlite3.connect(db_path)
    db.executescript(Path(__file__).with_name("history.sql").read_text())
    db.close()
    secret = "dummy-private-key"

    def replay(*actions):
        events = []
        for i, action in enumerate(actions):
            event = {"type": "click", "key": action} if isinstance(action, str) else action
            events.append({"t": .3 + .3 * i, **event})
        script = work / "script.json"
        script.write_text(json.dumps(events))
        tree = work / "tree.json"
        result = subprocess.run([app, "--scale", "1", "--script", script, "--tree", tree,
                                 "--tree-at", "1.0", "--snap", work / "frame.png",
                                 "--at", str(len(events) * .3 + .6), "--settle"],
                                cwd=work, env=env, capture_output=True, timeout=35)
        assert result.returncode == 0, result.stderr
        assert secret.encode() not in result.stderr + result.stdout
        assert secret not in tree.read_text() + (work / "tree.0.json").read_text()
        return [e.get("text", "") for e in json.loads(tree.read_text())["elements"]]

    texts = replay("settings", "api-key", {"type": "paste", "text": secret}, "analysis-model",
                   {"type": "paste", "text": "demo/test:free"}, "save-settings", "link-cli")
    assert "Impostazioni salvate" in texts
    assert settings.stat().st_mode & 0o777 == 0o600
    assert f"OPENROUTER_API_KEY={secret}" in settings.read_text()
    assert "OPENROUTER_MODEL=demo/test:free" in settings.read_text()
    assert not (work / ".env").exists()
    assert (home / ".local/bin/oc-tier").resolve() == app
    assert "Worker OFF" in subprocess.check_output(
        [home / ".local/bin/oc-tier", "status"], cwd=work, env=env, text=True, timeout=10)
    with settings.open("a") as out:
        out.write("CUSTOM=preserve\n")
    texts = replay("settings", "remove-key", "save-settings", "routing")
    assert "Nessuna chiave" in texts and "Worker ON" in texts
    assert "OPENROUTER_API_KEY=\n" in settings.read_text()
    assert "OPENROUTER_MODEL=demo/test:free" in settings.read_text()
    assert "CUSTOM=preserve" in settings.read_text()
    texts = replay("analyze")
    assert any("Richiesta · Filtra per data" in text for text in texts)
    assert any("Impostazioni" in text and "chiave API" in text for text in texts)
    assert "run " not in (home / "calls").read_text()
    settings.write_text("OPENROUTER_MODEL=\nOPENROUTER_API_KEY=\n")
    texts = replay("summary")
    assert any("Subagente · Verifica" in text for text in texts)
    assert "run " not in (home / "calls").read_text()
    texts = replay("analyze")
    assert "Sintesi di prova" in texts
    assert "Search · opencode/hy4-flash-free" in texts
    prompt = (home / "prompt").read_text()
    assert all(value in prompt for value in ("Approccio seguito", "Filtra per data", "Uso UTC",
                                               "Subagente · Verifica", "Test UTC · error"))
    assert "Escluso" not in prompt
    calls = (home / "calls").read_text()
    assert "--standalone --archived" in calls and "--session" not in calls
    assert "--model opencode/hy4-flash-free" in calls
    assert json.loads((home / "permissions").read_text())["permission"] == "deny"
    texts = replay("tab-Stats", "period-3")
    assert {"1.500", "225", "opencode/cheap-free", "opencode/primary"} <= set(texts)
    print("OK menu .env, mascheramento, riavvio, CLI, SQLite, riassunto, analisi e statistiche")
