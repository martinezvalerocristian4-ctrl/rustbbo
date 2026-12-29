use plugins::prelude::*;
use plugins::testing::Client;

const GAMES: u32 = 1;
const SCHOOL: u32 = 2;

#[plugin]
struct Folders {
    folders: Vec<FriendFolder>,
}

#[events]
impl Events for Folders {
    fn started(&mut self) {
        FriendBar.set_folder_button(None, "Put in a folder");
    }

    fn settings_changed(&mut self) {
        FriendBar.set_folders(&self.folders);
    }

    fn friend_folder_clicked(&mut self, click: &FriendFolderClicked) {
        for folder in self.folders.iter_mut().filter(|folder| folder.id == click.folder) {
            folder.is_open = !folder.is_open;
        }
    }

    fn friend_folder_chosen(&mut self, chosen: &FriendFolderChosen) {
        for folder in &mut self.folders {
            folder.friends.retain(|friend| *friend != chosen.friend.id);
            if folder.id == chosen.folder {
                folder.friends.push(chosen.friend.id);
            }
        }
    }
}

fn folder(id: u32, friends: Vec<i32>, is_open: bool) -> FriendFolder {
    FriendFolder { id, name: format!("Folder {id}"), color: Color::BLUE, friends, is_open, ..FriendFolder::default() }
}

fn two_folders() -> Client<Folders> {
    Client::with(Folders { folders: vec![folder(GAMES, Vec::new(), false), folder(SCHOOL, Vec::new(), false)] })
}

#[test]
fn the_folders_and_their_button_are_there_from_the_start() {
    let client = two_folders();
    assert!(client.did(|| FriendBar.set_folder_button(None, "Put in a folder")));
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![], false), folder(SCHOOL, vec![], false)])));
}

#[test]
fn a_click_opens_a_folder_and_another_one_closes_it() {
    let mut client = two_folders();
    client.forget();
    client.happens(FriendFolderClicked { folder: SCHOOL });
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![], false), folder(SCHOOL, vec![], true)])));
    client.forget();
    client.happens(FriendFolderClicked { folder: SCHOOL });
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![], false), folder(SCHOOL, vec![], false)])));
}

#[test]
fn a_friend_goes_to_the_folder_that_is_chosen_and_leaves_the_one_before() {
    let mut client = two_folders();
    let (alma, nico) = (client.has_friend("Alma"), client.has_friend("Nico"));
    client.happens(FriendFolderChosen { folder: GAMES, friend: alma.clone() });
    client.happens(FriendFolderChosen { folder: GAMES, friend: nico.clone() });
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![alma.id, nico.id], false), folder(SCHOOL, vec![], false)])));
    client.forget();
    client.happens(FriendFolderChosen { folder: SCHOOL, friend: alma.clone() });
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![nico.id], false), folder(SCHOOL, vec![alma.id], false)])));
}

#[test]
fn the_folders_are_saved_as_they_are() {
    let mut client = two_folders();
    let pip = client.has_friend("Pip");
    client.happens(FriendFolderChosen { folder: SCHOOL, friend: pip.clone() });
    client.happens(FriendFolderClicked { folder: SCHOOL });
    client.forget();
    client.restart();
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![], false), folder(SCHOOL, vec![pip.id], true)])));
}

#[test]
fn a_timer_changes_the_folders_without_being_allowed_to_act_by_itself() {
    #[plugin]
    struct Turning;

    #[actions]
    impl Turning {
        #[every(Duration::from_secs(5))]
        fn turn(&mut self) {
            FriendBar.set_folders(&[folder(GAMES, vec![], true)]);
        }
    }

    let mut client = Client::with(Turning);
    client.wait(Duration::from_secs(5));
    assert!(client.did(|| FriendBar.set_folders(&[folder(GAMES, vec![], true)])));
}
