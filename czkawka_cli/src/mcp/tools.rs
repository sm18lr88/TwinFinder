//! MCP tools generated from the clap subcommands: every long CLI flag becomes a property of the tool input
//! schema, and a tool call is turned back into command-line arguments for the same clap parser, so the CLI
//! and the MCP server can never disagree about names, defaults or validation.

use std::any::TypeId;

use clap::{Arg, ArgAction, Command};
use serde_json::{Map, Value, json};

const NOT_TOOLS: [&str; 2] = ["completions", "mcp"];
/// The server always passes `--json`, so it is not offered to the client.
const JSON_FLAG: &str = "json";
/// A session has no exit code, and its thread pool is built once by the first scan.
const NOT_FOR_AGENTS: [&str; 2] = ["ignore-error-code-on-found", "thread-number"];

#[derive(Clone, Copy)]
enum ValueKind {
    String,
    Integer,
    Number,
}

#[derive(Clone, Copy)]
enum ArgKind {
    Flag,
    Single(ValueKind),
    Multiple(ValueKind),
}

struct ToolArg {
    long: String,
    kind: ArgKind,
    /// Index into `Tool::command_path`: the subcommand that owns the argument.
    level: usize,
}

pub(crate) struct Tool {
    pub name: String,
    command_path: Vec<String>,
    args: Vec<ToolArg>,
    json_level: usize,
    pub definition: Value,
}

pub(crate) fn tools(root: &Command) -> Vec<Tool> {
    let mut tools = Vec::new();
    for command in root.get_subcommands().filter(|c| !NOT_TOOLS.contains(&c.get_name())) {
        collect(command, &mut Vec::new(), &mut Vec::new(), &mut tools);
    }
    tools
}

/// Walks down to leaf subcommands; `video-optimizer transcode` takes the arguments of both levels.
fn collect<'a>(
    command: &'a Command,
    path: &mut Vec<&'a Command>,
    args: &mut Vec<(usize, &'a Arg)>,
    tools: &mut Vec<Tool>,
) {
    let level = path.len();
    path.push(command);
    let args_before = args.len();
    args.extend(command.get_arguments().filter(|a| !a.is_hide_set()).map(|a| (level, a)));

    if command.has_subcommands() {
        for sub in command.get_subcommands() {
            collect(sub, path, args, tools);
        }
    } else {
        tools.push(build_tool(path, args));
    }

    args.truncate(args_before);
    path.pop();
}

fn build_tool(path: &[&Command], args: &[(usize, &Arg)]) -> Tool {
    let command_path: Vec<String> = path.iter().map(|c| c.get_name().to_string()).collect();
    let name = command_path.join("_").replace('-', "_");

    let mut properties = Map::new();
    let mut required = Vec::new();
    let mut tool_args = Vec::new();
    let mut json_level = 0;
    for &(level, arg) in args {
        let Some(long) = arg.get_long() else { continue };
        if long == JSON_FLAG {
            json_level = level;
            continue;
        }
        if NOT_FOR_AGENTS.contains(&long) {
            continue;
        }
        let Some(kind) = arg_kind(arg) else { continue };
        properties.insert(long.to_string(), property_schema(arg, kind));
        if arg.is_required_set() {
            required.push(Value::from(long));
        }
        tool_args.push(ToolArg {
            long: long.to_string(),
            kind,
            level,
        });
    }

    let description = path
        .iter()
        .rev()
        .find_map(|c| c.get_long_about().or_else(|| c.get_about()))
        .map_or_default(ToString::to_string);
    let definition = json!({
        "name": name,
        "title": format!("twinfinder_cli {}", command_path.join(" ")),
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": false,
            "destructiveHint": true,
            "idempotentHint": false,
            "openWorldHint": false,
        },
    });

    Tool {
        name,
        command_path,
        args: tool_args,
        json_level,
        definition,
    }
}

fn arg_kind(arg: &Arg) -> Option<ArgKind> {
    let value_kind = value_kind(arg);
    match arg.get_action() {
        ArgAction::SetTrue => Some(ArgKind::Flag),
        ArgAction::Append => Some(ArgKind::Multiple(value_kind)),
        ArgAction::Set
            if arg.get_value_delimiter().is_some() || arg.get_num_args().is_some_and(|n| n.max_values() > 1) =>
        {
            Some(ArgKind::Multiple(value_kind))
        }
        ArgAction::Set => Some(ArgKind::Single(value_kind)),
        _ => None,
    }
}

