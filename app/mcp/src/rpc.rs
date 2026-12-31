//! The few messages of the Model Context Protocol that a server of tools needs, one JSON object on each line.
use crate::tools::Tools;
use serde_json::{Value, json};
use std::io::{BufRead, Write};

const VERSION: &str = "2025-06-18";

const INSTRUCTIONS: &str = "VodkaDaw is a music studio (steps, piano roll, playlist, mixer, own synthesisers and effects). These tools write music in it. \
Start with vodka_session: action \"live\" works on the song that is open in the program (the person sees each change and can undo it with Ctrl+Z), \
\"new\" or \"open\" work on a project file without a window. Then: vodka_look to see, vodka_instrument, vodka_write, vodka_arrange, vodka_mix and \
vodka_automate to make, vodka_listen to measure what it sounds like, vodka_render to write sound files. Nothing plays through the speakers: only the \
person presses play. Notes are named as the program's piano roll names them: C5 is middle C (MIDI 60). Bars and beats count from 1.";

pub fn serve(input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
    let mut tools = Tools::new();
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(message) => answer(&mut tools, &message),
            Err(e) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": format!("not JSON: {e}") } })),
        };
        if let Some(reply) = reply {
            output.write_all((reply.to_string() + "\n").as_bytes())?;
            output.flush()?;
        }
    }
    Ok(())
}

/// The answer to one message, or none when it was a notification.
pub fn answer(tools: &mut Tools, message: &Value) -> Option<Value> {
    let id = message.get("id").filter(|id| !id.is_null())?.clone();
    let result = match message["method"].as_str().unwrap_or_default() {
        "initialize" => Ok(json!({
            // The client's version when it names one this server knows the shape of; the tools need nothing newer.
            "protocolVersion": message["params"]["protocolVersion"].as_str().filter(|v| ["2024-11-05", "2025-03-26", VERSION].contains(v)).unwrap_or(VERSION),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "vodkadaw", "title": "VodkaDaw", "version": env!("CARGO_PKG_VERSION") },
            "instructions": INSTRUCTIONS,
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools.list() })),
        "tools/call" => {
            let params = &message["params"];
            let said = tools.call(params["name"].as_str().unwrap_or_default(), &params["arguments"]);
            let (text, failed) = match said {
                Ok(text) => (text, false),
                Err(why) => (why, true),
            };
            Ok(json!({ "content": [{ "type": "text", "text": text }], "isError": failed }))
        }
        other => Err(json!({ "code": -32601, "message": format!("this server has no method \"{other}\"") })),
    };
    Some(match result {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err(error) => json!({ "jsonrpc": "2.0", "id": id, "error": error }),
    })
}
