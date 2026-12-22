use serde_json::Value;

#[cfg(test)]
mod tests;

#[must_use]
pub(crate) fn line(answer: &Value) -> Option<String> {
    Some(format!("[SELECTION]/{}\n", target(&answer["target"])?))
}

fn target(target: &Value) -> Option<String> {
    match target["kind"].as_str()? {
        "screen" => Some(format!("screen:{}", screen_name(target)?)),
        "window" => Some(format!("window:{}", target["handle"].as_u64()?)),
        "region" => {
            let size = |key: &str| target[key].as_u64();
            Some(format!(
                "region:{}@{},{},{},{}",
                screen_name(target)?,
                size("x")?,
                size("y")?,
                size("w")?,
                size("h")?
            ))
        }
        _ => None,
    }
}

fn screen_name(target: &Value) -> Option<&str> {
    target["output"]
        .as_str()
        .filter(|name| !name.is_empty() && !name.contains(['\n', '\r', '@']))
}
