"""Esercita il percorso reale del pulsante Rune in una HOME isolata."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

app = Path(sys.argv[1]).resolve()
profiles = Path(__file__).resolve().parents[1] / "routing"
with tempfile.TemporaryDirectory() as tmp:
    home = Path(tmp)
    env = dict(os.environ, HOME=tmp, XDG_CONFIG_HOME=str(home / "config"),
               XDG_DATA_HOME=str(home / "data"), GSETTINGS_BACKEND="memory",
               OC_ROUTER_ENV=str(home / ".env"))
    env.pop("OC_ROUTER_SNAPSHOT", None)
    cli = home / ".opencode/bin/opencode"
    cli.parent.mkdir(parents=True)
    cli.write_text('#!/bin/sh\necho "$@" >> "$HOME/calls"\n')
    cli.chmod(0o700)
    config = home / "config/opencode/opencode.jsonc"
    routing = config.parent / "routing"
    before = b"{\n}\n"
    script = home / "input.json"
    script.write_text(json.dumps([{"t": 0.1, "type": "click", "key": "routing"}]))
    for enabled in (True, False):
        # Due processi diversi verificano anche la persistenza dopo il riavvio.
        subprocess.run([app, "--scale", "1", "--script", script, "--tree", home / "tree.json",
                        "--snap", home / "app.png", "--at", "2", "--settle"],
                       cwd=home, env=env, check=True, capture_output=True, timeout=30)
        for _ in range(100):
            if ("routing/active/" in config.read_text()) == enabled:
                break
            time.sleep(.02)
        assert ("routing/active/" in config.read_text()) == enabled
        if enabled:
            assert os.readlink(routing / "active") == "opencode"
            for slot in profiles.glob("*/*"):
                assert (routing / slot.relative_to(profiles)).read_bytes() == slot.read_bytes()
            (routing / "free/search").write_text("test/personalizzato\n")
    assert (routing / "free/search").read_text() == "test/personalizzato\n"
    assert config.read_bytes() == before
    assert (home / "calls").read_text().splitlines() == ["models", "reload", "models", "reload"]
    print("OK Worker OFF → ON → OFF con riavvio e reload")
