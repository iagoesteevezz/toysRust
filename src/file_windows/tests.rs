//! `cargo test file_windows -- --ignored` draws the three windows off screen and saves what they
//! look like under the target folder.
use super::*;
use crate::settings_ui::tests::capture::shot;
use crate::{settings::Argb, ui::theme::Theme};

fn files(root: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(root.join("photos")).unwrap();
    ["photo 1.jpg", "photo 2.png", "animation.gif", "notes.txt"].iter().map(|n| {
        let p = root.join("photos").join(n);
        std::fs::write(&p, b"x").unwrap();
        p
    }).chain([root.join("photos")]).collect()
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("toysrust-files-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_windows_lay_out_without_cut_texts() {
    let root = temp("layout");
    let paths = files(&root);
    let views = [
        (rename::sample(root.join("PowerRename"), &paths), (1100., 1400.)),
        (resize::sample(root.clone(), paths.clone(), false), (460., 900.)),
        (resize::sample(root.clone(), paths.clone(), true), (380., 900.)),
        (locksmith::sample(root.clone(), paths[..1].to_vec()), (720., 520.)),
    ];
    for (n, (mut view, size)) in views.into_iter().enumerate() {
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion, ui.now) = (size, false, 1000.);
        ui.pass(&mut *view);
        // Paths are long enough to be trimmed anywhere.
        let cut: Vec<_> = ui.cut.iter().filter(|t| !t.contains('\\')).collect();
        assert!(cut.is_empty(), "window {n}: {cut:?}");
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "changes the language of the other tests: run it alone"]
fn the_smallest_rename_window_in_every_language() {
    let root = temp("languages");
    let paths = files(&root);
    for tag in ["en", "es", "fr", "de", "it", "pt", "ja", "zh", "ru"] {
        crate::lang::set(crate::lang::of_tag(tag));
        let mut view = rename::sample(root.join("PowerRename"), &paths);
        let mut ui = Ui::new(Theme::plain(true, Argb::rgb(0x4CC2FF))).unwrap();
        (ui.size, ui.motion, ui.now) = ((820., 480.), false, 1000.);
        ui.pass(&mut *view);
        let cut: Vec<_> = ui.cut.iter().filter(|t| !t.contains('\\')).collect();
        assert!(cut.is_empty(), "{tag}: {cut:?}");
    }
    crate::lang::set(crate::lang::Lang::En);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "needs a desktop: opens windows off screen"]
fn capture() {
    let root = temp("capture");
    let paths = files(&root);
    let (r, p) = (root.clone(), paths.clone());
    shot("rename", (1100., 720.), false, move || rename::sample(r.join("PowerRename"), &p));
    let (r, p) = (root.clone(), paths.clone());
    shot("resize", (460., 640.), false, move || resize::sample(r, p, false));
    let (r, p) = (root.clone(), paths.clone());
    shot("resize-custom", (460., 640.), false, move || resize::sample(r, p, true));
    let (r, p) = (root.clone(), paths.clone());
    shot("locksmith", (720., 520.), false, move || locksmith::sample(r, p[..2].to_vec()));
    std::fs::remove_dir_all(root).unwrap();
}
