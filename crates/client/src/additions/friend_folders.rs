use std::collections::HashMap;

const MOST: usize = 12;
const MOST_FRIENDS: usize = 10_000;
const LONGEST_NAME: usize = 40;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FriendFolder {
    pub id: u32,
    pub name: String,
    pub color: u32,
    pub icon: Option<String>,
    pub friends: Vec<i32>,
    pub is_open: bool,
    pub has_the_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderButton {
    pub icon: String,
    pub tip: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderSet {
    folders: Vec<FriendFolder>,
    held: HashMap<i32, usize>,
    button: Option<FolderButton>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderChange {
    Folders(Vec<FriendFolder>),
    Button(Option<FolderButton>),
}

impl FolderSet {
    pub fn change(&mut self, change: FolderChange) {
        match change {
            FolderChange::Folders(folders) => {
                self.folders.clear();
                self.held.clear();
                for mut folder in folders {
                    if self.folders.len() < MOST && self.named(folder.id).is_none() {
                        folder.name = folder.name.chars().take(LONGEST_NAME).collect();
                        folder.friends.truncate(MOST_FRIENDS - self.held.len());
                        for &friend in &folder.friends {
                            self.held.entry(friend).or_insert(self.folders.len());
                        }
                        self.folders.push(folder);
                    }
                }
            }
            FolderChange::Button(button) => self.button = button,
        }
    }

    pub fn all(&self) -> &[FriendFolder] {
        &self.folders
    }

    pub fn named(&self, id: u32) -> Option<&FriendFolder> {
        self.folders.iter().find(|folder| folder.id == id)
    }

    pub fn choices(&self) -> impl Iterator<Item = &FriendFolder> {
        self.folders.iter().filter(|folder| !folder.has_the_rest)
    }

    pub fn button(&self) -> Option<&FolderButton> {
        self.button.as_ref().filter(|_| self.choices().next().is_some())
    }

    pub fn holder(&self, friend: i32) -> Option<&FriendFolder> {
        let own = self.held.get(&friend).and_then(|&at| self.folders.get(at));
        own.or_else(|| self.folders.iter().find(|folder| folder.has_the_rest))
    }

    pub fn icons(&self) -> impl Iterator<Item = &str> {
        let button = self.button.iter().map(|button| button.icon.as_str());
        self.folders.iter().filter_map(|folder| folder.icon.as_deref()).chain(button)
    }
}

#[derive(Debug, Default)]
pub struct FriendFolders {
    sets: Vec<(String, FolderSet)>,
    revision: u32,
}

impl FriendFolders {
    pub fn change(&mut self, plugin: &str, change: FolderChange) {
        let at = self.sets.iter().position(|(owner, _)| owner == plugin).unwrap_or_else(|| {
            self.sets.push((plugin.to_owned(), FolderSet::default()));
            self.sets.len() - 1
        });
        let before = self.sets[at].1.clone();
        self.sets[at].1.change(change);
        if self.sets[at].1 == before {
            return;
        }
        self.revision += 1;
        if before.folders.is_empty() {
            let newest = self.sets.remove(at);
            self.sets.push(newest);
        }
    }

    pub fn forget(&mut self, plugin: &str) {
        let before = self.sets.len();
        self.sets.retain(|(owner, _)| owner != plugin);
        if self.sets.len() != before {
            self.revision += 1;
        }
    }

    pub fn shown(&self) -> Option<(&str, &FolderSet)> {
        self.sets.iter().rev().find(|(_, set)| !set.folders.is_empty()).map(|(owner, set)| (owner.as_str(), set))
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(id: u32) -> FriendFolder {
        FriendFolder { id, ..FriendFolder::default() }
    }

    #[test]
    fn a_friend_is_in_one_folder_and_the_others_in_the_one_of_the_rest() {
        let mut set = FolderSet::default();
        let rest = FriendFolder { has_the_rest: true, ..folder(1) };
        set.change(FolderChange::Folders(vec![
            rest,
            FriendFolder { friends: vec![7], ..folder(2) },
            FriendFolder { friends: vec![7, 9], ..folder(3) },
        ]));
        let holder = |friend| set.holder(friend).map(|folder| folder.id);
        assert_eq!((holder(7), holder(9), holder(8)), (Some(2), Some(3), Some(1)));
        set.change(FolderChange::Folders(vec![folder(2)]));
        assert_eq!(set.holder(8), None);
    }

    #[test]
    fn too_many_folders_a_long_name_and_a_repeated_number_are_cut() {
        let mut set = FolderSet::default();
        let long = FriendFolder { name: "ñ".repeat(60), ..folder(0) };
        set.change(FolderChange::Folders([long, folder(0)].into_iter().chain((1..100).map(folder)).collect()));
        assert_eq!((set.all().len(), set.all()[0].name.chars().count(), set.all()[1].id), (MOST, LONGEST_NAME, 1));
    }

    #[test]
    fn the_button_needs_a_folder_to_choose() {
        let mut set = FolderSet::default();
        set.change(FolderChange::Button(Some(FolderButton { icon: "put".into(), tip: String::new() })));
        set.change(FolderChange::Folders(vec![FriendFolder { has_the_rest: true, ..folder(1) }]));
        assert_eq!(set.button(), None);
        set.change(FolderChange::Folders(vec![folder(2)]));
        assert!(set.button().is_some());
    }

    #[test]
    fn the_last_plugin_with_folders_wins_and_the_others_come_back() {
        let mut folders = FriendFolders::default();
        let shown = |folders: &FriendFolders| folders.shown().map(|(owner, set)| (owner.to_owned(), set.all()[0].id));
        folders.change("b", FolderChange::Button(None));
        folders.change("a", FolderChange::Folders(vec![folder(1)]));
        folders.change("b", FolderChange::Folders(vec![folder(2)]));
        assert_eq!(shown(&folders), Some(("b".into(), 2)));
        let revision = folders.revision();
        folders.change("b", FolderChange::Folders(vec![folder(2)]));
        folders.forget("c");
        assert_eq!(folders.revision(), revision, "nothing has changed");
        folders.change("b", FolderChange::Folders(Vec::new()));
        assert_eq!(shown(&folders), Some(("a".into(), 1)));
        folders.change("b", FolderChange::Folders(vec![folder(3)]));
        assert_eq!(shown(&folders), Some(("b".into(), 3)));
        folders.forget("b");
        folders.forget("a");
        assert_eq!(shown(&folders), None);
    }
}
