"""Prova un singolo eseguibile di release da una cartella vuota con un profilo isolato."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


def windows_input(process, settings):
    """Esercita l'input Win32 solo nella finestra del programma avviato dal test."""
    import ctypes
    from ctypes import wintypes

    ui = ctypes.windll.user32
    ui.FindWindowW.restype = wintypes.HWND
    for _ in range(80):
        hwnd = wintypes.HWND(ui.FindWindowW(None, "OC Router"))
        pid = wintypes.DWORD()
        if hwnd and ui.GetWindowThreadProcessId(hwnd, ctypes.byref(pid)) and pid.value == process.pid:
            break
        time.sleep(.1)
    else:
        raise AssertionError("Finestra OC Router assente")
    rect = wintypes.RECT()
    assert ui.GetClientRect(hwnd, ctypes.byref(rect))
    scale = ui.GetDpiForWindow(hwnd) / 96

    def post(msg, key, param):
        assert process.poll() is None
        assert ui.PostMessageW(hwnd, msg, key, wintypes.LPARAM(param))

    def click(x, y):
        point = round(x * scale) | (round(y * scale) << 16)
        for msg in (0x0200, 0x0201, 0x0202):  # WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP
            post(msg, int(msg == 0x0201), point)
            time.sleep(.09)
        time.sleep(.35)

    sample = "abcdefghijklmnopqrstuvwxyz0123456789"
    click(rect.right / scale - 210, 40)
    click(100, 180)
    for char in sample:
        vk = ord(char.upper())
        info = 1 | (ui.MapVirtualKeyW(vk, 0) << 16)
        post(0x0100, vk, info)  # WM_KEYDOWN
        time.sleep(.04)
        post(0x0101, vk, info | 0xC0000000)  # WM_KEYUP
        time.sleep(.04)
    click(100, 320)
    expected = f"OPENROUTER_API_KEY={sample}"
    for _ in range(40):
        if expected in settings.read_text(encoding="utf-8"):
            break
        time.sleep(.1)
    else:
        raise AssertionError("Digitazione o salvataggio della chiave di prova incompleti")
    print("OK Windows · menu, input e salvataggio")


app = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    home, folder, work = root / "home", root / "OC Router", root / "work"
    commands = home / ".opencode/bin"
    for path in (commands, folder, work):
        path.mkdir(parents=True)
    env = dict(os.environ, HOME=str(home), USERPROFILE=str(home),
               XDG_CONFIG_HOME=str(home / "config"), XDG_DATA_HOME=str(home / "data"),
               XDG_CACHE_HOME=str(home / "cache"), GSETTINGS_BACKEND="memory",
               APPIMAGE_EXTRACT_AND_RUN="1")
    for key in ("APPIMAGE", "ARGV0", "OC_ROUTER_SNAPSHOT", "OC_ROUTER_ENV", "OPENROUTER_API_KEY",
                "OPENROUTER_MODEL", "OPENCODE_DB"):
        env.pop(key, None)
    if os.name == "nt":
        cli = commands / "opencode.cmd"
        cli.write_text('@echo off\necho %1>>"%USERPROFILE%\\calls"\nexit /b 0\n')
        env["PATH"] = str(commands) + os.pathsep + os.environ["SystemRoot"] + r"\System32"
    else:
        cli = commands / "opencode"
        cli.write_text('#!/bin/sh\necho "$1" >> "$HOME/calls"\n')
        cli.chmod(0o700)
        env["PATH"] = str(commands) + os.pathsep + "/usr/bin:/bin"
    exe = folder / app.name
    shutil.copyfile(app, exe)
    exe.chmod(0o755)
    settings = folder / ".env"
    config = home / "config/opencode/opencode.jsonc"
    routing = config.parent / "routing"
    profiles = Path(__file__).resolve().parents[1] / "routing"

    def run(*args):
        return subprocess.run([exe, "--oc-tier", *args], env=env, cwd=work, check=True,
                              capture_output=True, timeout=30)

    def launch(first=False):
        process = subprocess.Popen([exe], cwd=work, env=env, start_new_session=os.name != "nt")
        try:
            for _ in range(200):
                assert process.poll() is None, "Avvio interrotto"
                if settings.is_file() and (home / "calls").is_file() and (routing / "active").exists():
                    break
                time.sleep(.1)
            else:
                raise AssertionError("Configurazione iniziale non creata")
            time.sleep(1)
            assert process.poll() is None, "L'app si è chiusa dopo l'avvio"
            if first:
                template = (profiles.parent / ".env.example").read_text(encoding="utf-8")
                assert settings.read_text(encoding="utf-8") == template
                if os.name == "nt":
                    windows_input(process, settings)
        finally:
            if process.poll() is None:
                if os.name == "nt":
                    process.terminate()
                else:
                    # Il runtime AppImage può creare un processo figlio per AppRun.
                    os.killpg(process.pid, 15)
            process.wait(timeout=10)

    launch(first=True)
    assert not (work / ".env").exists()
    if os.name != "nt":
        assert settings.stat().st_mode & 0o777 == 0o600
    for source in profiles.glob("*/*"):
        dest = routing / source.relative_to(profiles)
        assert dest.read_text().strip() == source.read_text().strip(), source
    before = config.read_bytes()
    assert b"routing/" not in before
    settings.write_text("OPENROUTER_API_KEY=sample\nOPENROUTER_MODEL=demo/model\n")
    run("on")
    run("free")
    run("set", "free", "search", "demo/custom")
    assert (routing / "free/search").read_text().strip() == "demo/custom"
    if os.name == "nt":
        assert (routing / "active").read_text() == "free"
        assert "{file:routing/free/search}" in config.read_text(encoding="utf-8")
    else:
        assert os.readlink(routing / "active") == "free"
        assert "{file:routing/active/search}" in config.read_text(encoding="utf-8")
        link = home / "oc-tier"
        link.symlink_to(exe)
        result = subprocess.run([link, "status"], cwd=work, env=env, timeout=30, check=True, capture_output=True)
        assert b"Worker ON" in result.stdout and b"demo/custom" in result.stdout
    run("off")
    assert config.read_bytes() == before
    assert (home / "calls").read_text().split().count("reload") == 4
    (home / "calls").unlink()
    launch()
    assert settings.read_text() == "OPENROUTER_API_KEY=sample\nOPENROUTER_MODEL=demo/model\n"
    assert (routing / "free/search").read_text().strip() == "demo/custom"
    assert config.read_bytes() == before
    print(f"OK {app.name} · primo avvio, .env, 18 slot, cambio profilo e modello, reload e riavvio")
