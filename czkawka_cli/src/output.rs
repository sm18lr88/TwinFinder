//! Output of a finished tool run: optional text and JSON result files, then either the human readable text
//! or, with `--json`, one JSON document `{"found_any_items", "results", "messages"}` for scripts and agents.

use std::io::{self, Write};

use czkawka_core::common::traits::PrintResults;
use log::error;

use crate::commands::{CommonCliItems, DoNotPrint};

#[derive(Debug)]
pub struct CliOutput {
    pub found_any_files: bool,
    pub ignored_error_code_on_found: bool,
    pub output: String,
}

pub(crate) fn save_and_write_results_to_writer<T: PrintResults>(
    component: &T,
    common_cli_items: &CommonCliItems,
) -> CliOutput {
    if let Some(file_name) = common_cli_items.file_to_save.file_name()
        && let Err(e) = component.print_results_to_file(file_name)
    {
        error!("Failed to save results to file {e}");
    }
    if let Some(file_name) = common_cli_items.json_compact_file_to_save.file_name()
        && let Err(e) = component.save_results_to_file_as_json(file_name, false)
    {
        error!("Failed to save compact json results to file {e}");
    }
    if let Some(file_name) = common_cli_items.json_pretty_file_to_save.file_name()
        && let Err(e) = component.save_results_to_file_as_json(file_name, true)
    {
        error!("Failed to save pretty json results to file {e}");
    }

    let output = if common_cli_items.json {
        json_document(component, common_cli_items.do_not_print)
    } else {
        text_output(component, common_cli_items.do_not_print)
    };

    CliOutput {
        found_any_files: component.found_any_items(),
        ignored_error_code_on_found: common_cli_items.ignore_error_code_on_found,
        output,
    }
}

fn text_output<T: PrintResults>(component: &T, do_not_print: DoNotPrint) -> String {
    let mut buf = Vec::new();
    if !do_not_print.do_not_print_results
        && let Err(e) = component.print_results_to_writer(&mut buf)
    {
        error!("Failed to print results to output: {e}");
    }
    if !do_not_print.do_not_print_messages
        && let Err(e) = component.get_text_messages().print_messages_to_writer(&mut buf)
    {
        error!("Failed to print messages to output: {e}");
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// `-N` and `-M` keep their meaning: the omitted part is `null`, so an agent can save big results to a file
/// with `-C` and read only the summary.
fn json_document<T: PrintResults>(component: &T, do_not_print: DoNotPrint) -> String {
    let mut buf = Vec::new();
    match write_json_document(component, do_not_print, &mut buf) {
        Ok(()) => String::from_utf8_lossy(&buf).into_owned(),
        Err(e) => {
            error!("Failed to serialize results as json: {e}");
            serde_json::json!({ "error": format!("Failed to serialize results as json: {e}") }).to_string()
        }
    }
}

fn write_json_document<T: PrintResults>(component: &T, do_not_print: DoNotPrint, buf: &mut Vec<u8>) -> io::Result<()> {
    write!(
        buf,
        "{{\"found_any_items\":{},\"results\":",
        component.found_any_items()
    )?;
    if do_not_print.do_not_print_results {
        buf.write_all(b"null")?;
    } else {
        component.write_results_as_json(buf, false)?;
    }
    buf.write_all(b",\"messages\":")?;
    if do_not_print.do_not_print_messages {
        buf.write_all(b"null")?;
    } else {
        serde_json::to_writer(&mut *buf, component.get_text_messages())?;
    }
    buf.write_all(b"}")
}
