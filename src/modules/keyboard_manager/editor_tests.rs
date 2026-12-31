use super::editor::*;
use crate::{app::tr, settings::{Argb, Store}, ui::{theme::Theme, *}};
use serde_json::json;
use std::{fs, path::PathBuf};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-kbm-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(super::KEY)).unwrap();
    dir
}

fn start(view: &mut Editor, size: (f32, f32)) -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion, ui.now, ui.clipboard) = (size, false, 1000., Clipboard::Local(String::new()));
    ui.pass(view);
    ui
}

fn click(ui: &mut Ui, view: &mut Editor, name: &str) {
    let found = ui.nodes.iter().find(|n| n.name == name);
    let id = found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id;
    ui.click(view, id);
    ui.pass(view);
}

fn sample(root: &std::path::Path) {
    let file = json!({
        "remapKeys": {"inProcess": [{"originalKeys": "20", "newRemapKeys": "162"}]},
        "remapShortcuts": {"global": [{"originalKeys": "260;80", "operationType": 1, "runProgramFilePath": "C:\\Tools\\program.exe", "unicodeText": "*Unsupported*"}],
            "appSpecific": [{"originalKeys": "17;65", "newRemapKeys": "17;66", "targetApp": "notepad.exe"}]},
    });
    Store::write(&root.join(super::KEY).join("default.json"), &file).unwrap();
}

#[test]
fn the_keys_recorded_become_a_combination() {
    let mut r = Recorder::default();
    assert!(!r.key(0x0D, false), "a key held from before is released normally");
    for (code, down) in [(0xA3, true), (0x41, true), (0x41, true), (0x41, false)] {
        assert!(r.key(code, down));
    }
    assert!(!r.done);
    r.key(0xA3, false);
    assert!(r.done);
    assert_eq!(r.codes(), [0x11, 0x41]);
    // The next press starts again, and a key alone keeps its side.
    r.key(0x5C, true);
    r.key(0x5C, false);
    assert_eq!(r.codes(), [0x5C]);
}

#[test]
fn a_mapping_is_added_disabled_and_deleted_in_powertoys_files() {
    let root = temp("edit");
    let file = root.join(super::KEY).join("default.json");
    let mut view = Editor::new(root.clone(), true);
    let mut ui = start(&mut view, (900., 3000.));
    click(&mut ui, &mut view, tr("Add mapping", "Añadir asignación"));
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert!(view.error.is_some() && view.draft.is_some(), "nothing to save yet");
    let d = view.draft.as_mut().unwrap();
    (d.from, d.keys) = (vec![65], vec![66]);
    ui.pass(&mut view);
    // A stops existing, so it is said before saving.
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert!(view.draft.is_some() && !file.exists());
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert!(view.draft.is_none(), "{:?}", view.error);
    assert_eq!(Store::read(&file).unwrap()["remapKeys"]["inProcess"], json!([{"originalKeys": "65", "newRemapKeys": "66"}]));
    let id = view.entries[0].ids[0].clone();
    let toggle = ui.nodes.iter().find(|n| matches!(n.role, Role::Toggle(true))).unwrap().id;
    ui.click(&mut view, toggle);
    ui.pass(&mut view);
    assert_eq!(Store::read(&file).unwrap()["remapKeys"]["inProcess"], json!([]));
    let editor = Store::read(&root.join(super::KEY).join("editorSettings.json")).unwrap();
    assert_eq!(editor["ShortcutSettingsDictionary"][&id]["IsActive"], false);
    assert_eq!(Editor::new(root.clone(), true).entries.len(), 1, "it is still there, disabled");
    ui.pass(&mut view);
    click(&mut ui, &mut view, &format!("{} A", tr("Delete", "Eliminar")));
    assert_eq!(Editor::new(root.clone(), true).entries.len(), 1, "it asks first");
    click(&mut ui, &mut view, tr("Yes", "Sí"));
    assert!(Editor::new(root.clone(), true).entries.is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn mappings_are_shown_in_the_order_chosen() {
    let root = temp("sort");
    let path = root.join(super::KEY);
    let one = |keys: &str, app: &str| json!({"originalKeys": keys, "newRemapKeys": "17;90", "targetApp": app});
    let file = json!({"remapShortcuts": {"global": [one("18;66", ""), one("17;65", "")], "appSpecific": [one("17;65", "notepad.exe"), one("17;65", "code.exe")]}});
    Store::write(&path.join("default.json"), &file).unwrap();
    let mut view = Editor::new(root.clone(), true);
    let shown = |v: &Editor| v.sorted(false).into_iter().map(|i| (v.entries[i].m.from[1], v.entries[i].m.app.clone())).collect::<Vec<_>>();
    let added = shown(&view);
    let mut ui = start(&mut view, (900., 3000.));
    click(&mut ui, &mut view, tr("Sort mappings", "Ordenar asignaciones"));
    click(&mut ui, &mut view, tr("From Z to A", "De la Z a la A"));
    assert_eq!(Store::read(&path.join("editorSettings.json")).unwrap()["SortOrder"], 2);
    let mut view = Editor::new(root.clone(), true);
    let down = shown(&view);
    assert_eq!(down.len(), 4);
    view.sort = 1;
    let up = shown(&view);
    assert_eq!(up.iter().rev().collect::<Vec<_>>(), down.iter().collect::<Vec<_>>());
    let apps: Vec<_> = up.iter().filter(|u| u.0 == 65).map(|u| u.1.as_str()).collect();
    assert_eq!(apps, ["", "code.exe", "notepad.exe"]);
    view.sort = 0;
    assert_eq!(shown(&view), added);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn every_kind_of_mapping_lays_out() {
    let root = temp("layout");
    sample(&root);
    let mut view = Editor::new(root.clone(), true);
    for size in [(900., 3000.), (600., 3000.)] {
        let mut ui = start(&mut view, size);
        assert!(ui.cut.is_empty(), "{:?}", ui.cut);
        view.draft = None;
        click(&mut ui, &mut view, tr("Add mapping", "Añadir asignación"));
        for kind in 0..5 {
            let d = view.draft.as_mut().unwrap();
            (d.kind, d.from) = (kind, vec![0x11, 0x10, 0x41]);
            ui.pass(&mut view);
            assert!(ui.cut.is_empty(), "kind {kind} at {size:?}: {:?}", ui.cut);
        }
        view.draft = None;
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn keyboard_windows() {
    let root = temp("capture");
    sample(&root);
    let data = root.clone();
    crate::settings_ui::tests::capture::shot("keyboard-list", (900., 620.), false, move || Box::new(Editor::new(data, true)));
    let data = root.clone();
    crate::settings_ui::tests::capture::shot("keyboard-edit", (900., 820.), false, move || {
        let mut view = Editor::new(data, true);
        view.edit_first();
        Box::new(view)
    });
    fs::remove_dir_all(root).unwrap();
}
