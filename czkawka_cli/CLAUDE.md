# czkawka_cli (executable: `twinfinder_cli`)

Thin command-line wrapper around `czkawka_core`: argument parsing (clap), thread orchestration, progress rendering, result output. No scanning logic here.

- One subcommand per tool; shared options in `CommonCliItems`.
- Cancellation via Ctrl+C sets the core stop flag.
- `--json` prints one JSON document on stdout; `mcp` serves all tools to AI agents over MCP (tools generated from clap, `src/mcp/`). Keep stdout free of anything else.
- User manual: `../instructions/INSTRUCTION_CLI.md` (update it when flags change).

Read `docs/ARCHITECTURE.md` (execution model, dispatcher pattern, output formats) before larger changes. Workspace rules: `../CLAUDE.md`.
