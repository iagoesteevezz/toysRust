//! "Paste with AI" on Advanced Paste's page, under its fields: the key, the model, the test and where the text goes.
use super::{cards::{Art, Card, Col}, pages::Field, *};
use crate::{modules::advanced_paste::ai, ui::widgets::{Kind as Button, Tone}};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct State {
    /// A key being typed, and the credential it is for.
    typed: Option<(String, String)>,
    /// The settings being tried, and the answer when it arrives.
    test: Option<(ai::Settings, Receiver<ai::Found>)>,
    result: Option<(ai::Settings, Tone, String)>,
    /// The models of the server with this credential.
    models: Option<(String, Vec<String>)>,
    error: Option<String>,
}

impl State {
    /// To Windows, never to a file.
    pub fn save_key(&mut self) {
        let Some((name, key)) = self.typed.take() else { return };
        let key = key.trim();
        if !key.is_empty() && !key.chars().any(char::is_control) {
            self.error = ai::save_key(&name, key).err();
            self.result = None;
            self.models = None;
        }
    }
    /// Asks the service for its models, which also tells whether it works.
    fn ask(&mut self, settings: &ai::Settings) {
        let (send, receive) = std::sync::mpsc::channel();
        let tried = settings.clone();
        std::thread::spawn(move || {
            let _ = send.send(ai::test(&tried));
        });
        (self.test, self.result) = (Some((settings.clone(), receive)), None);
    }
}

impl Settings {
    /// The key and the model. The key goes first, as the list of models may need it.
    pub(super) fn ai_model(&mut self, ui: &mut Ui, c: &mut Col, i: usize, f: &'static Field, on: bool) {
        let settings = ai::Settings::read(&Props(&self.data.docs[i]));
        let server = ai::server(&settings);
        ui.label = Default::default();
        // Nothing to tell about an address that has not been typed yet.
        if let Err(e) = &server
            && !settings.address.is_empty()
        {
            c.y += ui.info(c.x, c.y, c.w, Tone::Bad, e) + 2.;
        }
        let forbidden = server.as_ref().ok().and_then(ai::forbidden);
        if let Some(no) = &forbidden {
            c.y += ui.info(c.x, c.y, c.w, Tone::Warn, no) + 2.;
        }
        let usable = on && server.is_ok() && forbidden.is_none();
        let name = server.as_ref().map(|s| s.key_name.clone()).unwrap_or_default();
        if !matches!(settings.provider.as_str(), "ollama" | "lmstudio") {
            let saved = !name.is_empty() && ai::load_key(&name).is_some();
            let enabled = on && !name.is_empty();
            let remove = tr("Remove key", "Quitar la clave");
            let width = 240. + if saved { ui.button_width(remove, None) + 8. } else { 0. };
            let desc = if saved {
                tr("A key is saved in Windows. Type another to replace it.", "Hay una clave guardada en Windows. Escribe otra para cambiarla.")
            } else {
                tr("Windows keeps it for you. It is not written in the settings.", "Windows la guarda por ti. No se escribe en los ajustes.")
            };
            let at = cards::card(ui, c, &Card { desc, control: width, enabled, ..Card::new(tr("Key", "Clave")) });
            let id = ui.id("ai-key");
            let value = self.ai.typed.as_ref().filter(|t| t.0 == name).map_or("", |t| &t.1).to_string();
            let typed = ui.text_box(id, rect(at.x, at.y, 240., at.h), &value, BoxOpts { placeholder: if saved { "••••••••" } else { "" }, secret: true, enabled, ..Default::default() });
            match typed {
                Typed::No => {}
                Typed::Changed(key) => self.ai.typed = Some((name.clone(), key)),
                Typed::Done(key) => {
                    self.ai.typed = Some((name.clone(), key));
                    self.ai.save_key();
                    if usable && self.ai.error.is_none() && ai::load_key(&name).is_some() {
                        self.ai.ask(&settings);
                    }
                    ui.reset_text(id);
                    ui.wake_at(ui.now);
                }
            }
            if saved && ui.button(ui.id("ai-remove"), rect(at.x + 248., at.y, at.w - 248., at.h), remove, None, Button::Standard, enabled) {
                ai::delete_key(&name);
                (self.ai.result, self.ai.models) = (None, None);
                ui.wake_at(ui.now);
            }
        }
        if let Some(e) = &self.ai.error {
            c.y += ui.info(c.x, c.y, c.w, Tone::Bad, e) + 2.;
        }
        if let Some((tried, answer)) = self.ai.test.as_ref().and_then(|(s, r)| Some((s.clone(), r.try_recv().ok()?))) {
            self.ai.result = Some((tried.clone(), if answer.0 { Tone::Good } else { Tone::Bad }, answer.1));
            self.ai.test = None;
            self.ai.models = ai::server(&tried).ok().filter(|_| !answer.2.is_empty()).map(|s| (s.key_name, answer.2));
        }
        let title = tr("Model", "Modelo");
        let id = ui.id(f.key);
        if let Some((_, models)) = self.ai.models.clone().filter(|m| m.0 == name) {
            let desc = tr("Those the service has. For translating or summarizing, a small and fast one is enough.", "Los que tiene el servicio. Para traducir o resumir basta con uno pequeño y rápido.");
            let at = cards::card(ui, c, &Card { desc, control: 300., enabled: usable, ..Card::new(title) });
            let names: Vec<&str> = models.iter().map(String::as_str).collect();
            if let Some(n) = ui.dropdown(id, at, &names, ai::find(&models, &settings.model), usable) {
                self.pending = Some((i, f, models[n].clone()));
                self.flush();
                // It is in the list that the service has just given.
                self.ai.result = Some((ai::Settings { model: models[n].clone(), ..settings }, Tone::Good, ai::works().into()));
                ui.wake_at(ui.now);
            }
        } else {
            let choose = tr("Choose from the list", "Elegir de la lista");
            let busy = self.ai.test.is_some();
            let width = ui.button_width(choose, None);
            let desc = tr("Its name as the service writes it.", "Su nombre tal como lo escribe el servicio.");
            let at = cards::card(ui, c, &Card { desc, control: 248. + width, enabled: on, ..Card::new(title) });
            let typed = ui.text_box(id, rect(at.x, at.y, 240., at.h), &settings.model, BoxOpts { mono: true, enabled: on, ..Default::default() });
            self.typed(typed, i, f);
            if ui.button(ui.id("ai-models"), rect(at.x + 248., at.y, width, at.h), choose, None, Button::Standard, usable && !busy) {
                self.flush();
                self.ai.ask(&ai::Settings::read(&Props(&self.data.docs[i])));
                ui.wake_at(ui.now + 200.);
            }
        }
        ui.label = Default::default();
    }

