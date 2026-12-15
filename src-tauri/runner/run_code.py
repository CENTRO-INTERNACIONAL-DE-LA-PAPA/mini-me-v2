"""Runs `run.py` in the working folder under a guard and writes `result.json` beside it.

The guard is an audit hook: it stops careless code, not hostile code, since a native extension's
own calls are never audited. Usage: `run_code.py <home> <data-folder> [packages]`.
"""

import io
import json
import os
import sys
import traceback
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

NETWORK = {"socket.connect", "socket.bind", "socket.getaddrinfo", "socket.sendto", "socket.sendmsg"}
PROCESSES = {
    "subprocess.Popen",
    "os.system",
    "os.exec",
    "os.spawn",
    "os.posix_spawn",
    "os.fork",
    "os.forkpty",
    "os.startfile",
}
READS = {"os.listdir", "os.scandir", "os.chdir", "glob.glob"}
WRITES = {
    "os.remove",
    "os.rmdir",
    "os.mkdir",
    "os.chmod",
    "os.chown",
    "os.truncate",
    "os.utime",
    "shutil.rmtree",
    "shutil.copymode",
    "shutil.copystat",
}
TWO_PATH_WRITES = {
    "os.rename",
    "os.link",
    "os.symlink",
    "shutil.copyfile",
    "shutil.copytree",
    "shutil.move",
}
WRITE_FLAGS = os.O_WRONLY | os.O_RDWR | os.O_CREAT | os.O_APPEND | os.O_TRUNC


class Guard:
    def __init__(self, folder: Path, readable: list[Path], private: list[Path]):
        self.folder = folder
        self.readable = readable
        self.private = private
        self.busy = False

    def __call__(self, event: str, args: tuple) -> None:
        if self.busy:
            return
        self.busy = True
        try:
            self.check(event, args)
        finally:
            self.busy = False

    def check(self, event: str, args: tuple) -> None:
        if event in NETWORK:
            refuse("network access is not allowed")
        if event in PROCESSES:
            refuse("starting other programs is not allowed")
        if event == "open":
            path, mode, flags = args
            writes = any(c in (mode or "") for c in "wax+") or bool((flags or 0) & WRITE_FLAGS)
            self.allow(path, writes)
        elif event in READS:
            self.allow(args[0], writes=False)
        elif event in WRITES:
            self.allow(args[0], writes=True)
        elif event in TWO_PATH_WRITES:
            self.allow(args[0], writes=False)
            self.allow(args[1], writes=True)

    def allow(self, path, writes: bool) -> None:
        if path is None or isinstance(path, int):
            return
        resolved = Path(os.path.realpath(os.fsdecode(path)))
        if resolved.is_relative_to(self.folder):
            return
        if not writes and any(resolved.is_relative_to(root) for root in self.readable):
            return
        if not writes and not any(resolved.is_relative_to(root) for root in self.private):
            return
        refuse(f"'{os.fsdecode(path)}' is outside this run's folder")


def refuse(reason: str):
    raise PermissionError(f"Mini-Me's guard: {reason}")


def resolved(paths) -> list[Path]:
    return [Path(os.path.realpath(path)) for path in paths if path]


def run(code: str) -> dict:
    printed = io.StringIO()
    error = None
    with redirect_stdout(printed), redirect_stderr(printed):
        try:
            # The model's code runs here, limited by the guard `main` installs first.
            exec(compile(code, "run.py", "exec"), {"__name__": "__main__"})
        except BaseException as exc:
            error = {
                "type": type(exc).__name__,
                "message": str(exc),
                "traceback": "".join(traceback.format_exception(exc)),
            }
    return {"printed": printed.getvalue(), "error": error}


def main() -> None:
    home, data_folder = sys.argv[1:3]
    if len(sys.argv) > 3:
        sys.path.insert(0, sys.argv[3])
    folder = Path(os.path.realpath(os.getcwd()))
    code = (folder / "run.py").read_text(encoding="utf-8")
    with open(folder / "result.json", "w", encoding="utf-8") as result_file:
        readable = resolved({sys.prefix, sys.base_prefix, *sys.path})
        sys.addaudithook(Guard(folder, readable, resolved([home, data_folder])))
        json.dump(run(code), result_file)


if __name__ == "__main__":
    main()
