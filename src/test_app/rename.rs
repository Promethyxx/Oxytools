use super::*;

#[test]
fn the_rename_tab_edits_the_rules_and_renames_the_files() -> Outcome {
    let dir = folder("rename_tab")?;
    let original = dir.join("holiday.JPG");
    std::fs::write(&original, b"x")?;
    let mut app = app(&dir);
    app.core.selection.module_actif = ModuleType::Rename;
    app.core.selection.current_files = vec![original.clone()];
    let lang = app.core.lang;
    let mut screen = Screen::new(&mut app);
    for section in [
        lang.rename_find_replace,
        lang.rename_insert,
        lang.rename_delete_range,
        lang.rename_numbering,
        lang.rename_case,
        lang.rename_clean,
        lang.rename_extension,
    ] {
        screen.click(&mut app, section)?;
    }

    screen.click(&mut app, lang.rename_find_replace)?;
    screen.click(&mut app, lang.rename_multiple)?;
    app.core.rename.multi_find = "holi".into();
    app.core.rename.multi_replace = "work".into();
    screen.click(&mut app, "➕")?;
    app.core.rename.multi_find = "day".into();
    screen.click(&mut app, "➕")?;
    assert_eq!(app.core.rename.cfg.replace_list.rules.len(), 2);
    screen.click_nth(&mut app, "▼", 0)?;
    assert_eq!(app.core.rename.cfg.replace_list.rules[0].find, "day");
    screen.click_nth(&mut app, "▲", 1)?;
    assert_eq!(app.core.rename.cfg.replace_list.rules[0].find, "holi");
    let bins = screen.found("🗑").len();
    screen.click_nth(&mut app, "🗑", bins - 1)?;
    assert_eq!(app.core.rename.cfg.replace_list.rules.len(), 1);

    app.core.rename.last_list_path = Some(dir.join("rules.tsv"));
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, "✖")?;
    assert!(app.core.rename.last_list_path.is_none());

    let xml = dir.join("sets.xml");
    std::fs::write(
        &xml,
        "<Set Name=\"one\"><![CDATA[a\tb]]></Set><CurrentList><![CDATA[c\td]]></CurrentList>",
    )?;
    for (button, found) in [("one", Some("a")), ("CurrentList", Some("c")), ("✖", None)] {
        app.core.rename.cfg.replace_list.rules.clear();
        app.core.rename.ant_sets = vec!["one".into()];
        app.core.rename.ant_path = Some(xml.clone());
        screen.step(&mut app, Vec::new());
        screen.click(&mut app, button)?;
        assert!(app.core.rename.ant_sets.is_empty(), "{button}");
        let first = app.core.rename.cfg.replace_list.rules.first();
        assert_eq!(first.map(|r| r.find.as_str()), found, "{button}");
    }
    screen.click(&mut app, "🗑")?;
    assert!(app.core.rename.cfg.replace_list.rules.is_empty());
    screen.click(&mut app, lang.rename_simple)?;

    app.core.rename.cfg.num_enabled = true;
    app.core.rename.cfg.ext_mode = crate::modules::rename::ExtMode::Replace;
    screen.click(&mut app, lang.rename_case)?;
    screen.click(&mut app, "UPPERCASE")?;
    app.core.rename.cfg = crate::modules::rename::RenameConfig {
        case_enabled: true,
        case_mode: crate::modules::rename::CaseMode::Upper,
        ..Default::default()
    };
    screen.step(&mut app, Vec::new());
    screen.click(&mut app, lang.rename_apply)?;
    assert_eq!(entries(&dir, "holiday.jpg")?, ["HOLIDAY.JPG"]);

    let undo = lang.rename_undo.replace("{}", "1");
    screen.click(&mut app, &undo)?;
    assert_eq!(entries(&dir, "holiday.jpg")?, ["holiday.JPG"]);

    screen.click(&mut app, lang.rename_reset)?;
    assert!(!app.core.rename.cfg.case_enabled);
    screen.click(&mut app, lang.clear_all)?;
    assert!(app.core.selection.current_files.is_empty());
    Ok(())
}

#[test]
fn every_rename_rule_changes_the_name_as_announced() {
    use crate::modules::rename::{
        CaseMode, ExtMode, NumPos, PosOrigin, RenameConfig, ReplaceList, preview,
    };
    let name = |file: &str, cfg: &RenameConfig| {
        preview(&[PathBuf::from(file)], cfg)
            .into_iter()
            .map(|(_, n)| n)
            .collect::<String>()
    };
    for (mode, expected) in [
        (CaseMode::Unchanged, "hELLO wORLD"),
        (CaseMode::Lower, "hello world"),
        (CaseMode::Upper, "HELLO WORLD"),
        (CaseMode::Title, "Hello World"),
        (CaseMode::Sentence, "Hello world"),
    ] {
        assert!(!mode.label().is_empty());
        let cfg = RenameConfig {
            case_enabled: true,
            case_mode: mode,
            ..Default::default()
        };
        assert_eq!(name("hELLO wORLD", &cfg), expected);
    }
    for (mode, expected) in [
        (ExtMode::Unchanged, "a.TxT"),
        (ExtMode::Lower, "a.txt"),
        (ExtMode::Upper, "a.TXT"),
        (ExtMode::Replace, "a.md"),
        (ExtMode::Remove, "a"),
    ] {
        assert!(!mode.label().is_empty());
        let cfg = RenameConfig {
            ext_enabled: true,
            ext_mode: mode.clone(),
            ext_new: ".md".into(),
            ..Default::default()
        };
        assert_eq!(name("a.TxT", &cfg), expected);
        if mode != ExtMode::Replace {
            assert_eq!(name("a", &cfg), "a");
        }
    }
    for origin in [PosOrigin::FromStart, PosOrigin::FromEnd] {
        assert!(!origin.label().is_empty());
    }
    let cleaned = RenameConfig {
        strip_chars: "#".into(),
        strip_leading_dots: true,
        strip_double_spaces: true,
        strip_trailing_spaces: true,
        ..Default::default()
    };
    assert_eq!(name("..#a    b # .txt", &cleaned), "a b.txt");
    let numbered = RenameConfig {
        num_enabled: true,
        num_padding: 0,
        num_start: 7,
        num_pos: NumPos::Prefix,
        num_sep: "-".into(),
        insert_enabled: true,
        insert_from_end: true,
        insert_text: "+".into(),
        delete_enabled: true,
        delete_from_end: true,
        delete_count: 1,
        ..Default::default()
    };
    assert_eq!(name("abc.txt", &numbered), "7-abc.txt");
    let mut list = ReplaceList::new();
    list.add("a+", "b");
    list.rules.iter_mut().for_each(|r| r.use_regex = true);
    list.add("", "ignored");
    list.move_up(0);
    list.move_down(9);
    list.remove(9);
    assert_eq!(list.apply("aaac"), "bc");
}

