//! Where Claude's tools may write: a plain place on a disk of this computer, and never over a file that is there
//! unless that was asked for in so many words. One set of rules, for the tools on a project file and for the open
//! program alike. A path is brought into one spelling here before anything else looks at it.
use crate::home::key;
use std::collections::HashSet;
use std::path::{MAIN_SEPARATOR, Path, PathBuf};

/// Names that Windows takes for devices, with any ending and in any folder.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

fn is_device(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let numbered = |word: &str| stem.strip_prefix(word).is_some_and(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"));
    DEVICES.contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

/// A path as a tool was given it, in one spelling: whole, on a disk of this computer, with nothing in it that
/// means another place than the one that is written. Refused: paths that are not whole, other computers and
/// devices (`\\server\share`, `//server/share`, `\\?\`, `\\.\`), `..`, and on Windows the names of devices, a
/// colon after the drive, and names that end in a dot or a space (Windows would silently write to another name).
pub fn plain(text: &str) -> Result<PathBuf, String> {
    let wrong = |why: &str| format!("\"{text}\" cannot be used: {why}. Give the full path of a file on a disk of this computer, like C:/Users/you/Music/song.wav.");
    if text.trim().is_empty() || text.len() > 2048 || text.chars().any(char::is_control) {
        return Err(wrong("it is empty, too long, or has signs in it that no file name has"));
    }
    let slashes = text.trim().replace('\\', "/");
    if slashes.starts_with("//") {
        return Err(wrong("it names another computer or a device, not a file on a disk"));
    }
    let (start, rest) = if cfg!(windows) {
        let drive = slashes.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && slashes[1..].starts_with(":/");
        if !drive {
            return Err(wrong("it is not a full path with its drive"));
        }
        (format!("{}{MAIN_SEPARATOR}", slashes[..2].to_uppercase()), &slashes[3..])
    } else {
        if !slashes.starts_with('/') {
            return Err(wrong("it is not a full path"));
        }
        ("/".to_string(), &slashes[1..])
    };
    let mut path = PathBuf::from(start);
    let mut parts = 0;
    for part in rest.split('/').filter(|part| !part.is_empty() && *part != ".") {
        if part == ".." {
            return Err(wrong("it goes up with \"..\"; write the place itself"));
        }
        if cfg!(windows) && (part.contains(|c| r#":<>"|?*"#.contains(c)) || part.ends_with(['.', ' ']) || is_device(part)) {
            return Err(wrong(&format!("\"{part}\" is no name for a file or folder on Windows")));
        }
        path.push(part);
        parts += 1;
    }
    if parts == 0 {
        return Err(wrong("it names a whole disk, not a file"));
    }
    Ok(path)
}

/// Whether a tool may write this file: nothing is there, or it is one of `own` (the session's project file, or
/// what the session wrote itself; spelled as `home::key` spells), or replacing it was asked for.
pub fn free(target: &Path, own: &HashSet<String>, overwrite: bool) -> Result<(), String> {
    if target.is_dir() {
        return Err(format!("{} is a folder. Give the name of a file in it.", target.display()));
    }
    if target.symlink_metadata().is_ok() && !overwrite && !own.contains(&key(target)) {
        return Err(format!("There is already a file at {}, and it was not replaced. Choose another name, or send overwrite: true if the person wants this file replaced.", target.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_gets_one_spelling_and_strange_ones_are_refused() {
        if cfg!(windows) {
            assert_eq!(plain("c:/Music//./a song.wav"), Ok(PathBuf::from(r"C:\Music\a song.wav")));
            assert_eq!(plain(r" D:\x\y.vodka "), Ok(PathBuf::from(r"D:\x\y.vodka")));
            for strange in [
                r"\\server\share\x.wav", "//localhost/C$/x.wav", r"\\?\C:\x.wav", r"\\.\C:\x.wav", r"\\.\NUL", "C:x.wav", "/x.wav", "x.wav", "C:/", "C:/a/../x.wav", "C:/a/..",
                "C:/NUL", "C:/nul.wav", "C:/Con/x.wav", "C:/a/COM1", "C:/a/lpt9.txt", "C:/a/aux .wav", "C:/a/CONOUT$", "C:/a/x.wav:stream", "C:/a/x.wav::$DATA", "C:/a./x.wav", "C:/a/x.wav.", "C:/a /x.wav", "C:/a/wh?t.wav", "C:/a\n/x.wav", "",
            ] {
                assert!(plain(strange).is_err(), "{strange:?} was taken");
            }
            assert!(plain("C:/a/console.wav").is_ok() && plain("C:/a/com10.wav").is_ok() && plain("C:/a/nulls/x.wav").is_ok(), "names that only begin like a device");
        } else {
            assert_eq!(plain("/home/you//./a song.wav"), Ok(PathBuf::from("/home/you/a song.wav")));
            for strange in ["//server/share/x.wav", "x.wav", "/", "/a/../x.wav", "", "/a\n/x.wav"] {
                assert!(plain(strange).is_err(), "{strange:?} was taken");
            }
        }
        assert!(plain("x/../y.wav").expect_err("no").contains("full path"));
    }

    #[test]
    fn a_file_that_is_there_is_replaced_only_when_asked_or_when_it_is_the_sessions_own() {
        let folder = std::env::temp_dir().join(format!("vodkadaw-target-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("folder");
        let (there, new) = (folder.join("there.wav"), folder.join("new.wav"));
        std::fs::write(&there, b"x").expect("file");
        let nothing = HashSet::new();
        assert!(free(&new, &nothing, false).is_ok());
        assert!(free(&there, &nothing, false).expect_err("taken").contains("overwrite: true"));
        assert!(free(&there, &nothing, true).is_ok());
        assert!(free(&there, &HashSet::from([key(&there)]), false).is_ok());
        assert!(free(&folder, &nothing, true).expect_err("a folder").contains("is a folder"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
