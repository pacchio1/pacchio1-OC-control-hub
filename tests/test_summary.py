"""Run with python3 -m unittest discover -s tests."""
import runpy
import sqlite3
import sys
import unittest
from pathlib import Path
from unittest.mock import patch


class SummaryTest(unittest.TestCase):
    def test_selected_model_and_session_scope(self):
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
        model = "provider/team/search:free"
        script = Path(__file__).resolve().parents[1]/"src/sessions.py"
        with patch("sqlite3.connect", return_value=db), patch("subprocess.run") as run, \
             patch.object(sys, "argv", ["sessions.py", "--summary", "main", model, "opencode"]), \
             patch("builtins.print") as display:
            run.return_value.returncode = 0
            run.return_value.stdout = "Sintesi"
            runpy.run_path(str(script), run_name="__main__")
            display.assert_any_call("Sintesi")
            self.assertIn("Verifica · errore · bash · Test UTC (errore)", display.call_args.args)
        args = run.call_args.args[0]
        self.assertEqual(args[args.index("--model")+1], model)
        self.assertNotIn("--session", args)
        prompt = run.call_args.kwargs["input"]
        for expected in ("Filtra per data", "Uso UTC", "in corso", "Subagente · Verifica",
                         "Test UTC · error", "Logica"):
            self.assertIn(expected, prompt)
        self.assertNotIn("Escluso", prompt)
