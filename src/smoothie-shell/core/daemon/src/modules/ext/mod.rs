mod installs;
mod link;
mod manifest;
mod off_list;
mod running;
mod session;
#[cfg(test)]
mod tests;
mod topic;
mod triggers;

use std::sync::Arc;

use serde_json::Value;
use smoothie_core_proto::Kind;
use tokio::sync::mpsc;

use crate::hooks::Hooks;
use crate::module::{BoxFuture, Ctx, Module};
use crate::modules::bar::ExtensionItem;
use crate::modules::theme::settings_file::settings_path;
use installs::Installs;
use manifest::Manifest;
use running::Running;

const ID: &str = "ext";
pub(super) const TOPIC: &str = "ext";
pub(super) const SWITCH: &str = "ext.switch";

pub struct Extensions {
    installed: Vec<Arc<Manifest>>,
    hooks: Hooks,
}

impl Extensions {
    #[must_use]
    pub fn installed(hooks: Hooks) -> Extensions {
        Extensions {
            installed: manifest::read_installed(&manifest::folder())
                .into_iter()
                .map(Arc::new)
                .collect(),
            hooks,
        }
    }

    #[must_use]
    pub fn bar_items(&self) -> Vec<ExtensionItem> {
        self.installed
            .iter()
            .filter_map(|manifest| {
                Some(ExtensionItem {
                    id: manifest.surface(),
                    spot: manifest.bar()?,
                })
            })
            .collect()
    }
}

impl Module for Extensions {
    fn id(&self) -> &'static str {
        ID
    }

    fn topics(&self) -> Vec<(String, Kind)> {
        let own = self.installed.iter().flat_map(|manifest| {
            manifest
                .topics
                .iter()
                .map(|(name, kind)| (manifest.topic(name), *kind))
        });
        std::iter::once((TOPIC.to_string(), Kind::State))
            .chain(own)
            .collect()
    }

    fn latest_key(&self, _verb: &str, _args: &Value) -> Option<String> {
        None
    }

    fn run(&self, ctx: Ctx) -> BoxFuture {
        let installed = self.installed.clone();
        let hooks = self.hooks.clone();
        let started_with: Vec<Manifest> = self
            .installed
            .iter()
            .map(|manifest| Manifest::clone(manifest))
            .collect();
        Box::pin(async move {
            let running = Running::new(ctx.clone(), hooks, installed, settings_path());
            running.publish();
            if ctx.acting().is_err() {
                return ctx.refuse_every_command().await;
            }
            let (removals, removed) = mpsc::channel(1);
            if ctx.reaches_the_session() {
                let installs = Installs {
                    hub: ctx.hub.clone(),
                    folder: manifest::folder(),
                    started_with,
                    removals,
                };
                ctx.spawn(installs.watch());
            }
            running.serve(removed).await
        })
    }
}
