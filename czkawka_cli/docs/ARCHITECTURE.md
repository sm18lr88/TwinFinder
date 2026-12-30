# czkawka_cli - Architecture

## Overview

`czkawka_cli` is a thin CLI wrapper around `czkawka_core`. It handles argument
parsing, thread orchestration, progress rendering, and result output. All
scanning logic lives in `czkawka_core`; this crate only wires it to the
terminal.

---

## Source Layout

```
czkawka_cli/src/
├-- main.rs       # Entry point, thread spawning, run_command + tool dispatchers
├-- commands.rs   # All clap CLI argument definitions
├-- output.rs     # Result files, text output or the --json document, CliOutput
├-- parsers.rs    # parse_* clap value-parser functions used by commands.rs
├-- progress.rs   # indicatif progress bar rendering
└-- mcp/
    ├-- mod.rs    # `mcp` subcommand: MCP server loop on stdin/stdout
    └-- tools.rs  # MCP tools generated from the clap subcommands
```

---

## Execution Model

```
main()
 ├- Parse args (clap)
 ├- Create crossbeam channel  (Sender<ProgressData>, Receiver<ProgressData>)
 ├- Create Arc<AtomicBool> stop_flag
 ├- `mcp` → mcp::serve() instead of the steps below (see MCP Server)
 ├- spawn calculation_thread → run_command dispatches to one of the tool functions
 ├- Register Ctrl+C handler → sets stop_flag = true
 ├- connect_progress(&progress_receiver)   [blocks, renders progress bar]
 └- join calculation_thread → print output → exit(11) if items found
```

The **main thread** renders progress. The **calculation thread** runs the scan.
`progress_receiver.recv()` exits naturally when the sender drops (scan ends).

---

## CLI Subcommands

Defined via `clap` derive in `commands.rs`. Top-level enum `Commands` has 14
variants:

| Subcommand        | Alias            | Purpose                                 |
|-------------------|------------------|-----------------------------------------|
| `Duplicates`      | `dup`            | Find duplicate files (hash/name/size)   |
| `EmptyFolders`    | `empty-folders`  | Find empty directories                  |
| `BiggestFiles`    | `big`            | Find biggest or smallest files          |
| `EmptyFiles`      | `empty-files`    | Find zero-byte files                    |
| `Temporary`       | `temp`           | Find temporary files                    |
| `SimilarImages`   | `image`          | Find similar images (perceptual hash)   |
| `SameMusic`       | `music`          | Find duplicate music (tags/fingerprint) |
| `InvalidSymlinks` | `symlinks`       | Find broken symlinks                    |
| `BrokenFiles`     | `broken`         | Find broken PDF/audio/image/archive     |
| `SimilarVideos`   | `video`          | Find similar videos (frame hashing)     |
| `BadExtensions`   | `ext`            | Find files with wrong extensions        |
| `BadNames`        | `bad-names`      | Find problematic file names             |
| `VideoOptimizer`  | `video-optimizer`| Transcode or crop videos                |
| `ExifRemover`     | `exif-remover`   | Remove EXIF metadata from images        |
| `Mcp`             | `mcp`            | MCP server for AI agents (no scan)      |

### `CommonCliItems` (shared by every subcommand)

- `-d` directories (required)
- `-e` excluded directories
- `-E` excluded items (glob patterns, e.g. `*/.*`)
- `-x` allowed extensions (supports macros: `IMAGE`, `VIDEO`, `MUSIC`, `TEXT`)
- `-P` excluded extensions
- `-R` disable recursive search
- `-X` (unix only) exclude other filesystems
- `-f` save text results to file
- `-C` save compact JSON results to file
- `--pretty-file-to-save` (`-p`) save pretty JSON results to file
- `-N` / `-M` suppress result/message output
- `--json` print one JSON document to stdout instead of text
- `-W` suppress non-zero exit code when items found
- `-T` thread count (0 = all CPUs)
- `-H` disable cache

### Delete methods

**`DMethod`** (for similarity-grouping tools): `-D NONE|AEN|AEO|ON|OO|AEB|AES|OB|OS|HARD`
**`SDMethod`** (for simple tools): `-D` delete flag, `-Q` dry-run, `-y` move-to-trash

---

## Tool Dispatcher Pattern

Every one of the 14 dispatch functions follows the same structure:

