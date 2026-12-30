//! `twinfinder_cli mcp`: a Model Context Protocol server on stdin/stdout (newline-delimited JSON-RPC 2.0) that
//! offers every scan as a tool. One scan runs at a time on a worker thread while the main thread keeps reading
//! input: it answers `ping`, queues other requests, forwards progress as `notifications/progress` and stops the
//! scan on `notifications/cancelled`. Only the main thread writes stdout, which carries protocol messages only.

mod tools;

use std::{
    any::Any,
    collections::VecDeque,
    io::{self, BufRead, Write},
    panic::{self, AssertUnwindSafe},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use clap::{CommandFactory, Parser};
use crossbeam_channel::{Receiver, RecvError, never, select, unbounded};
use czkawka_core::{
    CZKAWKA_VERSION,
    common::{consts::DEFAULT_THREAD_SIZE, progress_data::ProgressData},
};
use log::{error, info};
use serde_json::{Map, Value, json};
use tools::Tool;

use crate::{commands::Args, output::CliOutput, run_command};

const LATEST_PROTOCOL_VERSION: &str = "2025-11-25";
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 4] = [LATEST_PROTOCOL_VERSION, "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "TwinFinder finds duplicate, similar, empty, broken, big, temporary and badly named files. \
Each tool runs one scan, the same as `twinfinder_cli <tool> --json`, and returns {found_any_items, results, messages}. \
Pass absolute Windows paths in `directories`. Scans only report: files are deleted, moved to the trash, renamed, \
hard linked or rewritten only when a delete or fix argument is set (`delete-method`, `delete-files`, `fix-names`, \
`fix-extensions`, `fix-exif`, `fix-videos`), so preview first and ask the user before changing anything: set `dry-run` where the tool has it, otherwise make \
the same call without the fix argument. \
Results of big scans are big: set `compact-file-to-save` and `do-not-print-results` to get only the summary. \
One scan runs at a time; cancelling the request stops it.";

type ScanResult = thread::Result<CliOutput>;

struct RunningScan {
    id: Value,
    stop_flag: Arc<AtomicBool>,
    progress_token: Option<Value>,
    progress: Receiver<ProgressData>,
    done: Receiver<ScanResult>,
    last_progress: i32,
    cancelled: bool,
}

struct Server {
    tools: Vec<Tool>,
    queue: VecDeque<Value>,
    running: Option<RunningScan>,
}

pub(crate) fn serve() {
    let mut lines = spawn_stdin_reader();
    let mut server = Server {
        tools: tools::tools(&Args::command()),
        queue: VecDeque::new(),
        running: None,
    };
    info!("MCP server started with {} tools", server.tools.len());

    let mut stdin_open = true;
    loop {
        if server.running.is_none() {
            if let Some(message) = server.queue.pop_front() {
                server.handle(message);
                continue;
            }
            if !stdin_open {
                break;
            }
        }

        let (progress, done) = server
            .running
            .as_ref()
            .map_or_else(|| (never(), never()), |r| (r.progress.clone(), r.done.clone()));
        select! {
            recv(lines) -> line => {
                if let Ok(line) = line {
                    server.receive(&line);
                } else {
                    info!("MCP input closed");
                    stdin_open = false;
                    lines = never();
                    server.queue.clear();
                    if let Some(running) = &server.running {
                        running.stop_flag.store(true, Ordering::SeqCst);
                    }
                }
            },
            recv(progress) -> data => {
                if let Ok(data) = data {
                    server.report_progress(data);
                }
            },
            recv(done) -> result => server.finish(result),
        }
    }
}

/// Lines are bytes, so invalid UTF-8 becomes a JSON-RPC parse error instead of ending the session.
fn spawn_stdin_reader() -> Receiver<Vec<u8>> {
    let (sender, receiver) = unbounded();
    thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            match stdin.read_until(b'\n', &mut line) {
                Ok(0) => break,
                Ok(_) => {
                    if sender.send(line).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    error!("Failed to read MCP input: {e}");
                    break;
                }
            }
        }
    });
    receiver
}

impl Server {
    fn receive(&mut self, line: &[u8]) {
        if line.trim_ascii().is_empty() {
            return;
        }
        let message: Value = match serde_json::from_slice(line) {
            Ok(message) => message,
            Err(e) => {
                send(&error_response(Value::Null, PARSE_ERROR, &format!("Parse error: {e}")));
                return;
            }
        };
        if self.running.is_none() {
            self.handle(message);
            return;
        }
        match message.get("method").and_then(Value::as_str) {
            Some("notifications/cancelled") => self.cancel(&message),
            Some("ping") => self.handle(message),
            _ => self.queue.push_back(message),
        }
    }

    fn handle(&mut self, message: Value) {
        let Value::Object(mut message) = message else {
            send(&error_response(
                Value::Null,
                INVALID_REQUEST,
                "A message must be a JSON object",
            ));
            return;
        };
        let id = message.remove("id");
        let Some(Value::String(method)) = message.remove("method") else {
            // Responses to requests this server never sends are ignored.
            if let Some(id) = id
                && !message.contains_key("result")
                && !message.contains_key("error")
            {
                send(&error_response(id, INVALID_REQUEST, "Missing method"));
            }
            return;
        };
        let params = message.remove("params").unwrap_or(Value::Null);
        let Some(id) = id else {
            // Notifications get no response; `notifications/cancelled` only matters while a scan runs.
            return;
        };

        match method.as_str() {
            "initialize" => send(&response(id, initialize_result(&params))),
            "ping" => send(&response(id, json!({}))),
            "tools/list" => {
                let tools: Vec<&Value> = self.tools.iter().map(|t| &t.definition).collect();
                send(&response(id, json!({ "tools": tools })));
            }
            "tools/call" => self.call_tool(id, &params),
            _ => send(&error_response(
                id,
                METHOD_NOT_FOUND,
                &format!("Method not found: {method}"),
            )),
        }
    }

