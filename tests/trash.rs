//! Notes and folders go to the system's trash (FR-24). The trash is the user's
//! own, so the test runs itself again with another home folder, which only a
//! new process can have.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs, io};

use notebook::application::ports::NoteStore;
use notebook::infrastructure::note_files::NoteFiles;

const HOME: &str = "NOTEBOOK_TEST_HOME";

#[test]
fn what_is_deleted_goes_to_the_trash() -> io::Result<()> {
    if let Some(home) = env::var_os(HOME) {
        return trash_in(&PathBuf::from(home));
    }
    let home = env::temp_dir().join(format!("notebook-trash-{}", std::process::id()));
    fs::create_dir_all(&home)?;
    let status = Command::new(env::current_exe()?)
        .args(["--exact", "what_is_deleted_goes_to_the_trash"])
        .env(HOME, &home)
        .env("HOME", &home)
        .env("XDG_DATA_HOME", home.join("data"))
        // Without it, a service of the desktop writes to that home folder too,
        // sometimes while it is being removed.
        .env("GIO_USE_VFS", "local")
        .status();
    fs::remove_dir_all(&home)?;
    assert!(status?.success());
    Ok(())
}

fn trash_in(home: &Path) -> io::Result<()> {
    let folder = home.join("folder");
    fs::create_dir(&folder)?;
    fs::write(folder.join("inside.md"), b"inside")?;
    let note = home.join("note.md");
    fs::write(&note, b"note")?;
    NoteFiles.trash(&folder)?;
    NoteFiles.trash(&note)?;
    assert!(!folder.exists());
    assert!(!note.exists());
    let trash = home.join("data/Trash/files");
    assert_eq!(fs::read(trash.join("folder/inside.md"))?, b"inside");
    assert_eq!(fs::read(trash.join("note.md"))?, b"note");
    NoteFiles.trash(&note).unwrap_err();
    Ok(())
}