fn value_kind(arg: &Arg) -> ValueKind {
    let type_id = arg.get_value_parser().type_id();
    let is = |id: TypeId| type_id == id;
    if [
        TypeId::of::<u8>(),
        TypeId::of::<u16>(),
        TypeId::of::<u32>(),
        TypeId::of::<u64>(),
        TypeId::of::<usize>(),
        TypeId::of::<i32>(),
        TypeId::of::<i64>(),
    ]
    .into_iter()
    .any(is)
    {
        ValueKind::Integer
    } else if [TypeId::of::<f32>(), TypeId::of::<f64>()].into_iter().any(is) {
        ValueKind::Number
    } else {
        ValueKind::String
    }
}

fn property_schema(arg: &Arg, kind: ArgKind) -> Value {
    let value_schema = |value_kind: ValueKind| {
        let mut schema = Map::new();
        let type_name = match value_kind {
            ValueKind::String => "string",
            ValueKind::Integer => "integer",
            ValueKind::Number => "number",
        };
        schema.insert("type".into(), type_name.into());
        let possible: Vec<Value> = arg
            .get_possible_values()
            .iter()
            .filter(|v| !v.is_hide_set())
            .map(|v| Value::from(v.get_name()))
            .collect();
        if !possible.is_empty() {
            schema.insert("enum".into(), possible.into());
        }
        schema
    };

    let mut schema = match kind {
        ArgKind::Flag => Map::from_iter([("type".to_string(), Value::from("boolean"))]),
        ArgKind::Single(value_kind) => value_schema(value_kind),
        ArgKind::Multiple(value_kind) => Map::from_iter([
            ("type".to_string(), Value::from("array")),
            ("items".to_string(), Value::Object(value_schema(value_kind))),
        ]),
    };
    if let Some(help) = arg.get_long_help().or_else(|| arg.get_help()) {
        schema.insert("description".into(), help.to_string().into());
    }
    let defaults: Vec<String> = arg
        .get_default_values()
        .iter()
        .map(|d| d.to_string_lossy().into_owned())
        .collect();
    if let ([default], ArgKind::Single(_)) = (defaults.as_slice(), kind) {
        schema.insert("default".into(), default.clone().into());
    }
    Value::Object(schema)
}

impl Tool {
    /// Command line for `Args::try_parse_from`; an error names the argument the client got wrong.
    pub(crate) fn command_line(&self, arguments: &Map<String, Value>) -> Result<Vec<String>, String> {
        if let Some(unknown) = arguments.keys().find(|k| !self.args.iter().any(|a| &a.long == *k)) {
            return Err(format!("Unknown argument '{unknown}'"));
        }

        let mut levels: Vec<Vec<String>> = self.command_path.iter().map(|c| vec![c.clone()]).collect();
        for arg in &self.args {
            let Some(value) = arguments.get(&arg.long).filter(|v| !v.is_null()) else {
                continue;
            };
            let target = levels
                .get_mut(arg.level)
                .ok_or_else(|| format!("Invalid level of '{}'", arg.long))?;
            match (arg.kind, value) {
                (ArgKind::Flag, Value::Bool(true)) => target.push(format!("--{}", arg.long)),
                (ArgKind::Flag, Value::Bool(false)) => {}
                (ArgKind::Flag, _) => return Err(format!("Argument '{}' must be a boolean", arg.long)),
                (ArgKind::Multiple(_), Value::Array(items)) => {
                    for item in items {
                        target.push(format!("--{}={}", arg.long, scalar(&arg.long, item)?));
                    }
                }
                (ArgKind::Single(_) | ArgKind::Multiple(_), value) => {
                    target.push(format!("--{}={}", arg.long, scalar(&arg.long, value)?));
                }
            }
        }
        if let Some(target) = levels.get_mut(self.json_level) {
            target.push(format!("--{JSON_FLAG}"));
        }

        Ok(std::iter::once("twinfinder_cli".to_string())
            .chain(levels.into_iter().flatten())
            .collect())
    }
}

fn scalar(long: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null | Value::Array(_) | Value::Object(_) => {
            Err(format!("Argument '{long}' must be a string or a number"))
        }
    }
}
