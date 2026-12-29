use plugins::api::FriendFolder;
use plugins::events::{Event as Heard, FriendFolderChosen, FriendFolderClicked};
use plugins::ui::Image;

use super::Plugins;
use super::cover::Cover;
use super::people;
use crate::additions::{self, FolderButton, FolderChange};
use crate::host::Ctx;

pub enum FriendBarChange {
    Folders(Vec<FriendFolder>),
    Button { icon: Option<Image>, tip: String },
}

fn picture(cover: &Cover, image: &Image) -> Option<String> {
    cover.images().key(image.file()).map(str::to_owned)
}

fn folder(cover: &Cover, folder: FriendFolder) -> additions::FriendFolder {
    let FriendFolder { id, name, color, icon, friends, is_open, has_the_rest } = folder;
    let icon = icon.and_then(|icon| picture(cover, &icon));
    additions::FriendFolder { id, name, color: color.number(), icon, friends, is_open, has_the_rest }
}

impl Plugins {
    pub(super) fn change_friend_bar(&mut self, ctx: &mut Ctx, index: usize, change: FriendBarChange) {
        if !self.running[index].is_well() {
            return;
        }
        let cover = self.running[index].cover();
        let change = match change {
            FriendBarChange::Folders(folders) => FolderChange::Folders(folders.into_iter().map(|given| folder(cover, given)).collect()),
            FriendBarChange::Button { icon, tip } => {
                let icon = icon.and_then(|icon| picture(cover, &icon));
                FolderChange::Button(icon.map(|icon| FolderButton { icon, tip: cover.phrases().say(&tip) }))
            }
        };
        ctx.state.additions.friend_folders.change(&self.running[index].about().id, change);
    }

    pub(super) fn keep_folder_icons(&self, ctx: &mut Ctx) {
        let state = &mut *ctx.state;
        let Some((owner, set)) = state.additions.friend_folders.shown() else { return };
        let Some(cover) = self.index_of(owner).map(|index| self.running[index].cover()) else { return };
        for icon in set.icons() {
            if let Some((_, file)) = icon.rsplit_once('/') {
                cover.images().texture(&mut state.assets, cover.package(), file);
            }
        }
    }

    pub(super) fn click_folder(&mut self, ctx: &mut Ctx, folder: u32) {
        self.tell_owner_of_folders(ctx, FriendFolderClicked { folder }.into());
    }

    pub(super) fn choose_folder(&mut self, ctx: &mut Ctx, folder: u32, friend: i32) {
        let Some(friend) = ctx.state.friends.get(&friend).map(people::friend) else { return };
        self.tell_owner_of_folders(ctx, FriendFolderChosen { folder, friend }.into());
    }

    fn tell_owner_of_folders(&mut self, ctx: &mut Ctx, event: Heard) {
        let Some(owner) = ctx.state.additions.friend_folders.shown().map(|(owner, _)| owner.to_owned()) else { return };
        self.tell_those(ctx, event, |plugin| plugin.about().id == owner);
    }
}
