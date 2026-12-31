use super::*;
use crate::{
    ui::{Clipboard, Mods, theme::Theme},
    zone_store::AreaId,
    zones::Rect as Area,
};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};
use windows::Win32::{Graphics::Gdi::HMONITOR, UI::Input::KeyboardAndMouse::*};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-editor-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("FancyZones")).unwrap();
    dir
}

fn monitor(number: i32, width: i32, height: i32) -> Place {
    let id = AreaId { device: "ABC1234".into(), instance: format!("p{number}"), number, serial: "A1".into(), desktop: Guid(1) };
    Place { monitor: HMONITOR::default(), id, rect: Area::new(0, 0, width, height), dpi: 96 }
}

fn editor(root: &Path) -> Editor {
    Editor::with(root, vec![monitor(1, 1000, 600), monitor(2, 600, 1000)], 0)
}

fn start(view: &mut Editor, size: (f32, f32)) -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion, ui.now, ui.clipboard) = (size, false, 1000., Clipboard::Local(String::new()));
    ui.pass(view);
    ui
}

use crate::settings::Argb;

fn find(ui: &Ui, name: &str) -> Id {
    let found = ui.nodes.iter().find(|n| n.name == name);
    found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id
}

fn click(ui: &mut Ui, view: &mut Editor, name: &str) {
    let id = find(ui, name);
    ui.click(view, id);
    ui.pass(view);
}

/// The mouse pressed at `from`, moved to `to` and released.
fn drag(ui: &mut Ui, view: &mut Editor, from: (f32, f32), to: (f32, f32)) {
    ui.now += 1000.;
    ui.mouse_down(view, from, false);
    ui.mouse_move(view, to);
    ui.mouse_up(view, to);
    ui.pass(view);
}

fn key(ui: &mut Ui, view: &mut Editor, focus: &str, key: VIRTUAL_KEY, mods: Mods) {
    let id = find(ui, focus);
    ui.set_focus(id, true);
    ui.key(view, key.0, mods);
    ui.pass(view);
}

fn file(root: &Path, name: &str) -> Value {
    Store::read(&root.join("FancyZones").join(name)).unwrap()
}

fn done(root: PathBuf) {
    let _ = fs::remove_dir_all(root);
}

#[test]
fn looking_writes_nothing_and_cuts_no_text() {
    let root = temp("look");
    let mut view = editor(&root);
    for size in [SIZE, MIN_SIZE] {
        let ui = start(&mut view, size);
        assert!(ui.cut.is_empty(), "{size:?}: {:?}", ui.cut);
    }
    assert_eq!(fs::read_dir(root.join("FancyZones")).unwrap().count(), 0);
    done(root);
}

#[test]
#[ignore = "changes the language of the other tests: run it alone"]
fn no_text_is_cut_in_every_language() {
    let root = temp("languages");
    for tag in ["en", "es", "fr", "de", "it", "pt", "ja", "zh", "ru"] {
        crate::lang::set(crate::lang::of_tag(tag));
        let mut view = editor(&root);
        for size in [SIZE, MIN_SIZE] {
            let ui = start(&mut view, size);
            assert!(ui.cut.is_empty(), "{tag} {size:?}: {:?}", ui.cut);
        }
    }
    crate::lang::set(crate::lang::Lang::En);
    done(root);
}

#[test]
fn templates_are_applied_changed_and_made_default() {
    let root = temp("templates");
    let mut view = editor(&root);
    let mut ui = start(&mut view, (980., 2000.));
    click(&mut ui, &mut view, tr("Columns", "Columnas"));
    let applied = &file(&root, "applied-layouts.json")["applied-layouts"];
    assert_eq!(applied[0]["applied-layout"], json!({"uuid": Guid::default().to_string(), "type": "columns", "show-spacing": true, "spacing": 16, "zone-count": 3, "sensitivity-radius": 20}));
    assert_eq!(applied[0]["device"]["monitor-instance"], "p1");

    view.change(LayoutData { zone_count: 5, show_spacing: false, ..view.applied() });
    assert_eq!(file(&root, "applied-layouts.json")["applied-layouts"][0]["applied-layout"]["zone-count"], 5);
    assert_eq!(view.store.templates()[2].zone_count, 5, "remembered for the next time");
    ui.pass(&mut view);
    click(&mut ui, &mut view, tr("Default for vertical", "Predeterminado vertical"));
    let defaults = file(&root, "default-layouts.json");
    assert_eq!(defaults["default-layouts"][0], json!({"monitor-configuration": "vertical", "layout": {"uuid": "", "type": "columns", "show-spacing": false, "spacing": 16, "zone-count": 5, "sensitivity-radius": 20}}));
    // The module reads the same values back.
    let store = ZoneStore::new(root.join("FancyZones"));
    assert_eq!(store.default_layout(true).zone_count, 5);
    done(root);
}

