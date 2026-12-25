use novawin_common::{Lang, tables};

/// (Russian name, English name, tool); the position + 1 is the icon in wintools.exe.
pub(crate) const WT_LINKS: [(&str, &str, &str); 8] = [
    ("Блокнот NovaWin", "NovaWin Notepad", "notepad"),
    ("Калькулятор NovaWin", "NovaWin Calculator", "calc"),
    ("Редактор реестра NovaWin", "NovaWin Registry Editor", "regedit"),
    ("Просмотр событий NovaWin", "NovaWin Event Viewer", "events"),
    ("Диспетчер устройств NovaWin", "NovaWin Device Manager", "devices"),
    ("Управление дисками NovaWin", "NovaWin Disk Management", "disks"),
    ("Плеер NovaWin", "NovaWin Player", "player"),
    ("Уведомления NovaWin", "NovaWin Notifications", "notify"),
];

/// The shortcuts of the other programs (English names).
#[cfg(test)]
const APP_LINKS: [&str; 7] = ["NovaWin Disk", "NovaWin Settings", "NovaWin Explorer", "NovaWin Shortcuts", "NovaWin Updater", "Task manager", "Photo viewer"];

pub(crate) fn names(ru: &'static str, en: &'static str) -> Vec<&'static str> {
    // A pin may use an earlier UI language. Keep the two original names and
    // follow the installer's language cycle, including future additions.
    let mut names = vec![ru, en];
    let mut lang = Lang::En;
    loop {
        if let Some(name) = tables::text(lang, en) {
            if !names.contains(&name) { names.push(name); }
        }
        lang = lang.next();
        if lang == Lang::En { break; }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program_has_its_own_spanish_name() {
        let mut all: std::collections::HashSet<_> = WT_LINKS.iter().filter_map(|(_, en, _)| tables::text(Lang::Es, en)).collect();
        for en in APP_LINKS.into_iter().chain(["Rust Explorer"]) {
            let name = tables::text(Lang::Es, en).unwrap_or_else(|| panic!("{en}: no Spanish name"));
            assert!(!name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']), "{name}");
            assert!(all.insert(name), "duplicate shortcut: {name}");
            assert!(names(en, en).contains(&name) && names(en, en).contains(&en));
        }
    }

    #[test]
    fn every_language_has_a_known_shortcut_for_each_tool() {
        let mut all = std::collections::HashSet::new();
        for (ru, en, tool) in WT_LINKS {
            let candidates = names(ru, en);
            let mut lang = Lang::En;
            loop {
                let fallback = if lang == Lang::Ru { ru } else { en };
                let name = tables::text(lang, en).unwrap_or(fallback);
                assert!(candidates.contains(&name), "{tool}: {lang:?} {name}");
                assert!(name.contains("NovaWin") && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']));
                if !matches!(lang, Lang::Ru | Lang::En) {
                    assert!(tables::text(lang, en).is_some(), "{tool}: {lang:?} missing");
                }
                lang = lang.next();
                if lang == Lang::En { break; }
            }
            assert!(candidates.contains(&en) && candidates.contains(&ru));
            for name in candidates {
                assert!(all.insert(name.to_lowercase()), "duplicate shortcut: {name}");
            }
        }
    }
}
