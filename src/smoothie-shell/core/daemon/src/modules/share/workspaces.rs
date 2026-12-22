use crate::modules::hypr::monitor::Monitor;
use crate::modules::hypr::socket;

const DONE: &str = "ok";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Shown {
    pub active: Vec<(String, i64)>,
    pub focused: Option<String>,
}

impl Shown {
    pub(super) async fn now() -> Option<Shown> {
        let monitors = socket::query("monitors").await.ok()?;
        Some(Shown::of(&Monitor::all(&monitors)))
    }

    #[must_use]
    pub(super) fn of(monitors: &[Monitor]) -> Shown {
        Shown {
            active: monitors
                .iter()
                .filter_map(|m| Some((m.name.clone(), m.active_workspace.filter(|n| *n > 0)?)))
                .collect(),
            focused: monitors.iter().find(|m| m.focused).map(|m| m.name.clone()),
        }
    }

    fn active_on(&self, monitor: &str) -> Option<i64> {
        self.active
            .iter()
            .find(|(name, _)| name == monitor)
            .map(|(_, num)| *num)
    }

    #[must_use]
    pub(super) fn workspaces_to_bring_back(&self, now: &Shown) -> Vec<(String, i64)> {
        let moved = |(name, num): &&(String, i64)| now.active_on(name).is_some_and(|n| n != *num);
        let is_focused = |name: &str| self.focused.as_deref() == Some(name);
        let mut back: Vec<(String, i64)> = self
            .active
            .iter()
            .filter(moved)
            .filter(|(name, _)| !is_focused(name))
            .cloned()
            .collect();
        let anything_moved = !back.is_empty()
            || self.active.iter().any(|shown| moved(&shown))
            || now.focused != self.focused;
        let focused_space = self
            .focused
            .as_deref()
            .and_then(|name| Some((name.to_string(), self.active_on(name)?)));
        if let Some(space) = focused_space.filter(|_| anything_moved) {
            back.push(space);
        }
        back
    }

    pub(super) async fn bring_back(&self) {
        let Some(now) = Shown::now().await else {
            return;
        };
        for (monitor, num) in self.workspaces_to_bring_back(&now) {
            let on_its_screen = format!("hl.dsp.focus({{ monitor = '{monitor}' }})");
            let shown_again = format!("hl.dsp.focus({{ workspace = '{num}' }})");
            for code in [on_its_screen, shown_again] {
                let answer = socket::dispatch(&code)
                    .await
                    .unwrap_or_else(|error| error.to_string());
                if answer != DONE {
                    log::warn!("share: workspace {num} wasn't brought back on {monitor}: {answer}");
                }
            }
        }
    }
}
