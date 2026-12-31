//! Every song that comes with the program opens the way a person opens it: listed by its name, with all its sounds,
//! and with nothing in it that the engine has to leave out.
use vodkadaw_desk::home::Home;
use vodkadaw_desk::{Session, Start};
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn every_song_that_comes_with_the_program_opens_whole() {
    let demos = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demos");
    let files = std::fs::read_dir(&demos).expect("demos/ is there").flatten().filter(|e| e.path().extension().is_some_and(|x| x == "vodka")).count();
    let data = std::env::temp_dir().join(format!("vodkadaw-demos-{}", std::process::id()));
    std::fs::create_dir_all(&data).expect("a folder of its own");
    let home = Home { data: data.clone(), music: None, documents: None, demos: Some(demos), games: Vec::new(), contained: true };
    let s = Session::open(Start { home, silent: true, copy_every: Duration::from_secs(600), started_with: None }, Arc::new(|_: &str, _: Value| ())).expect("a silent sitting");

    let list = s.demos();
    assert!(files >= 18, "ten new songs and the eight of the games, not {files}");
    assert_eq!(list.len(), files, "a file in demos/ that the list cannot read");
    let mut faults = Vec::new();
    for (rev, song) in (1u64..).zip(&list) {
        let opened = s.open_project(&song.path).unwrap_or_else(|e| panic!("{} does not open: {e:?}", song.name));
        if opened["missing"].as_array().is_some_and(|m| !m.is_empty()) {
            faults.push(format!("{}: sounds missing: {}", song.name, opened["missing"]));
        }
        assert!(song.bpm.is_some_and(|b| b > 20.0), "{} has no tempo in the list", song.name);
        let set = s.set_project(opened["project"].clone(), rev).unwrap_or_else(|e| panic!("{} does not play: {e:?}", song.name));
        if set["notes"].as_array().is_none_or(|n| !n.is_empty()) {
            faults.push(format!("{}: left out: {}", song.name, set["notes"]));
        }
    }
    s.close();
    let _ = std::fs::remove_dir_all(&data);
    assert!(faults.is_empty(), "{faults:#?}");
}