```rust
fn tool_name(args: ToolArgs, stop_flag: &Arc<AtomicBool>, progress_sender: &Sender<ProgressData>) -> CliOutput {
    // 1. Destructure args
    // 2. Build tool-specific parameter struct
    let mut tool = ToolType::new(params);
    // 3. Apply common settings (paths, extensions, cache, threads)
    set_common_settings(&mut tool, &common_cli_items, reference_directories);
    // 4. Apply tool-specific settings (file sizes, delete method, etc.)
    // 5. Run scan
    tool.search(stop_flag, Some(progress_sender));
    // 6. Optionally run fix (rename/delete/etc.)
    // 7. Collect and return output
    save_and_write_results_to_writer(&tool, &common_cli_items)
}
```

`set_common_settings` applies paths, recursion, extensions, cache flags, and
thread count via the `AllTraits` bound.

---

## Progress Rendering (`progress.rs`)

`connect_progress(&progress_receiver)` loops on `progress_receiver.recv()` and
renders via indicatif:

- **Spinner** while collecting files or loading/saving cache.
- **Linear bar** `[=>  ]` once the total entry or byte count is known.

The stage label (e.g. "Calculating hashes", "Reading tags") is derived from the
`CurrentStage` enum on each `ProgressData` message.

---

## Result Output

`save_and_write_results_to_writer` (`output.rs`) writes three optional file
formats (text, compact JSON, pretty JSON) and buffers stdout output, which is
printed after the thread join. With `--json` the stdout output is one document
`{"found_any_items", "results", "messages"}`: `results` comes from
`PrintResults::write_results_as_json` (the same JSON as `-C`), `messages` is the
serialized `Messages`, and `-N` / `-M` make them `null`. The
`CliOutput.found_any_files` flag drives the exit code:

- `exit(11)` when items are found (and `-W` is not set) - useful in scripts.
- `exit(0)` otherwise.

---

## MCP Server (`mcp/`)

`twinfinder_cli mcp` serves every scan to AI agents over the Model Context
Protocol: newline-delimited JSON-RPC 2.0 on stdin/stdout, protocol versions
2024-11-05 to 2025-11-25, capability `tools` only.

- **Tools from clap** (`tools.rs`): every leaf subcommand of `Args::command()`
  except `completions` and `mcp` is a tool (`video-optimizer transcode` becomes
  `video_optimizer_transcode`). Each visible long option is a property of the
  input schema (flag → boolean, `Append`/delimited → array, numeric value
  parser → integer/number, possible values → enum, help → description,
  required → required). A call is turned back into `--long=value` arguments and
  parsed by `Args::try_parse_from`, so validation and defaults are the CLI's.
  `--json` is always added; `thread-number` and `ignore-error-code-on-found`
  are not offered.
- **Threads** (`mod.rs`): a reader thread forwards stdin lines; the main thread
  owns stdout and the state. A `tools/call` starts `run_command` on a worker
  thread (`catch_unwind`, a panic becomes an `isError` result). While it runs
  the main thread answers `ping`, queues other requests, turns `ProgressData`
  into `notifications/progress` (only growing values, for a `progressToken`)
  and sets the stop flag on `notifications/cancelled` (no response is sent for
  a cancelled request). Closing stdin stops the scan and ends the server.
- **Errors**: malformed JSON → -32700, unknown method → -32601, unknown tool →
  -32602; wrong arguments and clap errors → a tool result with `isError`.
- The rayon global pool can be built once, so `set_common_settings` sets the
  number of threads only for the first scan of the process.
- Debug builds print `DebugPrint` dumps to stderr, never to stdout.

---

## Cancellation

`Arc<AtomicBool>` (SeqCst ordering) is shared between the Ctrl+C signal handler
and the calculation thread. The tools in `czkawka_core` poll it during scanning
and stop gracefully when it is `true`.

---

## Key Dependencies

| Crate              | Purpose                          |
|--------------------|----------------------------------|
| `clap` 4.5         | CLI parsing (derive API)         |
| `indicatif` 0.18   | Progress bars                    |
| `crossbeam-channel`| Unbounded channel for progress   |
| `ctrlc` 3.4        | SIGINT / Ctrl+C handling         |
| `humansize` 2.1    | Human-readable byte sizes        |
| `serde_json`       | `--json` document, MCP messages  |
| `czkawka_core`     | All scanning logic               |

### Optional features (forwarded to `czkawka_core`)

- `xdg_portal_trash` - FlatPak-compatible trash (XDG portal)