#[test]
fn rename_lists_are_saved_and_loaded_back() -> Outcome {
    use crate::modules::rename::ReplaceList;
    let dir = folder("rename_lists")?;
    let tsv = dir.join("rules.tsv");
    let mut list = ReplaceList::new();
    list.add("a\tb", "c\nd");
    list.save(&tsv)?;
    let loaded = ReplaceList::load(&tsv)?;
    assert_eq!(loaded.apply("a\tb"), "c\nd");
    let mut spaced = ReplaceList::new();
    spaced.add(" copy", "");
    spaced.add("#", " ");
    spaced.save(&tsv)?;
    assert_eq!(ReplaceList::load(&tsv)?.apply("a#b copy"), "a b");

    std::fs::write(&tsv, "# comment\n\nlonely\nx\ty\n")?;
    assert_eq!(ReplaceList::load(&tsv)?.rules.len(), 1);
    assert!(ReplaceList::load(&dir.join("none")).is_err());
    assert!(list.save(&dir.join("no/such/folder.tsv")).is_err());

    let xml = dir.join("ant.xml");
    std::fs::write(&xml, "<Set Name=\"one\"><![CDATA[a\tb\n\n\tz]]></Set>")?;
    assert_eq!(ReplaceList::list_ant_renamer_sets(&xml)?, ["one"]);
    assert_eq!(
        ReplaceList::load_ant_renamer_xml(&xml, None)?.rules.len(),
        1
    );
    assert!(ReplaceList::load_ant_renamer_xml(&xml, Some("two")).is_err());
    for broken in [
        "<none/>",
        "<CurrentList></CurrentList>",
        "<CurrentList><![CDATA[a",
    ] {
        std::fs::write(&xml, broken)?;
        assert!(
            ReplaceList::load_ant_renamer_xml(&xml, None).is_err(),
            "{broken}"
        );
    }
    Ok(())
}

#[test]
fn renaming_reports_conflicts_and_undo_reports_what_it_cannot_restore() -> Outcome {
    use crate::modules::rename::{apply_renames, undo_renames};
    let dir = folder("rename_errors")?;
    let first = dir.join("first");
    let taken = dir.join("taken");
    std::fs::write(&first, b"1")?;
    std::fs::write(&taken, b"2")?;
    let results = apply_renames(&[
        (first.clone(), "taken".into()),
        (first.clone(), "first".into()),
        (dir.join("missing"), "other".into()),
    ]);
    let ok: Vec<bool> = results.iter().map(|r| r.success).collect();
    assert_eq!(ok, [false, true, false]);

    let done = apply_renames(&[(first.clone(), "moved".into())]);
    std::fs::write(&first, b"3")?;
    assert!(!undo_renames(&done).iter().any(|r| r.success));
    std::fs::remove_file(dir.join("moved"))?;
    assert!(!undo_renames(&done).iter().any(|r| r.success));
    Ok(())
}

fn entries(dir: &Path, name: &str) -> std::io::Result<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let file = entry?.file_name().to_string_lossy().into_owned();
        if file.eq_ignore_ascii_case(name) {
            found.push(file);
        }
    }
    found.sort();
    Ok(found)
}

#[test]
fn renaming_can_change_only_the_case_of_a_name() -> Outcome {
    use crate::modules::rename::{apply_renames, undo_renames};
    let dir = folder("rename_case_only")?;
    let file = dir.join("photo.jpg");
    std::fs::write(&file, b"1")?;
    let done = apply_renames(&[(file.clone(), "PHOTO.jpg".into())]);
    assert!(done.iter().all(|r| r.success));
    assert_eq!(entries(&dir, "photo.jpg")?, ["PHOTO.jpg"]);
    assert!(undo_renames(&done).iter().all(|r| r.success));
    assert_eq!(entries(&dir, "photo.jpg")?, ["photo.jpg"]);

    #[cfg(target_os = "linux")]
    {
        let other = dir.join("PHOTO.jpg");
        std::fs::write(&other, b"2")?;
        let refused = apply_renames(&[(file.clone(), "PHOTO.jpg".into())]);
        assert!(!refused.iter().any(|r| r.success));
        assert_eq!(std::fs::read(&other)?, b"2");
    }
    Ok(())
}