#[test]
fn custom_layouts_are_created_edited_renamed_and_deleted() {
    let root = temp("custom");
    fs::write(root.join("FancyZones/custom-layouts.json"), r#"{"custom-layouts":[{"uuid":"{00000000-0000-0000-0000-000000000007}","name":"Unreadable","type":"future"}]}"#).unwrap();
    let mut view = editor(&root);
    let mut ui = start(&mut view, (980., 2000.));
    click(&mut ui, &mut view, tr("Priority grid", "Cuadrícula con prioridad"));
    click(&mut ui, &mut view, tr("Duplicate", "Duplicar"));
    let name = format!("{} (1)", tr("Priority grid", "Cuadrícula con prioridad"));
    click(&mut ui, &mut view, &name);
    let id = view.applied().uuid;
    assert_eq!(view.store.custom(id).map(|c| c.data.zone_count), Some(3));
    view.duplicate(Which::Custom(id));
    assert!(view.store.custom.iter().any(|c| c.name.ends_with("(2)")));

    view.set_key(id, Some(3));
    assert_eq!(file(&root, "layout-hotkeys.json"), json!({"layout-hotkeys": [{"key": 3, "layout-id": id.to_string()}]}));
    view.rename(id, "Mine");
    ui.pass(&mut view);

    // Split the middle zone with the keyboard and save.
    click(&mut ui, &mut view, tr("Edit zones", "Editar zonas"));
    assert_eq!(ui.full, Some((0, 0, 1000, 600)));
    ui.size = (1000., 600.);
    ui.pass(&mut view);
    key(&mut ui, &mut view, &format!("{} 2", tr("Zone", "Zona")), VK_S, Mods::default());
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert!(ui.full.is_none() && view.screen.is_none());
    let store = ZoneStore::new(root.join("FancyZones"));
    let c = store.custom(id).unwrap();
    assert_eq!((c.name.as_str(), c.data.zone_count), ("Mine", 4));
    assert_eq!(c.shape, Shape::Grid { rows: vec![5000, 5000], columns: vec![2500, 5000, 2500], map: vec![vec![0, 1, 3], vec![0, 2, 3]] });
    assert_eq!(store.applied[0].1.zone_count, 4);

    ui.size = (980., 2000.);
    ui.pass(&mut view);
    click(&mut ui, &mut view, tr("Delete", "Eliminar"));
    let confirm = ui.nodes.iter().rfind(|n| n.name == tr("Delete", "Eliminar")).unwrap().id;
    ui.click(&mut view, confirm);
    let store = ZoneStore::new(root.join("FancyZones"));
    assert!(store.custom(id).is_none() && store.hotkeys.is_empty());
    assert_eq!(store.applied[0].1.kind, Kind::Blank);
    let names: Vec<Value> = file(&root, "custom-layouts.json")["custom-layouts"].as_array().unwrap().iter().map(|c| c["name"].clone()).collect();
    assert_eq!(names[0], "Unreadable", "what cannot be read is kept");
    assert_eq!(names.len(), 2);
    done(root);
}

#[test]
fn a_new_grid_is_split_resized_and_merged_with_the_mouse() {
    let root = temp("grid");
    let mut view = editor(&root);
    let mut ui = start(&mut view, (980., 2000.));
    click(&mut ui, &mut view, tr("New layout", "Nuevo diseño"));
    click(&mut ui, &mut view, tr("Create", "Crear"));
    ui.size = (1000., 600.);
    ui.pass(&mut view);
    let grid = |view: &Editor| match &view.screen.as_ref().unwrap().shape() {
        Shape::Grid { rows, columns, map } => (rows.clone(), columns.clone(), map.clone()),
        _ => panic!(),
    };
    // A click splits with a flat line where the pointer is.
    drag(&mut ui, &mut view, (300., 400.), (300., 400.));
    assert_eq!(grid(&view), (vec![6667, 3333], vec![10000], vec![vec![0], vec![1]]));
    // Dragging the edge moves it.
    drag(&mut ui, &mut view, (500., 400.), (500., 300.));
    assert_eq!(grid(&view).0, [5000, 5000]);
    // Dragging across both zones offers to merge them.
    drag(&mut ui, &mut view, (200., 500.), (200., 200.));
    assert_eq!(grid(&view).0, [5000, 5000]);
    click(&mut ui, &mut view, tr("Merge", "Combinar"));
    assert_eq!(grid(&view), (vec![10000], vec![10000], vec![vec![0]]));
    click(&mut ui, &mut view, tr("Cancel", "Cancelar"));
    assert!(view.screen.is_none() && view.store.custom.is_empty(), "cancelled layouts are not kept");
    done(root);
}

#[test]
fn a_canvas_is_moved_and_resized() {
    let root = temp("canvas");
    let mut view = editor(&root);
    let mut ui = start(&mut view, (980., 2000.));
    view.new = ("C".into(), true);
    view.start_new(&mut ui);
    ui.size = (1000., 600.);
    ui.pass(&mut view);
    let zones = |view: &Editor| match view.screen.as_ref().unwrap().shape() {
        Shape::Canvas { zones, .. } => zones.clone(),
        _ => panic!(),
    };
    assert_eq!(zones(&view), [[100, 100, 400, 240]]);
    drag(&mut ui, &mut view, (300., 300.), (500., 310.));
    assert_eq!(zones(&view), [[300, 110, 400, 240]]);
    // The bottom right corner.
    drag(&mut ui, &mut view, (697., 347.), (797., 447.));
    assert_eq!(zones(&view), [[300, 110, 500, 340]]);
    key(&mut ui, &mut view, &format!("{} 1", tr("Zone", "Zona")), VK_RIGHT, Mods { ctrl: true, ..Default::default() });
    assert_eq!(zones(&view)[0][0], 301);
    click(&mut ui, &mut view, tr("Add zone", "Añadir zona"));
    assert_eq!(zones(&view).len(), 2);
    key(&mut ui, &mut view, &format!("{} 2", tr("Zone", "Zona")), VK_DELETE, Mods::default());
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    let saved = &file(&root, "custom-layouts.json")["custom-layouts"][0];
    assert_eq!((&saved["name"], &saved["type"]), (&json!("C"), &json!("canvas")));
    assert_eq!(saved["info"], json!({"ref-width": 1000, "ref-height": 600, "zones": [{"X": 301, "Y": 110, "width": 500, "height": 340}], "sensitivity-radius": 20}));
    done(root);
}

#[test]
fn copies_are_numbered() {
    assert_eq!(copy_name("A", ["A"].into_iter()), "A (1)");
    assert_eq!(copy_name("A (1)", ["A", "A (1)", "A (7)", "B (9)"].into_iter()), "A (8)");
}

/// `cargo test capture -- --ignored`: pictures of the editor under the target folder.
#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture_editor() {
    use crate::settings_ui::tests::capture::shot;
    for (name, canvas, edit) in [("zones", false, false), ("zones-grid", false, true), ("zones-canvas", true, true)] {
        let root = temp(name);
        let mut view = editor(&root);
        view.apply(Which::Template(5));
        view.duplicate(Which::Template(if canvas { 1 } else { 5 }));
        let layout = view.store.custom[0].clone();
        view.apply(Which::Custom(layout.data.uuid));
        view.set_key(layout.data.uuid, Some(1));
        let size = if edit { (1000., 600.) } else { SIZE };
        shot(name, size, false, {
            let root = root.clone();
            move || {
                let mut view = editor(&root);
                if edit {
                    let mut screen = full::Screen::new(view.store.custom[0].clone());
                    screen.fit((1000, 600));
                    view.screen = Some(screen);
                }
                Box::new(view)
            }
        });
        done(root);
    }
}
