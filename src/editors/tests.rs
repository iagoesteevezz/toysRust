//! The windows worked through without a screen, on temporary files only.
//! `cargo test editors -- --ignored` draws them off screen and saves pictures under the target folder.
use super::*;
use crate::settings::Argb;
use std::fs;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-editors-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn start_ui(view: &mut impl View, size: (f32, f32)) -> Ui {
    let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
    (ui.size, ui.motion, ui.now, ui.clipboard) = (size, false, 1000., Clipboard::Local(String::new()));
    ui.pass(view);
    ui
}

fn node(ui: &Ui, name: &str) -> Id {
    let found = ui.nodes.iter().rev().find(|n| n.name == name);
    found.unwrap_or_else(|| panic!("{name}: {:?}", ui.nodes.iter().map(|n| &n.name).collect::<Vec<_>>())).id
}

fn click(ui: &mut Ui, view: &mut impl View, name: &str) {
    let id = node(ui, name);
    ui.click(view, id);
    ui.pass(view);
}

fn write(ui: &mut Ui, view: &mut impl View, name: &str, text: &str) {
    let id = node(ui, name);
    ui.focus_to(view, id, false);
    ui.set_value(view, Ev::SetText(id, text.into()));
    ui.pass(view);
}

fn fits(ui: &Ui, what: &str) {
    // Paths and file contents may be trimmed anywhere.
    let cut: Vec<_> = ui.cut.iter().filter(|t| !t.contains('\\')).collect();
    assert!(cut.is_empty(), "{what}: {cut:?}");
}

fn sample_hosts(dir: &Path) -> (hosts_window::HostsWindow, PathBuf) {
    fs::create_dir_all(dir.join("etc")).unwrap();
    let path = dir.join("etc").join("hosts");
    fs::write(&path, "# Sample\r\n10.0.0.1 alpha.example # first\r\n# 10.0.0.2 beta.example\r\n10.0.0.3 alpha.example\r\n::1 localhost\r\n").unwrap();
    fs::create_dir_all(dir.join("Hosts")).unwrap();
    let settings = serde_json::json!({"properties": {"BackupPath": dir.join("backups")}});
    Store::write(&dir.join("Hosts").join("settings.json"), &settings).unwrap();
    (hosts_window::HostsWindow::new(path.clone(), dir.to_path_buf(), true), path)
}

#[test]
fn hosts_are_edited_and_saved() {
    let dir = temp("hosts");
    let (mut view, path) = sample_hosts(&dir);
    let mut ui = start_ui(&mut view, (960., 680.));
    fits(&ui, "warning");
    click(&mut ui, &mut view, tr("Accept", "Aceptar"));
    fits(&ui, "list");
    click(&mut ui, &mut view, &format!("{} beta.example", tr("Active", "Activa")));
    assert!(fs::read_to_string(&path).unwrap().contains("\r\n10.0.0.2 beta.example\r\n"));
    assert_eq!(fs::read_dir(dir.join("backups")).unwrap().count(), 1);
    click(&mut ui, &mut view, tr("New entry", "Nueva entrada"));
    write(&mut ui, &mut view, tr("IP address", "Dirección IP"), "10.0.0.4");
    write(&mut ui, &mut view, tr("Host names, separated by spaces (9 at most)", "Nombres de host, separados por espacios (9 como mucho)"), "gamma.example");
    fits(&ui, "new entry");
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.ends_with("10.0.0.4 gamma.example\r\n"), "{text:?}");
    click(&mut ui, &mut view, tr("Delete", "Eliminar"));
    click(&mut ui, &mut view, tr("Yes", "Sí"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("gamma") && text.starts_with("# Sample\r\n10.0.0.1"), "{text}");
    click(&mut ui, &mut view, tr("Additional lines", "Líneas adicionales"));
    write(&mut ui, &mut view, tr("Additional lines", "Líneas adicionales"), "# one\n# two");
    fits(&ui, "additional lines");
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert!(fs::read_to_string(&path).unwrap().starts_with("# one\r\n# two\r\n10.0.0.1"));
    // Another program changes the file meanwhile: what is open is of before, and must not be saved over it.
    click(&mut ui, &mut view, tr("Additional lines", "Líneas adicionales"));
    let theirs = format!("# theirs\r\n{}", fs::read_to_string(&path).unwrap());
    fs::write(&path, &theirs).unwrap();
    view.notice(&mut ui, Notice::Signal);
    ui.now += 1.;
    ui.pass(&mut view);
    assert!(!ui.any_popup());
    // A narrow window with the filters in use.
    write(&mut ui, &mut view, &format!("{} {}", tr("Filter by", "Filtrar por"), tr("Host names", "Nombres de host")), "alpha");
    ui.size = (640., 420.);
    ui.pass(&mut view);
    fits(&ui, "narrow");
    assert!(ui.nodes.iter().any(|n| n.name.ends_with("alpha.example")) && !ui.nodes.iter().any(|n| n.name.ends_with("beta.example")));
    fs::remove_dir_all(dir).unwrap();
}

