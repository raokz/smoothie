use zbus::zvariant::ObjectPath;

use super::super::Watcher;
use super::super::agent::AGENT_PATH;
use super::super::view::BLUEZ;
use super::CALL_WITHIN;
use crate::util::bus_call::{self, Target};

const AGENT_MANAGER: Target<'static> = Target {
    service: BLUEZ,
    path: "/org/bluez",
    interface: "org.bluez.AgentManager1",
};
const AGENT_CAPABILITY: &str = "KeyboardDisplay";

impl Watcher {
    pub(crate) fn register_agent(&self) {
        if !self.ctx.opts.may_act(self.ctx.id) {
            return;
        }
        let conn = self.conn.clone();
        self.ctx.spawn(async move {
            let agent = ObjectPath::from_static_str_unchecked(AGENT_PATH);
            let body = (agent, AGENT_CAPABILITY);
            match bus_call::call(&conn, &AGENT_MANAGER, "RegisterAgent", &body, CALL_WITHIN).await {
                Err(error) if error.short_name() != "AlreadyExists" => {
                    log::warn!("bluetooth: registering the pairing agent: {error}");
                }
                Ok(()) | Err(_) => {}
            }
        });
    }
}