    fn call_tool(&mut self, id: Value, params: &Value) {
        let name = params.get("name").and_then(Value::as_str).unwrap_or_default();
        let Some(tool) = self.tools.iter().find(|t| t.name == name) else {
            send(&error_response(id, INVALID_PARAMS, &format!("Unknown tool: {name}")));
            return;
        };
        let empty = Map::new();
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => &empty,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => {
                send(&response(
                    id,
                    tool_result("Arguments must be an object".to_string(), true),
                ));
                return;
            }
        };
        let parsed = tool
            .command_line(arguments)
            .and_then(|command_line| Args::try_parse_from(command_line).map_err(|e| e.to_string()));
        let command = match parsed {
            Ok(args) => args.command,
            Err(e) => {
                send(&response(id, tool_result(e, true)));
                return;
            }
        };

        let (progress_sender, progress) = unbounded();
        let (done_sender, done) = unbounded();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let scan_stop_flag = stop_flag.clone();
        let spawned = thread::Builder::new().stack_size(DEFAULT_THREAD_SIZE).spawn(move || {
            let result = panic::catch_unwind(AssertUnwindSafe(|| {
                run_command(command, &scan_stop_flag, &progress_sender)
            }));
            drop(progress_sender);
            if done_sender.send(result).is_err() {
                error!("MCP server stopped waiting for the scan result");
            }
        });
        if let Err(e) = spawned {
            send(&response(
                id,
                tool_result(format!("Failed to start the scan: {e}"), true),
            ));
            return;
        }

        self.running = Some(RunningScan {
            id,
            stop_flag,
            progress_token: params.get("_meta").and_then(|m| m.get("progressToken")).cloned(),
            progress,
            done,
            last_progress: -1,
            cancelled: false,
        });
    }

    fn cancel(&mut self, message: &Value) {
        let Some(request_id) = message.get("params").and_then(|p| p.get("requestId")) else {
            return;
        };
        if let Some(running) = &mut self.running
            && &running.id == request_id
        {
            info!("Cancelling scan {request_id}");
            running.cancelled = true;
            running.stop_flag.store(true, Ordering::SeqCst);
            return;
        }
        self.queue.retain(|queued| queued.get("id") != Some(request_id));
    }

    /// MCP requires progress to grow with every notification, so repeated or lower values are skipped.
    fn report_progress(&mut self, data: ProgressData) {
        let Some(running) = &mut self.running else { return };
        let Some(token) = &running.progress_token else { return };
        let display = data.to_display();
        let progress = if display.all_progress >= 0 {
            display.all_progress
        } else {
            display.current_progress.unwrap_or(0)
        };
        if progress <= running.last_progress {
            return;
        }
        running.last_progress = progress;
        send(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/progress",
            "params": { "progressToken": token, "progress": progress, "total": 100, "message": display.label },
        }));
    }

    fn finish(&mut self, result: Result<ScanResult, RecvError>) {
        let Some(running) = self.running.take() else { return };
        if running.cancelled {
            // A cancelled request gets no response.
            return;
        }
        let result = match result {
            Ok(Ok(output)) => tool_result(output.output, false),
            Ok(Err(panic)) => tool_result(format!("The scan crashed: {}", panic_message(panic.as_ref())), true),
            Err(RecvError) => tool_result("The scan ended without a result".to_string(), true),
        };
        send(&response(running.id, result));
    }
}

fn initialize_result(params: &Value) -> Value {
    let version = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|v| SUPPORTED_PROTOCOL_VERSIONS.contains(v))
        .unwrap_or(LATEST_PROTOCOL_VERSION);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "twinfinder", "title": "TwinFinder", "version": CZKAWKA_VERSION },
        "instructions": INSTRUCTIONS,
    })
}

// Built by moving the values in, because `json!` would clone the whole result text of a big scan.
fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn response(id: Value, result: Value) -> Value {
    object([("jsonrpc", "2.0".into()), ("id", id), ("result", result)])
}

fn error_response(id: Value, code: i64, message: &str) -> Value {
    object([
        ("jsonrpc", "2.0".into()),
        ("id", id),
        ("error", json!({ "code": code, "message": message })),
    ])
}

fn tool_result(text: String, is_error: bool) -> Value {
    let content = object([("type", "text".into()), ("text", text.into())]);
    object([("content", Value::Array(vec![content])), ("isError", is_error.into())])
}

fn panic_message(panic: &(dyn Any + Send)) -> &str {
    panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("unknown panic")
}

fn send(message: &Value) {
    let mut stdout = io::stdout().lock();
    let written = serde_json::to_writer(&mut stdout, message)
        .map_err(io::Error::from)
        .and_then(|()| stdout.write_all(b"\n"))
        .and_then(|()| stdout.flush());
    if let Err(e) = written {
        error!("Failed to write an MCP message: {e}");
    }
}