fn sample_env(dir: &Path) -> env_window::EnvWindow {
    use env::{Profile, Var};
    let memory = env::fake::Memory::of(&[("Path", r"C:\Tools;C:\tools\;C:\Other"), ("TEMP", r"C:\Temp"), ("JAVA_HOME", "old")], &[("OS", "Windows_NT"), ("PATH", r"C:\Windows")]);
    let profile = Profile { id: "1".into(), name: "Work".into(), enabled: false, variables: vec![(Var::new("JAVA_HOME", r"C:\Java"), false)] };
    env::write_profiles(&dir.join("EnvironmentVariables").join("profiles.json"), &[profile]).unwrap();
    env_window::EnvWindow::new(Box::new(memory), dir.to_path_buf(), true, false)
}

#[test]
fn variables_and_profiles_are_edited() {
    let dir = temp("env");
    let mut view = sample_env(&dir);
    let mut ui = start_ui(&mut view, (900., 700.));
    fits(&ui, "variables");
    let saved = |dir: &Path| env::read_profiles(&dir.join("EnvironmentVariables").join("profiles.json")).unwrap();
    click(&mut ui, &mut view, &format!("{} Work", tr("Apply", "Aplicar")));
    assert!(saved(&dir)[0].enabled);
    click(&mut ui, &mut view, tr("Applied variables", "Variables aplicadas"));
    fits(&ui, "applied");
    click(&mut ui, &mut view, tr("Variables", "Variables"));
    click(&mut ui, &mut view, &format!("{} Path", tr("Edit", "Editar")));
    fits(&ui, "path editor");
    click(&mut ui, &mut view, tr("Remove duplicates", "Quitar duplicados"));
    click(&mut ui, &mut view, &format!("{} 2", tr("Move up", "Subir")));
    write(&mut ui, &mut view, &format!("{} 2", tr("Entry", "Entrada")), r"C:\Mine");
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    click(&mut ui, &mut view, &format!("{} Work", tr("Delete", "Eliminar")));
    click(&mut ui, &mut view, tr("Yes", "Sí"));
    assert!(saved(&dir).is_empty());
    click(&mut ui, &mut view, tr("New profile", "Nuevo perfil"));
    write(&mut ui, &mut view, tr("Profile name", "Nombre del perfil"), "Home");
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    click(&mut ui, &mut view, &format!("{} Home", tr("Add to", "Añadir a")));
    write(&mut ui, &mut view, tr("Name", "Nombre"), "EDITOR");
    write(&mut ui, &mut view, tr("Value", "Valor"), "ed");
    click(&mut ui, &mut view, tr("Save", "Guardar"));
    assert_eq!(saved(&dir)[0].variables, [(env::Var::new("EDITOR", "ed"), false)]);
    ui.size = (600., 440.);
    ui.pass(&mut view);
    fits(&ui, "narrow");
    let user = view.user_variables();
    assert!(user.contains(&("Path".into(), r"C:\Other;C:\Mine".into())) && user.contains(&("JAVA_HOME".into(), "old".into())), "{user:?}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn registry_files_are_previewed_edited_and_written() {
    let dir = temp("registry");
    let file = dir.join("sample.reg");
    fs::write(&file, reg::encode("Windows Registry Editor Version 5.00\n\n[HKEY_CURRENT_USER\\Software\\Sample]\n\"Name\"=\"value\"\n")).unwrap();
    let mut view = reg_window::RegWindow::new(Some(file.clone()), true);
    let mut ui = start_ui(&mut view, (1000., 700.));
    fits(&ui, "preview");
    click(&mut ui, &mut view, "Sample");
    assert!(ui.nodes.iter().any(|n| n.name == "HKEY_CURRENT_USER"));
    let text = tr("File contents", "Contenido del archivo");
    write(&mut ui, &mut view, text, "Windows Registry Editor Version 5.00\n\n[HKCU\\Other]\n\"n\"=dword:1\n");
    assert!(ui.nodes.iter().any(|n| n.name == "Other"));
    // Asked before anything is written, and the text is saved first.
    click(&mut ui, &mut view, tr("Write to registry", "Escribir en el Registro"));
    fits(&ui, "confirm");
    view.import = |f| Err(f.display().to_string());
    click(&mut ui, &mut view, tr("Write", "Escribir"));
    assert!(reg::decode(&fs::read(&file).unwrap()).contains("[HKCU\\Other]\r\n"));
    assert!(ui.nodes.iter().any(|n| n.name == tr("Write as administrator", "Escribir como administrador")));
    // Unsaved changes are not thrown away without asking.
    write(&mut ui, &mut view, text, "nonsense");
    click(&mut ui, &mut view, tr("New", "Nuevo"));
    fits(&ui, "unsaved");
    click(&mut ui, &mut view, tr("Don't save", "No guardar"));
    ui.size = (680., 440.);
    ui.pass(&mut view);
    fits(&ui, "narrow");
    assert!(reg::decode(&fs::read(&file).unwrap()).contains("Other"));
    fs::remove_dir_all(dir).unwrap();
}

fn sample_registry(dir: &Path) -> reg_window::RegWindow {
    let file = dir.join("sample.reg");
    fs::write(&file, reg::encode("Windows Registry Editor Version 5.00\n\n[HKEY_CURRENT_USER\\Software\\Sample]\n@=\"default\"\n\"Count\"=dword:0000002a\n\"Path\"=hex(2):25,00,41,00,25,00,00,00\n\"Bad\"=nonsense\n\n[-HKEY_CURRENT_USER\\Software\\Old]\n")).unwrap();
    reg_window::RegWindow::new(Some(file), true)
}

fn sample_not_found(dir: &Path) -> not_found_window::NotFoundWindow {
    use not_found_window::Job;
    // Nothing is run: the answers are made up.
    let runner: not_found_window::Runner = |job| Ok(match job {
        Job::Check => "ps:ok\n".into(),
        Job::Install => "module:ok\n".into(),
        _ => String::new(),
    });
    not_found_window::NotFoundWindow::new(dir.join("PowerShell").join("profile.ps1"), runner, 0)
}

/// Lets the worker thread finish and shows what it found.
fn wait(ui: &mut Ui, view: &mut not_found_window::NotFoundWindow) {
    std::thread::sleep(std::time::Duration::from_millis(100));
    ui.pass(view);
}

#[test]
fn command_not_found_is_added_to_a_profile_and_removed() {
    let dir = temp("notfound");
    let mut view = sample_not_found(&dir);
    let mut ui = start_ui(&mut view, (640., 600.));
    wait(&mut ui, &mut view);
    fits(&ui, "checked");
    click(&mut ui, &mut view, &format!("Command Not Found: {}", tr("Install", "Instalar")));
    wait(&mut ui, &mut view);
    let profile = dir.join("PowerShell").join("profile.ps1");
    assert!(fs::read_to_string(&profile).unwrap().contains("Import-Module -Name Microsoft.WinGet.CommandNotFound"));
    ui.size = (480., 420.);
    ui.pass(&mut view);
    fits(&ui, "installed");
    click(&mut ui, &mut view, &format!("Command Not Found: {}", tr("Uninstall", "Desinstalar")));
    assert!(!fs::read_to_string(&profile).unwrap().contains("CommandNotFound"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture() {
    use crate::settings_ui::tests::capture::shot;
    let dir = temp("capture");
    let d = dir.clone();
    shot("hosts", (960., 600.), false, move || Box::new(sample_hosts(&d).0));
    let d = dir.clone();
    shot("environment", (900., 700.), false, move || Box::new(sample_env(&d)));
    let d = dir.clone();
    shot("registry", (1000., 640.), false, move || Box::new(sample_registry(&d)));
    let d = dir.clone();
    shot("not-found", (640., 480.), false, move || Box::new(sample_not_found(&d)));
    fs::remove_dir_all(dir).unwrap();
}
