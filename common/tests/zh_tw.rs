//! Exercise the production language cache without writing the user's NovaWin settings.
use std::{env, fs, process::Command};
use novawin_common::{Lang, lang, reload_lang, shortcuts::Action, tables};

#[test]
fn language_switch_preserves_commands_and_refreshes_labels() {
    let root = env::temp_dir().join(format!("novawin-tw-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let dir = root.join("NovaWin");
    fs::create_dir(&dir).unwrap();
    let status = Command::new(env::current_exe().unwrap())
        .args(["--ignored", "--exact", "isolated_switch"])
        .env("ProgramData", &root)
        .env("NOVAWIN_TEST_ROOT", &root)
        .status().unwrap();
    // Windows extensions may create their own directories under the isolated ProgramData.
    fs::remove_dir_all(&root).unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "run with an isolated ProgramData from the parent test"]
fn isolated_switch() {
    let root = std::path::PathBuf::from(env::var_os("NOVAWIN_TEST_ROOT").unwrap());
    assert_eq!(Some(root.as_os_str()), env::var_os("ProgramData").as_deref());
    for (tag, want, label) in [
        ("en", Lang::En, "Open search"),
        ("\u{feff}zh-TW\r\n", Lang::ZhTw, "開啟檔案搜尋"),
        ("zh_CN", Lang::Zh, "打开文件搜索"),
        ("zh-Hant", Lang::ZhTw, "開啟檔案搜尋"),
        ("invalid", Lang::Es, "Abrir búsqueda"),
    ] {
        fs::write(root.join("NovaWin/lang.txt"), tag).unwrap();
        reload_lang();
        assert_eq!(lang(), want);
        assert_eq!(Action::SearchOpen.label(), label);
        assert_eq!(Action::SearchOpen.id(), "search.open");
        assert_eq!(tables::start_name("NovaWin Notepad"), match want { Lang::ZhTw => "NovaWin 記事本", Lang::Es => "NovaWin Bloc de notas", _ => "NovaWin Notepad" });
        assert_eq!(tables::start_name("My Notepad"), "My Notepad");
        if want == Lang::ZhTw {
            assert_eq!(tables::extra("Notepad", "Notepad"), "記事本");
            assert_eq!(tables::extra("NovaWin Notepad", "NovaWin Notepad"), "NovaWin 記事本");
            assert_eq!(tables::extra("File search", "File search"), "檔案搜尋");
        }
    }
}
