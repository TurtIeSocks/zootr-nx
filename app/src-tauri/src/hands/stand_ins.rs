//! Stand-ins for the plugins that open things on the real screen, under the
//! same names, so the page and its permissions are the same.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Mutex;

use anyhow::{Result, bail};
use serde_json::{Value, json};
use tauri::ipc::InvokeBody;
use tauri::{Builder, Wry};
use zootr_game::doors;

/// What the next dialogs give back, first one first.
static ANSWERS: Mutex<VecDeque<PathBuf>> = Mutex::new(VecDeque::new());

pub(super) fn answer(path: PathBuf) {
    ANSWERS.lock().unwrap().push_back(path);
}

/// Puts the stand-ins in place of the plugins `app` has by those names.
pub(crate) fn stand_in(app: Builder<Wry>) -> Builder<Wry> {
    ["dialog", "opener", "process", "updater"]
        .into_iter()
        .fold(app, |app, name| {
            let plugin = tauri::plugin::Builder::<Wry>::new(name).invoke_handler(move |invoke| {
                let with = match invoke.message.payload() {
                    InvokeBody::Json(with) => with.clone(),
                    InvokeBody::Raw(_) => Value::Null,
                };
                let given = call(name, invoke.message.command(), &with);
                invoke
                    .resolver
                    .respond(given.map_err(|e| crate::text(e).into()));
                true
            });
            app.plugin(plugin.build())
        })
}

fn call(plugin: &str, command: &str, with: &Value) -> Result<Value> {
    match (plugin, command) {
        ("dialog", "open" | "save") => Ok(answered(command, &with["options"])),
        ("opener", "open_url") => {
            doors::noted("link", with["url"].as_str().unwrap_or_default());
            Ok(Value::Null)
        }
        // No update, ever.
        ("updater", "check") => Ok(Value::Null),
        ("process" | "updater", _) => {
            doors::refuse(format_args!("{plugin} {command}"))?;
            Ok(Value::Null)
        }
        _ => bail!("`zootr app` has no stand-in for {plugin} {command}"),
    }
}

/// A dialog's answer, or null for one cancelled.
fn answered(dialog: &str, options: &Value) -> Value {
    let picked = ANSWERS.lock().unwrap().pop_front();
    let title = options["title"].as_str().unwrap_or("no title");
    let with = match &picked {
        Some(path) => format!("answered with {}", path.display()),
        None => "cancelled".to_owned(),
    };
    doors::noted("dialog", format_args!("{dialog}, {title}, {with}"));
    match picked {
        Some(path) if options["multiple"] == true => json!([path]),
        path => json!(path),
    }
}
