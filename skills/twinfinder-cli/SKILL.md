---
name: twinfinder-cli
description: Find and clean up duplicate files, similar images, videos and music, empty files and folders, big files, temporary files, broken files, wrong extensions, bad file names, invalid symlinks and EXIF data on the user's disks with twinfinder_cli. Use when the user asks to free disk space, deduplicate photos or downloads, find what takes space, or clean folders, on Windows.
---

# twinfinder_cli

`twinfinder_cli` is the command line of TwinFinder, a fork of Czkawka. It scans folders and reports or removes unneeded files. Run it yourself and read its JSON output; never parse its text output.

## Setup

- Find the binary: `where twinfinder_cli` (PowerShell: `Get-Command twinfinder_cli`). If it is missing, ask the user where it is. Czkawka's own releases have no `--json` and no `mcp`; build a version that has them from https://github.com/sm18lr88/TwinFinder with `cargo build --release --bin twinfinder_cli`.
- `twinfinder_cli --help` lists the tools, `twinfinder_cli <tool> --help` lists every option with its long help.
- If your client supports MCP, `twinfinder_cli mcp` serves the same tools over stdio (see the end of this file).

## Always

1. Pass absolute Windows paths: `-d "C:\Users\me\Pictures" -d "D:\Backup"`. Quote paths with spaces.
2. Add `--json -W`: stdout is then exactly one JSON document, and the exit code is 0 when files are found (without `-W` it is 11).
3. Scan first, show the user what was found (count, total size, a few examples), and ask before removing anything.
4. Before a real removal run the same command with `-Q` (dry run): `messages.messages` then lists every `Would delete: "<path>"`. Show that list, and after the user agrees repeat the command without `-Q`; the real run does not list the removed files again. Prefer `-y` (move to the Recycle Bin) over permanent deletion. `bad-names` takes `-Q` too: its `results` list each `new_name`. `ext`, `exif-remover` and `video-optimizer` have no dry run; preview them by running without the `--fix-...` flag.
5. Keep the user's protected folders safe: pass them as reference folders with `-r` (only `dup`, `image`, `video`, `music`); files in them are never removed.

## Output

```json
{"found_any_items": true, "results": ..., "messages": {"critical": null, "messages": [], "warnings": [], "errors": []}}
```

- `results` depends on the tool. File entries always have `path`, `size` (bytes) and `modified_date` (Unix seconds).
  - `dup` with the default `-s HASH`: an object keyed by file size; each value is a list of groups, each group a list of identical files (with `hash`).
  - `image`, `video`, `music`: a list of groups of similar files.
  - The other tools: a flat list of entries.
- Big scans produce big results. Use `-C "%TEMP%\twinfinder.json" -N --json`: the file keeps all results, stdout only the summary. Read the file in parts.
- Check `messages.errors` and `messages.warnings` (unreadable folders and similar) and tell the user about them. `messages.critical` set means the scan did not run (for example when every included folder is inside a reference folder).

## Tools

| Tool | Finds | Remove with |
|------|-------|-------------|
| `dup` | duplicate files (`-s HASH` default, `NAME`, `SIZE`, `SIZE_NAME`), min size `-m` (default 8192 bytes) | `-D` keeps one file of each group: `AEN` newest, `AEO` oldest, `AEB` biggest, `AES` smallest; or deletes one: `ON` newest, `OO` oldest, `OB` biggest, `OS` smallest; `HARD` makes hard links (same drive only) |
| `image` | similar images, `-s` maximal hash difference: the default 5 is strict, use 20 to also find resized and recompressed copies | `-D` as above |
| `video` | similar videos | `-D` as above |
| `music` | same music by tags (`-z`) or content | `-D` as above |
| `empty-folders` | empty folders | `-D` (flag) |
| `empty-files` | zero-byte files | `-D` (flag) |
| `big` | biggest files (`-n` count, `-J` smallest) | `-D` (flag) |
| `temp` | temporary files | `-D` (flag) |
| `broken` | broken archives, images, audio, PDF | `-D` (flag) |
| `symlinks` | invalid symlinks | `-D` (flag) |
| `ext` | files whose extension does not match the content | `--fix-extensions` renames them |
| `bad-names` | problematic names | `--fix-names` renames them |
| `exif-remover` | images with EXIF tags | `--fix-exif` rewrites them |
| `disk-usage` | what takes the space, per folder | read only |
| `video-optimizer transcode` / `crop` | videos to re-encode or crop; put common options before the mode: `video-optimizer -d <dir> --json -W crop` | `--fix-videos` |

Common options: `-e` excluded folders, `-E` excluded wildcards (`*\node_modules\*`, the `$TRASH` macro), `-x` allowed extensions (macros `IMAGE`, `VIDEO`, `MUSIC`, `TEXT`), `-P` excluded extensions, `-R` not recursive, `-H` no cache.

## Examples

```powershell
# Duplicates in two folders, summary only, everything in a file
twinfinder_cli dup -d "C:\Users\me\Downloads" -d "D:\Photos" -C "$env:TEMP\dup.json" -N --json -W

# Preview, then move to the Recycle Bin, keeping the newest file of each group and never touching D:\Photos
twinfinder_cli dup -d "C:\Users\me\Downloads" -r "D:\Photos" -D AEN -y -Q --json -W
twinfinder_cli dup -d "C:\Users\me\Downloads" -r "D:\Photos" -D AEN -y --json -W

# The 20 biggest videos
twinfinder_cli big -d "C:\Users\me" -n 20 -x VIDEO --json -W

# Empty folders, moved to the Recycle Bin after a dry run
twinfinder_cli empty-folders -d "C:\Projects" -D -y -Q --json -W
```

## MCP server

`twinfinder_cli mcp` is a Model Context Protocol server on stdin/stdout. Each tool above is an MCP tool (`dup`, `empty_folders`, `video_optimizer_transcode`, ...) whose arguments are the long option names (`{"directories": ["C:\\Users\\me\\Pictures"], "delete-method": "AEN", "dry-run": true}`), and the result is the same JSON document. Add it with `claude mcp add twinfinder -- C:\path\to\twinfinder_cli.exe mcp` or in the client's JSON config as `{"command": "C:\\path\\to\\twinfinder_cli.exe", "args": ["mcp"]}`. One scan runs at a time; cancelling the request stops it.
