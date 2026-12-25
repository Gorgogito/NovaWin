//! Start menu shortcuts named in the language of the installer. One already there is kept under whatever name an earlier
//! language gave it (a pin refers to its path); removing finds it under any of the names, and only if it is ours.
use super::{run, start_lnk, wintools_links::names};
use novawin_common::tables;
use std::path::Path;

/// `names`: every name the shortcut may have. `icon`: its number in `exe`.
pub(crate) fn link_any(preferred: &str, names: &[&str], exe: &Path, args: &str, icon: usize, remove: bool) -> Result<(), String> {
    let quote = |p: &Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
    let all = names.iter().map(|n| quote(&start_lnk(n))).collect::<Vec<_>>().join(",");
    let script = format!("& {{\n{}\n}} {} '{args}' {icon} {} @({all}) ${remove}", include_str!("wintools-link.ps1"), quote(exe), quote(&start_lnk(preferred)));
    run("powershell", &["-NoProfile", "-NonInteractive", "-Command", &script])
}

/// `en`: the English name, one of `APP_LINKS`.
pub(crate) fn start_link(en: &'static str, exe: &Path, args: &str) -> Result<(), String> {
    link_any(tables::start_name(en), &names(en, en), exe, args, 0, false)
}

pub(crate) fn start_unlink(en: &'static str, exe: &Path, args: &str) -> Result<(), String> {
    link_any(tables::start_name(en), &names(en, en), exe, args, 0, true)
}
