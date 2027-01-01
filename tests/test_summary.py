"""Run with python3 -m unittest discover -s tests."""
import io
import json
import runpy
import sqlite3
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


class SummaryTest(unittest.TestCase):
    def session_db(self):
        db = sqlite3.connect(":memory:")
        db.executescript("""
            CREATE TABLE session_v2(id,parent_id,title,directory,model,agent,time_updated,
                time_busy,time_idle,time_suspended,time_archived,idle_outcome);
            INSERT INTO session_v2(id,parent_id,title,time_updated,time_busy,idle_outcome) VALUES
                ('main',NULL,'Filtro',1,2,NULL),('child','main','Verifica',2,0,'failed'),
                ('other',NULL,'Estranea',3,0,NULL);
            CREATE TABLE session_message(id,session_id,seq,type,data);
            INSERT INTO session_message VALUES
                (1,'main',1,'user','{"text":"Filtra per data"}'),
                (2,'main',2,'assistant','{}'),(3,'child',1,'assistant','{}'),
                (4,'other',1,'user','{"text":"Escluso"}');
            CREATE TABLE session_part(message_id,ordinal,type,data,time_updated);
            INSERT INTO session_part VALUES
                (2,1,'text','{"text":"Uso UTC per confrontare le date"}',1),
                (2,2,'reasoning','{"text":"Escluso"}',2),
                (3,1,'tool','{"name":"bash","state":{"input":{"description":"Test UTC"},
                    "status":"error","content":"Escluso"}}',3);
        """)
        return db

    def test_summary_is_local_even_with_model_configured(self):
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with tempfile.TemporaryDirectory() as folder, \
             patch.dict("os.environ", {"HOME": folder, "APPIMAGE": str(Path(folder)/"router.AppImage")}), \
             patch("sqlite3.connect", return_value=self.session_db()), \
             patch("urllib.request.urlopen") as send, patch("subprocess.run") as run, \
             patch.object(sys, "argv", ["sessions.py", "--summary", "main"]), \
             patch("builtins.print") as display:
            (Path(folder)/".env").write_text("OPENROUTER_MODEL=demo/test\nOPENROUTER_API_KEY=test\n")
            runpy.run_path(str(script), run_name="__main__")
            send.assert_not_called()
            run.assert_not_called()
            self.assertEqual(display.call_count, 1)
            text = display.call_args.args[0]
            self.assertIn("Richiesta · Filtra per data", text)
            self.assertIn("Subagente · Verifica", text)
            self.assertNotIn("Escluso", text)

    def test_openrouter_uses_key_next_to_appimage(self):
        self.check_openrouter("console-openrouter/nvidia/nemotron-3.5-lightning:free", "")

    def test_env_model_overrides_search(self):
        self.check_openrouter("opencode/other", "nvidia/nemotron-3.5-lightning:free")

    def test_env_fallback_when_appimage_dir_has_none(self):
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with tempfile.TemporaryDirectory() as folder, \
             patch.dict("os.environ", {
                 "HOME": folder,
                 "APPIMAGE": str(Path(folder)/"images/router.AppImage"),
                 "OC_ROUTER_ENV": str(Path(folder)/"repo/.env"),
             }), \
             patch("sqlite3.connect", return_value=self.session_db()), \
             patch("urllib.request.urlopen") as send, patch("subprocess.run") as run, \
             patch.object(sys, "argv", ["sessions.py", "--analyze", "main", "opencode/other", "opencode"]), \
             patch("builtins.print") as display:
            (Path(folder)/"repo").mkdir()
            (Path(folder)/"repo/.env").write_text(
                "OPENROUTER_API_KEY=test-key\nOPENROUTER_MODEL=nvidia/demo:free\n")
            send.return_value.__enter__.return_value = io.StringIO(
                '{"choices":[{"message":{"content":"Sintesi"}}]}')
            runpy.run_path(str(script), run_name="__main__")
            display.assert_any_call(".env · openrouter/nvidia/demo:free")
            self.assertEqual(display.call_args.args, ("Sintesi",))
            run.assert_not_called()
        payload = json.loads(send.call_args.args[0].data)
        self.assertEqual(payload["model"], "nvidia/demo:free")

    def check_openrouter(self, model, override):
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with tempfile.TemporaryDirectory() as folder, \
             patch.dict("os.environ", {"HOME": folder, "APPIMAGE": str(Path(folder)/"router.AppImage")}), \
             patch("sqlite3.connect", return_value=self.session_db()), \
             patch("urllib.request.urlopen") as send, patch("subprocess.run") as run, \
             patch.object(sys, "argv", ["sessions.py", "--analyze", "main", model, "opencode"]), \
             patch("builtins.print") as display:
            (Path(folder)/".env").write_text(
                f"OPENROUTER_API_KEY=test-key\nOPENROUTER_MODEL={override}\n")
            send.return_value.__enter__.return_value = io.StringIO(
                '{"choices":[{"message":{"content":"Sintesi"}}]}')
            runpy.run_path(str(script), run_name="__main__")
            source = ".env" if override else "Search"
            selected = f"openrouter/{override}" if override else model
            display.assert_any_call(f"{source} · {selected}")
            display.assert_any_call("Sintesi")
            run.assert_not_called()
        request = send.call_args.args[0]
        self.assertEqual(request.get_header("Authorization"), "Bearer test-key")
        payload = json.loads(request.data)
        self.assertEqual(payload["model"], "nvidia/nemotron-3.5-lightning:free")
        self.assertIn("Filtra per data", payload["messages"][1]["content"])
        self.assertNotIn("test-key", request.data.decode())

    def test_selected_model_and_session_scope(self):
        db = self.session_db()
        model = "provider/team/search:free"
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with tempfile.TemporaryDirectory() as folder, \
             patch.dict("os.environ", {"HOME": folder, "APPIMAGE": str(Path(folder)/"router.AppImage")}), \
             patch("sqlite3.connect", return_value=db), patch("subprocess.run") as run, \
             patch.object(sys, "argv", ["sessions.py", "--analyze", "main", model, "opencode"]), \
             patch("builtins.print") as display:
            run.return_value.returncode = 0
            run.return_value.stdout = "Sintesi"
            runpy.run_path(str(script), run_name="__main__")
            display.assert_any_call("Sintesi")
            local = display.call_args_list[0]
            self.assertTrue(local.kwargs["flush"])
            lines = local.args[0].split("\x1e")
            self.assertIn("Subagente · Verifica · errore · bash · Test UTC (errore)", lines)
            self.assertIn("Richiesta · Filtra per data", lines)
            self.assertIn("Risposta · Uso UTC per confrontare le date", lines)
            self.assertNotIn("Escluso", local.args[0])
            self.assertEqual(display.call_args.args, ("Sintesi",))
        args = run.call_args.args[0]
        self.assertEqual(args[args.index("--model")+1], model)
        self.assertNotIn("--session", args)
        prompt = run.call_args.kwargs["input"]
        for expected in ("Filtra per data", "Uso UTC", "in corso", "Subagente · Verifica",
                         "Test UTC · error", "Approccio seguito", "Logica"):
            self.assertIn(expected, prompt)
        self.assertNotIn("Escluso", prompt)

    def test_local_summary_precedes_model_failure(self):
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with tempfile.TemporaryDirectory() as folder, \
             patch.dict("os.environ", {"HOME": folder, "APPIMAGE": str(Path(folder)/"router.AppImage")}), \
             patch("sqlite3.connect", return_value=self.session_db()), \
             patch.object(sys, "argv", ["sessions.py", "--analyze", "main", "", "opencode"]), \
             patch("builtins.print") as display:
            with self.assertRaisesRegex(SystemExit, "slot Search"):
                runpy.run_path(str(script), run_name="__main__")
            self.assertEqual(display.call_count, 1)
            self.assertIn("Filtra per data", display.call_args.args[0])
            self.assertTrue(display.call_args.kwargs["flush"])
