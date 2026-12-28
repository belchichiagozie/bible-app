//! Notes kept by the web version carry over. OLD_HOME names a home folder holding a copy of its storage.
use study_bible::store::{self, Marks, State};

#[test]
fn old_notes_carry_over() {
    let Some(home) = std::env::var_os("OLD_HOME") else { return };
    // SAFETY: this is the only test in this program.
    unsafe { std::env::set_var("HOME", &home) };
    let folder = std::path::Path::new(&home).join("new-data");
    std::fs::remove_dir_all(&folder).ok();
    store::set_folder(folder.clone());
    store::adopt_old_data();
    let marks: Marks = store::read("marks");
    let written = |name: &str| folder.join(format!("{name}.json")).exists();
    println!("{} notes; state {}, settings {}", marks.len(), written("state"), written("settings"));
    assert!(written("state"), "the old reading position was not found");
    assert_ne!(store::read::<State>("state").book, "");
}
