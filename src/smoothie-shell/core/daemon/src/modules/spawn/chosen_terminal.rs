use std::sync::{Arc, Mutex};

use super::request::{Program, Request};
use crate::modules::handlers::{self, ChosenTerminal};

pub(super) async fn in_chosen_terminal(
    request: Request,
    terminal: Arc<Mutex<ChosenTerminal>>,
) -> Request {
    if !matches!(request.program, Program::Terminal { .. }) {
        return request;
    }
    let chosen = tokio::task::spawn_blocking(move || {
        terminal
            .lock()
            .map_or_else(|_| handlers::chosen_terminal(), |mut kept| kept.entry())
    })
    .await
    .ok()
    .flatten();
    with_chosen_terminal(request, chosen)
}

pub(super) fn with_chosen_terminal(
    request: Request,
    chosen: Option<(String, Option<String>)>,
) -> Request {
    let Program::Terminal {
        folder, command, ..
    } = request.program
    else {
        return request;
    };
    let program = match chosen {
        Some((id, action)) if command.is_empty() && folder.is_none() => Program::Entry {
            id,
            action,
            parameter: None,
            files: Vec::new(),
        },
        chosen => Program::Terminal {
            folder,
            command,
            chosen: chosen.map(|(id, _)| id),
        },
    };
    Request { program, ..request }
}
