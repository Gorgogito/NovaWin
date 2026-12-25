//! What NovaWin's programs leave in the user's folders and in ProgramData. With the last plugin gone, caches and logs go
//! (`Clean::Caches`); the user's settings go only when asked for (`rollback --yes --delete-settings`). Both go by lists of
//! known names: anything else stays, and a folder is removed only when it is empty.
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Clean {
    Caches,
    Settings,
}

/// The folders of the signed-in user and of the PC.
pub(crate) struct Places {
    pub roaming: PathBuf,
    pub local: PathBuf,
    pub data: PathBuf,
}

// Made again whenever it is needed: names below %LOCALAPPDATA% and %APPDATA%. `*` stands for any text.
const LOCAL_CACHES: &[&str] = &[r"rs-shell\wallpaper.bmp", r"rs-shell\log.txt", r"rs-search\content.bin", r"rs-search\index-*.bin", r"rs-du\clean-log.txt", r"NovaWin\*-crash.log", r"reshell\*.log", r"reshell\*.txt"];
const ROAMING_CACHES: &[&str] = &[r"topbar-taskband\pins.log"];
// The user's choices. Not listed on purpose, so they stay: notepad-session (unsaved text), regedit-backups and rs-search's
// registry backups, store (projects the user installed), novawin-purge (the list of what was removed for good).
const LOCAL_SETTINGS: &[&str] = &[r"NovaWin\IconLayouts", r"NovaWin\search-history.tsv", r"NovaWin\run-history.txt", r"NovaWin\notifications.tsv", r"NovaWin\notifications.quiet", r"NovaWin\disk-start.txt", r"NovaWin\gamma-base.bin"];
const ROAMING_SETTINGS: &[&str] = &["topbar-*.txt", "novawin-*.txt", "launcher-hotkey.txt", "topbar-taskband", "rust-explorer", "rtaskmgr", "NovaWin"];
const DATA_SETTINGS: &[&str] = &["NovaWin"];
// Removed when nothing is left in them.
const LOCAL_DIRS: &[&str] = &["rs-shell", "rs-search", "rs-du", "reshell", "NovaWin"];
const ROAMING_DIRS: &[&str] = &["topbar-taskband", "rust-explorer", "NovaWin"];
const DATA_DIRS: &[&str] = &["novawin-debloat", "NovaWin"];

fn matches(name: &str, pattern: &str) -> bool {
    let (name, pattern) = (name.to_lowercase(), pattern.to_lowercase());
    match pattern.split_once('*') {
        Some((head, tail)) => name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail),
        None => name == pattern,
    }
}

/// A folder that is really there: this runs elevated in a place the user can write to, so a link is not followed.
fn real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn remove(base: &Path, pattern: &str) {
    let (dir, name) = match pattern.rsplit_once('\\') {
        Some((d, n)) => (base.join(d), n),
        None => (base.to_path_buf(), pattern),
    };
    if !real_dir(&dir) {
        return;
    }
    for e in fs::read_dir(&dir).into_iter().flatten().flatten().filter(|e| matches(&e.file_name().to_string_lossy(), name)) {
        let p = e.path();
        let _ = if real_dir(&p) { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
    }
}

pub(crate) fn clean(p: &Places, what: Clean) {
    let mut lists = vec![(&p.local, LOCAL_CACHES), (&p.roaming, ROAMING_CACHES)];
    if what == Clean::Settings {
        lists.extend([(&p.local, LOCAL_SETTINGS), (&p.roaming, ROAMING_SETTINGS), (&p.data, DATA_SETTINGS)]);
    }
    for (base, names) in lists {
        names.iter().for_each(|n| remove(base, n));
    }
    for (base, dirs) in [(&p.local, LOCAL_DIRS), (&p.roaming, ROAMING_DIRS), (&p.data, DATA_DIRS)] {
        for d in dirs {
            let _ = fs::remove_dir(base.join(d)); // only succeeds when empty
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> (PathBuf, Places) {
        let root = std::env::temp_dir().join(format!("novawin-leftovers-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let p = Places { roaming: root.join("roaming"), local: root.join("local"), data: root.join("data") };
        for f in [r"local\rs-shell\wallpaper.bmp", r"local\rs-search\index-C.bin", r"local\rs-search\backup.reg", r"local\NovaWin\topbar-crash.log",
            r"local\NovaWin\IconLayouts\auto-00.layout", r"local\NovaWin\notepad-session\1.txt", r"local\Other\log.txt", r"roaming\topbar-start.txt",
            r"roaming\topbar-taskband\pins.log", r"roaming\topbar-taskband\backup\Edge.lnk", r"roaming\NovaWin\search-pins.txt", r"roaming\topbar-notes.docx",
            r"data\NovaWin\lang.txt", r"data\novawin-purge\log.txt"] {
            let f = root.join(f);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, "x").unwrap();
        }
        fs::create_dir_all(root.join(r"data\novawin-debloat")).unwrap();
        (root, p)
    }

    #[test]
    fn caches_go_and_settings_stay() {
        let (root, p) = sample("caches");
        clean(&p, Clean::Caches);
        let there = |f: &str| root.join(f).exists();
        assert!(!there(r"local\rs-shell") && !there(r"local\rs-search\index-C.bin") && !there(r"local\NovaWin\topbar-crash.log"));
        assert!(!there(r"data\novawin-debloat") && !there(r"roaming\topbar-taskband\pins.log"));
        assert!(there(r"roaming\topbar-start.txt") && there(r"roaming\topbar-taskband\backup\Edge.lnk") && there(r"local\NovaWin\IconLayouts\auto-00.layout"));
        assert!(there(r"local\rs-search\backup.reg") && there(r"data\NovaWin\lang.txt") && there(r"local\Other\log.txt"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn settings_go_when_asked_but_not_the_users_own_files() {
        let (root, p) = sample("settings");
        clean(&p, Clean::Settings);
        let there = |f: &str| root.join(f).exists();
        assert!(!there(r"roaming\topbar-start.txt") && !there(r"roaming\topbar-taskband") && !there(r"roaming\NovaWin") && !there(r"data\NovaWin"));
        assert!(!there(r"local\NovaWin\IconLayouts"));
        for kept in [r"local\NovaWin\notepad-session\1.txt", r"local\rs-search\backup.reg", r"data\novawin-purge\log.txt", r"local\Other\log.txt", r"roaming\topbar-notes.docx"] {
            assert!(there(kept), "{kept}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_star_stands_for_any_text() {
        assert!(matches("Index-C.bin", "index-*.bin") && matches("topbar-.txt", "topbar-*.txt") && matches("NovaWin", "novawin"));
        assert!(!matches("index.bin", "index-*.bin") && !matches("mytopbar-a.txt", "topbar-*.txt"));
    }
}
