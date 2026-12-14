"""Runs model-written Python the way the app does: `src-tauri/runner/run_code.py` in a fresh
folder, with an emptied environment and the app's limits (`src-tauri/src/code_runs.rs`)."""

import json
import os
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO = Path(__file__).parents[2]
RUNNER = REPO / "src-tauri" / "runner" / "run_code.py"

TIME_LIMIT_S = 120
MAX_CODE_BYTES = 64 * 1024
MAX_INPUT_BYTES = 200 * 1024 * 1024
MAX_SAVED_FILES = 20
MAX_SAVED_BYTES = 32 * 1024 * 1024


class CodeRunRefused(Exception):
    def __init__(self, code: str, message: str) -> None:
        super().__init__(message)
        self.code = code


@dataclass
class Saved:
    name: str
    path: Path


@dataclass
class Outcome:
    printed: str
    error: dict[str, Any] | None
    saved: list[Saved] = field(default_factory=list)
    dropped: list[dict[str, str]] = field(default_factory=list)


def run_code(folder: Path, code: str, inputs: list[tuple[str, bytes]], private: Path) -> Outcome:
    """Runs `code` in `folder` with `inputs` in its `input/`. Reads under the home folder and
    under `private` are refused, except the run's own folder."""
    check_sizes(code, inputs)
    prepare(folder, code, inputs)
    status = start(folder, private)
    outcome = read_outcome(folder, status)
    keep_within_limits(outcome)
    return outcome


def check_sizes(code: str, inputs: list[tuple[str, bytes]]) -> None:
    if len(code.encode()) > MAX_CODE_BYTES:
        raise CodeRunRefused("invalid_input", "The code may be at most 64 KiB.")
    if sum(len(data) for _, data in inputs) > MAX_INPUT_BYTES:
        raise CodeRunRefused("invalid_input", "The input files may total at most 200 MiB.")


def prepare(folder: Path, code: str, inputs: list[tuple[str, bytes]]) -> None:
    (folder / "input").mkdir(parents=True)
    (folder / "output").mkdir()
    (folder / "run.py").write_text(code, encoding="utf-8")
    for name, data in inputs:
        (folder / "input" / Path(name).name).write_bytes(data)


def isolated_environment(folder: Path) -> dict[str, str]:
    """Nothing of this process's environment, so no API key, as the core does."""
    env = {name: str(folder) for name in ("HOME", "TMP", "TEMP", "TMPDIR")}
    if "SYSTEMROOT" in os.environ:
        env["SYSTEMROOT"] = os.environ["SYSTEMROOT"]
    env["LOKY_MAX_CPU_COUNT"] = "1"
    return env


def start(folder: Path, private: Path) -> int:
    command = [sys.executable, "-I", "-X", "utf8", str(RUNNER), str(Path.home()), str(private)]
    with open(folder / "stderr.txt", "wb") as stderr:
        try:
            return subprocess.run(
                command,
                cwd=folder,
                env=isolated_environment(folder),
                stdin=subprocess.DEVNULL,
                stdout=subprocess.DEVNULL,
                stderr=stderr,
                timeout=TIME_LIMIT_S,
                check=False,
            ).returncode
        except subprocess.TimeoutExpired:
            raise CodeRunRefused(
                "timed_out", f"The code ran longer than {TIME_LIMIT_S} seconds."
            ) from None


def read_outcome(folder: Path, status: int) -> Outcome:
    try:
        result = json.loads((folder / "result.json").read_text(encoding="utf-8"))
    except OSError, ValueError:
        result = {
            "printed": "",
            "error": {
                "type": "ProcessEnded",
                "message": f"The code's process ended without a result (exit code {status}).",
                "traceback": (folder / "stderr.txt").read_text(encoding="utf-8", errors="replace"),
            },
        }
    outcome = Outcome(printed=result["printed"], error=result["error"])
    output = folder / "output"
    for path in sorted(output.rglob("*")):
        name = path.relative_to(output).as_posix()
        if path.parent != output:
            if path.is_file():
                outcome.dropped.append(
                    {"name": name, "reason": "files in a subfolder of output/ are not saved"}
                )
        elif path.is_file():
            outcome.saved.append(Saved(name, path))
    return outcome


def keep_within_limits(outcome: Outcome) -> None:
    kept: list[Saved] = []
    for file in outcome.saved:
        if file.path.stat().st_size > MAX_SAVED_BYTES:
            reason = "it is larger than 32 MiB"
        elif len(kept) == MAX_SAVED_FILES:
            reason = "a run may save at most 20 files"
        else:
            kept.append(file)
            continue
        outcome.dropped.append({"name": file.name, "reason": reason})
    outcome.saved = kept
