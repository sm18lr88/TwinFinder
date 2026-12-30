# Decisions

## Goals

- Find and remove unnecessary files (duplicates, similar images and videos, empty files and folders, broken files, bad names, and more), fast and without spying: no internet access and no collected statistics.

## Design

- One core library (`czkawka_core`) with several frontends: CLI (automation), Krokiet (zelazo GUI, the main one) and Cedinia (touch friendly Android app). The GTK frontend Czkawka is superseded by Krokiet; 12.0 is its last release.
- Results of expensive scans are cached, so the second and further scans are much faster.
- Almost no `unsafe`, minimal runtime and build dependencies, and a portable version, so the app stays easy to run and compile on Linux, Windows, macOS, FreeBSD, x86, ARM and RISC-V.
- `uv.lock` for the Python helpers is deliberately not committed, so every dependency is pinned exactly in `misc/pyproject.toml`.
- Krokiet ends with `process::exit(0)` right after saving the settings: freeing the models and result tables of millions of entries by hand (`Rc` and `Arc` drops) took ~100 ms, and the OS releases the memory of the process anyway.
- `CHANGELOG.md` is maintained by hand by the author, never automatically.
- File Search is a flat list, not a tree: filtering by name is unambiguous, sorting and multi-selection work like in the other tools, and a plain list view stays fast with millions of entries. Folders are rows whose size is the sum of their contents.
- File Search keeps its own flat `EntryTable` instead of reusing `DiskTree`: it needs modification time and cheap full paths per entry, and the tree is shaped for charts. Only the file categories, extension tables and scan helpers are shared with Disk Usage.
- Frontends do not build a finished row for every entry of a big table, only the visible ones, from the full list and a list of filtered indices, so memory and start time do not grow with the number of entries. The filter and sort run in core (rayon) off the UI thread.
- Krokiet and cedinia do not share a GUI helper crate (it would complicate packaging) and core never depends on a GUI toolkit, so each frontend has its own thin model over the same core API.
- Deleting in File Search never touches entries hidden by the filter, and a selected folder swallows the selected entries inside it, so one confirmation always describes exactly what will be removed.
- CJK text needs a font on machines that have none, but the binaries must stay self-contained and git must stay small: release and CI builds compile the full Noto Sans CJK (SIL OFL, 19.5 MB, downloaded by `misc/download_cjk_font.sh`, never committed) into Krokiet and Cedinia with the cargo feature `bundled_cjk_font` and `CZKAWKA_CJK_FONT=<path>`. Local builds do not use the feature, so they stay small and use system fonts. Subsets were tried and did not work.
- Krokiet and Cedinia hand the bundled font to zelazo as a fallback (`font_bytes`, `krokiet/src/bundled_font.rs`), so the Latin look does not change. zelazo has no per language Han variant order (the first family of the collection wins), so Japanese and Chinese may share shapes.
- The video optimizer encodes with `vidia` (software, pure Rust) and has no custom command and no hardware encoder choice: nothing calls an external program.
- AI agents use the real CLI, not a wrapper: `twinfinder_cli --json` for agents that run commands, `twinfinder_cli mcp` for MCP clients, and `skills/twinfinder-cli/SKILL.md` to teach them. A CLI-Anything style Python harness was not written, because it would only re-wrap the existing CLI (CLI-Anything's own first rule is to call the real software); its CLI-Hub registry takes existing CLIs with a skill.
- The MCP server is hand written on `serde_json` and `crossbeam-channel` (newline-delimited JSON-RPC over stdio, tools only) instead of an MCP SDK: the SDKs pull in an async runtime for a synchronous CLI, against the goal of minimal dependencies. Its tools are generated from the clap definitions, so a new CLI option is an MCP argument without any MCP code change.
- The fork is called TwinFinder in everything a user sees: windows, executables, MCP server, skill, settings and cache folder (`TwinFinder`), and the names of files the app writes (`*.twinfinder_cleaned_exif.*`). Crate, folder and type names (`czkawka_core`, `krokiet`), the `CZKAWKA_*` environment variables, `CHANGELOG.md`, the licenses and the unused GTK and Android frontends keep the original names, so changes of the original can still be merged.
