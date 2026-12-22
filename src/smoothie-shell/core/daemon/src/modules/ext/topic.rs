use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::link;
use super::manifest::Manifest;
use super::off_list::OffList;

const HOOK_POINT: &str = "point";

#[must_use]
pub(super) fn shown(installed: &[Arc<Manifest>], off: &OffList) -> Value {
    let rows: Vec<Value> = installed
        .iter()
        .map(|manifest| row(manifest, !off.is_off(&manifest.id)))
        .collect();
    json!({ "installed": rows })
}

fn row(manifest: &Manifest, on: bool) -> Value {
    json!({
        "id": manifest.id,
        "surface": manifest.surface(),
        "name": manifest.name,
        "summary": manifest.summary,
        "on": on,
        "unit": link::service_unit(&manifest.id),
        "slice": link::slice(&manifest.id),
        "package": manifest.package(),
        "parts": parts(manifest),
        "uses": uses(manifest),
    })
}

fn parts(manifest: &Manifest) -> Vec<Value> {
    manifest
        .parts
        .iter()
        .map(|part| {
            json!({
                "name": part.name,
                "surface": manifest.part_surface(part),
                "file": part.file,
                "layer": part.layer.word(),
            })
        })
        .collect()
}

fn uses(manifest: &Manifest) -> Value {
    let hooks: Vec<Value> = manifest
        .hooks
        .iter()
        .map(|(point, narrowing)| {
            let mut hook = Map::new();
            hook.insert(HOOK_POINT.into(), json!(point));
            for (key, values) in narrowing {
                hook.insert(key.clone(), json!(values));
            }
            Value::Object(hook)
        })
        .collect();
    json!({
        "topics": manifest.follows,
        "commands": manifest.uses,
        "hooks": hooks,
    })
}
