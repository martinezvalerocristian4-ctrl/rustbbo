use plugins::api::PacketsHost;
use plugins::packets::{Incoming, Outgoing, PacketName};

use super::{Desk, Wish};
use crate::additions::Speaker;
use crate::content::localization::Params;
use crate::modules::client_plugins::{images, manager};

const LONGEST: usize = 16 << 10;

impl PacketsHost for Desk<'_, '_> {
    fn send(&mut self, name: Outgoing, body: &[u8]) {
        if name.is_fixed() || body.len() > LONGEST {
            log::warn!("plugin {} cannot send {name:?}", self.package.about.id);
            return;
        }
        self.ctx.bus.outbox.send_body(name.name(), body);
    }

    fn simulate(&mut self, name: Incoming, body: &[u8]) {
        if name.is_fixed() || body.len() > LONGEST {
            log::warn!("plugin {} cannot simulate {name:?}", self.package.about.id);
            return;
        }
        let name_of_plugin = manager::name_of(self.ctx.state, &self.package.about);
        let speaker = Speaker {
            words: manager::texts(self.ctx.state).signature.fill_param("name", &name_of_plugin),
            icon: images::signature(&mut self.ctx.state.assets, self.package),
            name: name_of_plugin,
        };
        self.ctx.simulate(name.name(), body, speaker);
    }

    fn block(&mut self, name: PacketName) {
        if self.kept.blocked.insert(name) {
            self.wishes.push(Wish::Listen);
        }
    }

    fn unblock(&mut self, name: PacketName) {
        if self.kept.blocked.remove(&name) {
            self.wishes.push(Wish::Listen);
        }
    }
}
