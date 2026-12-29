use plugins::api::{BarTab, OwnTab, TabPaint};
use plugins::events::FriendBarClick;
use plugins::ui::Icon;

use super::Plugins;
use super::cover::Cover;
use super::images::is_badge;
use crate::additions::{self, BarPlan, Planned, TabIcon};
use crate::host::Ctx;

fn painted(paint: TabPaint) -> additions::TabPaint {
    additions::TabPaint { color: paint.color.map(|color| color.number()), frame: paint.frame.map(|color| color.number()) }
}

fn drawn(cover: &Cover, icon: Icon) -> Option<TabIcon> {
    match icon {
        Icon::Image(image) => cover.images().key(image.file()).map(|key| TabIcon::Image(key.to_owned())),
        Icon::Badge(code) => is_badge(&code).then_some(TabIcon::Badge(code)),
        Icon::Furni(class) => Some(TabIcon::Furni(class)),
        _ => None,
    }
}

fn own(cover: &Cover, tab: OwnTab) -> additions::OwnTab {
    let OwnTab { id, name, tip, icon, number, held, holds_the_rest } = tab;
    let icon = icon.and_then(|icon| drawn(cover, icon));
    let (name, tip) = (cover.phrases().say(&name), cover.phrases().say(&tip));
    additions::OwnTab { id, name, tip, icon, number, held, holds_the_rest }
}

fn planned(cover: &Cover, tab: BarTab) -> (Planned, additions::TabPaint) {
    match tab {
        BarTab::Friend { id, paint } => (Planned::Friend(id), painted(paint)),
        BarTab::Rest { paint } => (Planned::Rest, painted(paint)),
        BarTab::Own { tab, paint } => (Planned::Own(own(cover, tab)), painted(paint)),
    }
}

impl Plugins {
    pub(super) fn arrange_friend_bar(&mut self, ctx: &mut Ctx, index: usize, tabs: Vec<BarTab>) {
        let plugin = &self.running[index];
        if plugin.is_well() {
            let plan = BarPlan::new(tabs.into_iter().map(|tab| planned(plugin.cover(), tab)).collect());
            ctx.state.additions.friend_bar.set(&plugin.about().id, plan);
        }
    }

    pub(super) fn keep_friend_bar_icons(&self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let Some((owner, plan)) = state.additions.friend_bar.shown() else { return };
        let Some(cover) = self.index_of(owner).map(|index| self.running[index].cover()) else { return };
        for image in plan.images() {
            if let Some((_, file)) = image.rsplit_once('/') {
                cover.images().texture(&mut state.assets, cover.package(), file);
            }
        }
    }

    pub(super) fn click_friend_bar(&mut self, ctx: &mut Ctx, tab: u32) {
        let Some(owner) = ctx.state.additions.friend_bar.shown().map(|(owner, _)| owner.to_owned()) else { return };
        self.tell_those(ctx, FriendBarClick { tab }.into(), |plugin| plugin.about().id == owner);
    }
}
