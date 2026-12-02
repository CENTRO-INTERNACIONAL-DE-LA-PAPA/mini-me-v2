import json
import subprocess
import sys
from pathlib import Path

RUNNER = Path(__file__).parents[2] / "src-tauri" / "runner" / "run_code.py"

ATTEMPT = """
def attempt(label, action):
    try:
        action()
        print(label, "allowed")
    except PermissionError:
        print(label, "refused")
"""


def run_code(tmp_path: Path, code: str) -> list[str]:
    home, data = tmp_path / "home", tmp_path / "data"
    folder = data / "project" / "sandboxes" / "run"
    (folder / "input").mkdir(parents=True)
    (folder / "output").mkdir()
    home.mkdir()
    (home / "secret.txt").write_text("secret")
    (data / "project" / "trial.csv").write_text("yield\n1\n")
    (folder / "input" / "trial.csv").write_text("yield\n1\n")
    (folder / "run.py").write_text(ATTEMPT + code, encoding="utf-8")
    subprocess.run([sys.executable, "-I", RUNNER, home, data], cwd=folder, check=True)
    result = json.loads((folder / "result.json").read_text(encoding="utf-8"))
    assert result["error"] is None, result["error"]
    return result["printed"].splitlines()


def test_no_network(tmp_path):
    code = 'import socket\nattempt("connect", lambda: socket.create_connection(("127.0.0.1", 9)))\n'
    assert run_code(tmp_path, code) == ["connect refused"]


def test_no_other_programs(tmp_path):
    code = (
        "import os, subprocess\n"
        'attempt("subprocess", lambda: subprocess.run([sys.executable, "-c", "pass"]))\n'
        'attempt("system", lambda: os.system("echo hi"))\n'
    )
    assert run_code(tmp_path, "import sys\n" + code) == ["subprocess refused", "system refused"]


def test_writes_stay_in_the_run_folder(tmp_path):
    code = (
        'attempt("output", lambda: open("output/means.csv", "w").close())\n'
        'attempt("project", lambda: open("../../trial.csv", "w").close())\n'
    )
    assert run_code(tmp_path, code) == ["output allowed", "project refused"]


def test_no_reads_in_home_or_projects(tmp_path):
    code = (
        'attempt("input", lambda: open("input/trial.csv").read())\n'
        'attempt("home", lambda: open("../../../../home/secret.txt").read())\n'
        'attempt("project", lambda: open("../../trial.csv").read())\n'
    )
    assert run_code(tmp_path, code) == ["input allowed", "home refused", "project refused"]
