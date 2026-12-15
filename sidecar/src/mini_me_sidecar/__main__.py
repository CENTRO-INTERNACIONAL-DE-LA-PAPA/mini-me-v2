"""`python -I -m mini_me_sidecar`: the sidecar started by the Rust core."""

import sys

from mini_me_sidecar.stdio import reserve_stdout

USAGE = """usage: python -I -m mini_me_sidecar

Speaks the Mini-Me link protocol on standard input and output. Started by the Rust core.
"""


def main() -> None:
    args = sys.argv[1:]
    if "--help" in args or "-h" in args:
        sys.stdout.write(USAGE)
        return

    link_out = reserve_stdout()
    # Imported once stdout is reserved, so output printed while modules load cannot reach the link.
    from mini_me_sidecar.app import run

    run(link_out)


if __name__ == "__main__":
    main()
