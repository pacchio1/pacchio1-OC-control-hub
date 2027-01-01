import os
from pathlib import Path
import subprocess
import tempfile
import unittest

REPO = Path(__file__).resolve().parents[1]
BLOCK = (REPO / "routing/worker.inc.jsonc").read_text() + "\n"
BASE = '''{
  "$schema": "https://opencode.ai/config.json",
  // impostazioni personali
  "disabled_providers": ["openrouter", "ollama"],
  "mcp": {"servers": {}}
}
'''


class RoutingTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        home = Path(tmp.name)
        self.env = dict(os.environ, HOME=str(home), XDG_CONFIG_HOME=str(home / "xdg"))
        self.root = home / "xdg/opencode"
        self.root.mkdir(parents=True)
        self.config = self.root / "opencode.jsonc"
        self.active = self.root / "routing/active"
        self.cli = home / ".local/bin/oc-tier"
        self.log = home / "reloads"
        fake = home / ".opencode/bin/opencode"
        fake.parent.mkdir(parents=True)
        fake.write_text('#!/bin/sh\necho "$@" >> "$HOME/reloads"\nexit "${FAIL:-0}"\n')
        fake.chmod(0o700)
        self.config.write_text(BASE)

    def invoke(self, *args, fail=False, **env):
        result = subprocess.run(args, env=self.env | env, text=True, capture_output=True)
        self.assertEqual(result.returncode != 0, fail, result.stderr)
        return result.stdout

    def install(self):
        return self.invoke(REPO / "install-routing.sh")

    def test_move_from_dotfiles_and_round_trip(self):
        legacy = self.root.parent / "DotFiles"
        legacy.mkdir()
        original = BASE.replace('  "mcp"', BLOCK + '  "mcp"')
        (legacy / "opencode.jsonc").write_text(original)
        self.config.unlink()
        self.config.symlink_to(legacy / "opencode.jsonc")
        (legacy / "routing").mkdir()
        (legacy / "routing/active").symlink_to("free")
        (legacy / "routing/free").mkdir()
        (legacy / "routing/free/search").write_text("test/personalizzato\n")
        self.active.parent.symlink_to(legacy / "routing")
        self.assertIn("Worker ON", self.install())
        self.invoke(self.cli, "off")
        self.assertEqual(self.config.read_text(), BASE)
        self.assertEqual((legacy / "opencode.jsonc").read_text(), original)
        self.assertIn("Worker OFF", self.install())
        self.invoke(self.cli, "or", fail=True)
        self.invoke(self.cli, "set", "free", "search", "other/model", fail=True)
        self.invoke(self.cli, "on")
        self.assertEqual(self.config.read_text(), original)
        self.assertEqual(os.readlink(self.active), "free")
        self.assertEqual((self.active / "search").read_text(), "test/personalizzato\n")
        self.assertEqual(self.log.read_text().splitlines(), ["reload", "reload"])

    def test_tiers_slots_and_aliases(self):
        self.assertIn("Worker OFF", self.install())
        self.invoke(self.cli, "on")
        for alias, tier in [("or", "openrouter"), ("cf", "free"), ("credits", "opencode")]:
            self.invoke(self.cli, alias)
            self.assertEqual(os.readlink(self.active), tier)
            for slot in (REPO / "routing" / tier).iterdir():
                self.assertIn("{file:routing/active/" + slot.name + "}", self.config.read_text())
                self.assertEqual((self.active / slot.name).read_bytes(), slot.read_bytes())
        self.invoke(self.cli, "set", "opencode", "coding-hard", "test/hard")
        self.assertEqual((self.active / "coding-hard").read_text(), "test/hard\n")
        self.invoke(self.cli, "set", "opencode", "../config", "test/model", fail=True)
        self.invoke(self.cli, "set", "opencode", "review", "missing-provider", fail=True)
        self.invoke(self.cli, "set", "free", "review", "test/model", fail=True)

    def test_reload_failure_rolls_back(self):
        self.install()
        self.invoke(self.cli, "on", fail=True, FAIL="1")
        self.assertEqual(self.config.read_text(), BASE)
        self.invoke(self.cli, "on")
        before = self.config.read_bytes()
        slot = (self.active / "coding").read_bytes()
        for args in [("off",), ("free",), ("set", "opencode", "coding", "test/new")]:
            self.invoke(self.cli, *args, fail=True, FAIL="1")
            self.assertEqual(self.config.read_bytes(), before)
            self.assertEqual(os.readlink(self.active), "opencode")
            self.assertEqual((self.active / "coding").read_bytes(), slot)

    def test_preserve_manual_config(self):
        self.install()
        text = '{"agents":{"my-agent":{"model":"custom/provider"}}}'
        self.config.write_text(text)
        self.invoke(self.cli, "on", fail=True)
        self.assertEqual(self.config.read_text(), text)
        self.assertFalse(self.log.exists())

    def test_round_trip_without_dotfiles(self):
        base = '// { commento }\n{\n  "mcp": {},\n}\n'
        self.config.write_text(base)
        self.install()
        self.invoke(self.cli, "on")
        self.assertIn(BLOCK, self.config.read_text())
        self.invoke(self.cli, "off")
        self.assertEqual(self.config.read_text(), base)

    def test_off_even_if_active_is_broken(self):
        self.install()
        self.invoke(self.cli, "on")
        self.active.unlink()
        self.invoke(self.cli, "off")
        self.assertEqual(self.config.read_text(), BASE)
        self.invoke(self.cli, "on", fail=True)
        self.assertEqual(self.config.read_text(), BASE)
