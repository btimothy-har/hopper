//! Puts files that are inside the binary where another program can read them.

use std::fs;
use std::io;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Component, Path, PathBuf};

/// Writes `files`, each a relative path and what it holds, into a folder below `root` and answers with that folder.
///
/// The folder is named after what is in it. A new version of the files gets a folder of its own, so what a running
/// session reads never changes. Files that are there already are left alone, and one that somebody changed is put
/// back.
pub fn unpack(root: &Path, files: &[(&str, &[u8])]) -> io::Result<PathBuf> {
    let folder = root.join(name(files));
    for (path, contents) in files {
        let inside = Path::new(path);
        let is_inside = inside
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
        if !is_inside {
            let what = format!("{path} does not stay in its folder");
            return Err(io::Error::new(io::ErrorKind::InvalidInput, what));
        }
        write(&folder.join(inside), contents)?;
    }
    Ok(folder)
}

/// The name of the folder that [`unpack`] puts these files into. It also tells any other list of names and bytes from
/// another.
pub fn name(files: &[(&str, &[u8])]) -> String {
    format!("{:016x}", name_of(files))
}

/// Through a file beside it, so that nobody ever reads half of one.
fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|there| there == contents) {
        return Ok(());
    }
    let parent = path.parent().unwrap_or(Path::new("/"));
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)?;
    let bits = crate::Random::bits(&crate::SystemRandom);
    let beside = parent.join(format!(".{bits:016x}"));
    let done = fs::write(&beside, contents).and_then(|()| fs::rename(&beside, path));
    if done.is_err() {
        let _ = fs::remove_file(&beside);
    }
    done
}

/// FNV-1a. It only has to tell versions apart, and must be the same in every build.
fn name_of(files: &[(&str, &[u8])]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut add = |bytes: &[u8]| {
        // The length keeps two neighbouring texts from passing for one.
        for byte in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for (path, contents) in files {
        add(path.as_bytes());
        add(contents);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_folder::Folder;

    #[test]
    fn each_version_has_a_folder_of_its_own() {
        let root = Folder::new("unpack");
        let old = unpack(&root.0, &[("a/b.txt", b"one"), ("c", b"two")]).unwrap();
        let new = unpack(&root.0, &[("a/b.txt", b"one"), ("c", b"three")]).unwrap();
        assert_ne!(old, new);
        assert_eq!(fs::read_to_string(old.join("a/b.txt")).unwrap(), "one");
        assert_eq!(fs::read_to_string(old.join("c")).unwrap(), "two");
        assert_eq!(fs::read_to_string(new.join("c")).unwrap(), "three");
        assert_ne!(name_of(&[("ab", b"c")]), name_of(&[("a", b"bc")]));
    }

    #[test]
    fn unpacking_again_mends_and_does_not_touch_the_rest() {
        let root = Folder::new("unpack-again");
        let files: [(&str, &[u8]); 3] = [("kept", b"one"), ("changed", b"two"), ("gone", b"three")];
        let folder = unpack(&root.0, &files).unwrap();
        let written = |name: &str| fs::metadata(folder.join(name)).unwrap().modified().unwrap();
        let before = written("kept");
        fs::write(folder.join("changed"), "other").unwrap();
        fs::remove_file(folder.join("gone")).unwrap();
        assert_eq!(unpack(&root.0, &files).unwrap(), folder);
        assert_eq!(written("kept"), before);
        for (name, contents) in files {
            assert_eq!(fs::read(folder.join(name)).unwrap(), contents);
        }
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 3);
    }

    #[test]
    fn a_path_that_leads_out_is_refused() {
        let root = Folder::new("unpack-out");
        for path in ["../x", "/x", "a/../../x"] {
            assert!(unpack(&root.0, &[(path, b"")]).is_err(), "{path}");
        }
    }
}
