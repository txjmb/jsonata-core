"""Console-script entry point for the `jsonatapy` CLI.

Runs evaluate mode; `jsonatapy mcp`, the removed MCP server's subcommand,
prints a removal notice. See study/cli_spec.md for the full contract.
"""

from __future__ import annotations

import sys

from ._cli.run import run


def _mcp_removed() -> int:
    # The MCP server and the `mcp` extra were removed; keep the old
    # subcommand name answering with a pointer instead of evaluating `mcp`
    # against stdin, which would look like a hang.
    print(
        "error: the jsonatapy MCP server has been removed. Agents can run the\n"
        "jsonatapy CLI directly, e.g. jsonatapy '<expression>' input.json",
        file=sys.stderr,
    )
    return 2


def main() -> int:
    argv = sys.argv[1:]
    if argv[:1] == ["mcp"]:
        return _mcp_removed()
    return run(argv)


if __name__ == "__main__":
    sys.exit(main())