    pub(super) fn paste_ai(&mut self, ui: &mut Ui, c: &mut Col, i: usize) {
        let p = Props(&self.data.docs[i]);
        let on = self.data.enabled(i) && p.bool("ai_enabled", false);
        let settings = ai::Settings::read(&p);
        let server = ai::server(&settings);
        let usable = on && server.as_ref().is_ok_and(|s| ai::forbidden(s).is_none());
        let busy = self.ai.test.is_some();
        if busy {
            ui.wake_at(ui.now + 200.);
        }
        let button = if busy { tr("Testing…", "Probando…") } else { tr("Test", "Probar") };
        let control = ui.button_width(button, None).max(100.);
        let desc = tr("Asks the service for its list of models. None of your text is sent.", "Pide al servicio su lista de modelos. No se envía ningún texto tuyo.");
        let at = cards::card(ui, c, &Card { art: Art::Glyph('\u{E945}'), desc, control, enabled: usable, ..Card::new(tr("Test the connection", "Probar la conexión")) });
        if ui.button(ui.id("ai-test"), at, button, None, Button::Standard, usable && !busy) {
            self.ai.ask(&settings);
            ui.wake_at(ui.now + 200.);
        }
        ui.label = Default::default();
        if let Some((_, tone, text)) = self.ai.result.as_ref().filter(|r| r.0 == settings) {
            c.y += ui.info(c.x, c.y + 2., c.w, *tone, text) + 4.;
        }
        if let Ok(server) = &server {
            let text = if server.online {
                format!("{} {}", tr("When you ask, the copied text is sent over the internet to:", "Cuando lo pides, el texto copiado se envía por internet a:"), server.host)
            } else {
                tr("The copied text goes to a program on this computer and does not leave it.", "El texto copiado va a un programa de este equipo y no sale de él.").to_string()
            };
            c.y += ui.info(c.x, c.y + 2., c.w, Tone::Info, &text) + 4.;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::{capture::shot, start, temp}, *};
    use std::path::Path;

    fn root(name: &str, provider: &str, address: &str) -> PathBuf {
        let root = temp(name);
        let v = |v: Value| json!({ "value": v });
        Store::write(&root.join("settings.json"), &json!({"enabled": {"AdvancedPaste": true}})).unwrap();
        Store::write(&root.join("AdvancedPaste").join("settings.json"), &json!({"properties": {"ai_enabled": v(json!(true)), "ai_provider": v(json!(provider)), "ai_address": v(json!(address)), "ai_model": v(json!("some-model"))}})).unwrap();
        root
    }

    fn page(root: &Path) -> Settings {
        let mut view = Settings::new(Data::new(root.to_path_buf(), true), HWND::default());
        view.page = Page::Module(ALL.iter().position(|m| m.key == "AdvancedPaste").unwrap());
        view
    }

    #[test]
    fn the_key_goes_to_windows_and_not_to_the_files() {
        let root = root("ai-key", "other", "https://test.invalid/v1");
        let name = ai::server(&ai::Settings::read(&Props(&Store::read(&root.join("AdvancedPaste").join("settings.json")).unwrap()))).unwrap().key_name;
        assert!(name.starts_with("ToysRustTest/"));
        let mut view = page(&root);
        view.ai.typed = Some((name.clone(), " sk-secret ".into()));
        view.flush();
        let saved = ai::load_key(&name);
        let mut ui = start(&mut view, (1000., 3000.));
        let has = |ui: &Ui, what: &str| ui.nodes.iter().any(|n| n.name.contains(what));
        let shown = (has(&ui, "Remove key"), format!("{:?}", ui.nodes).contains("sk-secret"));
        let remove = ui.nodes.iter().find(|n| n.name.contains("Remove key")).map(|n| n.id);
        if let Some(id) = remove {
            ui.click(&mut view, id);
        }
        let left = ai::load_key(&name);
        ai::delete_key(&name);
        assert_eq!((saved.as_deref(), shown, left), (Some("sk-secret"), (true, false), None));
        let files = std::fs::read_to_string(root.join("AdvancedPaste").join("settings.json")).unwrap();
        assert!(!files.contains("sk-secret"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_model_is_chosen_from_those_of_the_service() {
        let root = root("ai-models", "other", "http://127.0.0.1:1/v1");
        let mut view = page(&root);
        let i = ALL.iter().position(|m| m.key == "AdvancedPaste").unwrap();
        let settings = ai::Settings::read(&Props(&view.data.docs[i]));
        let (send, receive) = std::sync::mpsc::channel();
        send.send((false, "not in its list".into(), vec!["one".into(), "two".into()])).unwrap();
        view.ai.test = Some((settings, receive));
        let mut ui = start(&mut view, (1000., 3000.));
        let model = ui.nodes.iter().find(|n| n.name.starts_with("Model") && matches!(n.role, crate::ui::Role::Combo { .. })).expect("a list").id;
        ui.click(&mut view, model);
        ui.pass(&mut view);
        let two = ui.nodes.iter().find(|n| n.name == "two").unwrap().id;
        ui.click(&mut view, two);
        let now = ai::Settings::read(&Props(&Store::read(&root.join("AdvancedPaste").join("settings.json")).unwrap()));
        assert_eq!(now.model, "two");
        assert!(view.ai.result.as_ref().is_some_and(|r| r.0 == now && r.2 == ai::works()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "needs a desktop: opens windows off screen"]
    fn capture_paste_ai() {
        // Keeps Windows' factories alive between the windows, whose threads end.
        let _com = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
        let other = root("shot-ai-other", "other", "http://example.com/v1");
        let here = root("shot-ai-here", "ollama", "");
        let cloud = root("shot-ai-cloud", "gemini", "");
        for (language, suffix) in [("en-US", ""), ("ar-SA", "-ar")] {
            for theme in ["", "-light"] {
                for (name, root) in [("here", &here), ("cloud", &cloud), ("other", &other)] {
                    crate::lang::set(crate::lang::of_tag(language));
                    let root = root.clone();
                    let name: &'static str = format!("ai-page-{name}{suffix}{theme}").leak();
                    shot(name, (1000., 1000.), false, move || {
                        let mut view = page(&root);
                        // Scrolled to the group.
                        view.target = Some((ALL.iter().position(|m| m.key == "AdvancedPaste").unwrap(), "ai_enabled"));
                        if name.starts_with("ai-page-cloud") {
                            view.ai.models = Some(("ToysRustTest/AI/gemini".into(), vec!["some-model".into(), "other-model".into()]));
                        }
                        Box::new(view)
                    });
                }
            }
        }
    }
}
