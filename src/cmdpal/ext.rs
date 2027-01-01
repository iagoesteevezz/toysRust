//! Third-party extensions of Command Palette: the packages that declare the
//! `com.microsoft.commandpalette` app extension serve WinRT objects from their own process. They are
//! asked from one thread of their own, so a slow or hung extension never stops the palette; it only
//! receives plain data, and names the commands by number.
use super::{sdk::*, settings::Pin};
use crate::app::log_err;
use std::{collections::HashMap, sync::mpsc};
use windows::{
    ApplicationModel::AppExtensions::AppExtensionCatalog,
    Foundation::IPropertyValue,
    Win32::{Foundation::*, System::{Com::*, Threading::SetEvent}},
};
use windows_collections::IMapView;
use windows_core::{Array, IInspectable, Interface, HSTRING, Ref, Result, implement};
use windows_future::IAsyncAction;

const MOST: usize = 500;
pub const POWERTOYS: &str = "Microsoft.PowerToys.";

/// One extension installed: what its package says.
#[derive(Clone, Debug)]
pub struct Installed {
    /// As Command Palette names it in its settings.
    pub id: String,
    pub name: String,
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub handle: u32,
    /// The command's own id, for pins and aliases.
    pub id: String,
    pub title: String,
    pub sub: String,
    /// A glyph of the icon font, or a path or address of a picture.
    pub icon: String,
    /// The font of the glyph, if the extension brings its own.
    pub font: String,
    pub name: String,
    /// It opens a page.
    pub page: bool,
    /// The commands of its menu.
    pub more: Vec<More>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    pub handle: u32,
    pub id: String,
    pub name: String,
    pub page: bool,
}

#[derive(Clone, Debug)]
pub struct Provider {
    pub id: String,
    pub name: String,
    pub commands: Vec<Entry>,
    /// What it offers for the dock.
    pub bands: Vec<Entry>,
}

/// One of the dock's pins with what it shows: the items of its page if it is a list, or itself.
#[derive(Clone, Debug)]
pub struct Shown {
    pub pin: Pin,
    pub items: Vec<Entry>,
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub handle: u32,
    pub title: String,
    pub placeholder: String,
    /// The extension filters what is typed; else the palette does.
    pub dynamic: bool,
    pub loading: bool,
    pub items: Vec<Entry>,
    /// The text of a content page, in pieces: whether each is drawn as it comes, in a monospaced font.
    pub text: Vec<(String, bool)>,
}

/// The blocks of code of a Markdown text, without their fences, and what is between them.
fn blocks(markdown: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = vec![];
    let mut fence: Option<&str> = None;
    for line in markdown.lines() {
        let bare = line.trim_start();
        let run = ['`', '~'].iter().map(|c| bare.len() - bare.trim_start_matches(*c).len()).find(|n| *n >= 3).map(|n| &bare[..n]);
        match (fence, run) {
            // As long as the one that opened it, or longer, and alone.
            (Some(open), Some(run)) if run.starts_with(open) && bare.trim_end() == run => fence = None,
            (None, Some(run)) if !bare[run.len()..].contains('`') => {
                fence = Some(run);
                out.push((String::new(), true));
            }
            _ => {
                if out.last().is_none_or(|b| b.1 != fence.is_some()) {
                    out.push((String::new(), fence.is_some()));
                }
                let text = &mut out.last_mut().unwrap().0;
                *text += line;
                text.push('\n');
            }
        }
    }
    out.retain(|b| !b.0.trim().is_empty());
    out
}

/// What a command asks of the palette once run.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Dismiss,
    GoHome,
    GoBack,
    Hide,
    KeepOpen,
    Toast(String, Box<Outcome>),
    Confirm { question: String, handle: u32 },
}

#[derive(Clone, Debug)]
pub enum Reply {
    Providers(Vec<Provider>),
    /// A page to show, or one already shown that changed.
    Page(Page),
    Done(Outcome),
    Status(String),
    /// The command asked for by its id.
    Found(u32),
    /// The dock's pins found until now, each time one of them changes.
    Bands(Vec<Shown>),
}

pub enum Request {
    /// Starts those installed, but for these.
    Load(Vec<String>),
    /// The same, if they are not the ones already started.
    Installed(Vec<String>),
    /// Runs a command, or opens it if it is a page.
    Run(u32),
    Search(u32, String),
    /// A page said its items changed.
    Changed(u32),
    /// Looks for a command that is not of the home page, such as those inside bands.
    Find(String),
    /// Starts the extensions of these pins of the dock, and only those, and follows their changes until asked again.
    Bands(Vec<Pin>),
    /// A band said its items changed.
    BandChanged(usize),
    /// An item of a band said that it changed: (band, item).
    ItemChanged(usize, usize),
}

/// The properties of an app extension are sets of sets; a string is one of their values.
fn value(set: &IMapView<HSTRING, IInspectable>, name: &str) -> Option<IInspectable> {
    set.Lookup(&name.into()).ok()
}

fn set(object: &IInspectable) -> Option<IMapView<HSTRING, IInspectable>> {
    object.cast::<IMapView<HSTRING, IInspectable>>().ok().or_else(|| object.cast::<windows_collections::IMap<HSTRING, IInspectable>>().ok()?.GetView().ok())
}

/// `CmdPalProvider/Activation/CreateInstance/@ClassId`, once or as a list.
fn classes(properties: &IMapView<HSTRING, IInspectable>) -> Vec<String> {
    let find = || {
        let provider = set(&value(properties, "CmdPalProvider")?)?;
        let activation = set(&value(&provider, "Activation")?)?;
        value(&activation, "CreateInstance")
    };
    let Some(instance) = find() else { return vec![] };
    let class = |o: &IInspectable| value(&set(o)?, "@ClassId")?.cast::<IPropertyValue>().ok()?.GetString().ok().map(|s| s.to_string_lossy());
    if let Some(one) = class(&instance) {
        return vec![one];
    }
    let mut many = Array::new();
    match instance.cast::<IPropertyValue>().and_then(|p| p.GetInspectableArray(&mut many)) {
        Ok(()) => many.iter().flatten().filter_map(class).collect(),
        Err(_) => vec![],
    }
}

/// The extensions installed, without starting any.
pub fn installed() -> Result<Vec<Installed>> {
    let found = AppExtensionCatalog::Open(&"com.microsoft.commandpalette".into())?.FindAllAsync()?.join()?;
    let mut out = vec![];
    for extension in found {
        let read = || -> Result<Installed> {
            let app = extension.AppInfo()?.AppUserModelId()?.to_string_lossy();
            let properties = extension.GetExtensionPropertiesAsync()?.join()?;
            let properties = properties.cast::<windows_collections::IMap<HSTRING, IInspectable>>()?.GetView()?;
            Ok(Installed { id: format!("{app}!{}", extension.Id()?.to_string_lossy()), name: extension.DisplayName()?.to_string_lossy(), classes: classes(&properties) })
        };
        match read() {
            Ok(i) if !i.classes.is_empty() => out.push(i),
            Ok(_) => {}
            Err(e) => log_err("read an extension", Err(e)),
        }
    }
    Ok(out)
}

/// Those to start. Always in the same order, to tell whether they have changed.
fn wanted(disabled: &[String]) -> Result<Vec<Installed>> {
    let mut all = installed()?;
    // PowerToys' own extension would repeat our PowerToys page, and starting it starts PowerToys' program.
    all.retain(|e| !disabled.contains(&e.id) && !e.id.starts_with(POWERTOYS));
    all.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(all)
}

/// An extension hears here about the palette.
#[implement(IExtensionHost)]
struct HostObject(Outbox);

impl IExtensionHost_Impl for HostObject_Impl {
    fn ShowStatus(&self, message: Ref<IStatusMessage>, _: StatusContext) -> Result<IAsyncAction> {
        if let Some(text) = message.as_ref().and_then(|m| m.Message().ok()) {
            self.0.send(Reply::Status(text.to_string_lossy()));
        }
        Ok(IAsyncAction::ready(Ok(())))
    }
    fn HideStatus(&self, _: Ref<IStatusMessage>) -> Result<IAsyncAction> {
        self.0.send(Reply::Status(String::new()));
        Ok(IAsyncAction::ready(Ok(())))
    }
    fn LogMessage(&self, message: Ref<ILogMessage>) -> Result<IAsyncAction> {
        if let Some(text) = message.as_ref().and_then(|m| m.Message().ok()) {
            log_err("extension", Err::<(), _>(text.to_string_lossy()));
        }
        Ok(IAsyncAction::ready(Ok(())))
    }
}

/// Replies to the palette, waking its window.
#[derive(Clone)]
pub struct Outbox {
    pub replies: mpsc::Sender<Reply>,
    /// The event's handle, or 0.
    pub wake: usize,
}

impl Outbox {
    pub fn send(&self, reply: Reply) {
        let _ = self.replies.send(reply);
        if self.wake != 0 {
            let _ = unsafe { SetEvent(HANDLE(self.wake as *mut _)) };
        }
    }
}

fn text(s: Result<HSTRING>) -> String {
    s.map(|s| s.to_string_lossy()).unwrap_or_default()
}

/// An icon and its font, if it is a glyph of one of its own.
fn icon(info: Result<IIconInfo>) -> (String, String) {
    let Ok(data) = info.and_then(|i| i.Dark()) else { return Default::default() };
    let font = || data.cast::<IExtendedAttributesProvider>()?.GetProperties()?.Lookup(&"FontFamily".into())?.cast::<IPropertyValue>()?.GetString();
    (text(data.Icon()), text(font()))
}

fn named(item: &ICommandItem, id: &str) -> bool {
    item.Command().is_ok_and(|c| text(c.Id()) == id)
}

fn bands(provider: &ICommandProvider) -> Vec<ICommandItem> {
    provider.cast::<ICommandProvider3>().and_then(|p| p.GetDockBands()).iter().flat_map(|a| a.iter().flatten().cloned()).collect()
}

fn items(list: &IListPage) -> Result<Vec<ICommandItem>> {
    Ok(list.GetItems()?.iter().flatten().take(MOST).filter_map(|i| i.cast().ok()).collect())
}

/// What a pin of the dock names, where Command Palette looks for it, and its page if its items are what is shown.
fn pinned(provider: &ICommandProvider, id: &str) -> Option<(ICommandItem, Option<IListPage>)> {
    let list = |item: ICommandItem| {
        let page = item.Command().and_then(|c| c.cast()).ok();
        (item, page)
    };
    if let Some(band) = bands(provider).into_iter().find(|b| named(b, id)) {
        return Some(list(band));
    }
    // A command of the home page is a button, even if it opens a list.
    if let Some(item) = provider.TopLevelCommands().iter().flat_map(|a| a.iter().flatten()).find(|c| named(c, id)) {
        return Some((item.clone(), None));
    }
    provider.cast::<ICommandProvider4>().and_then(|p| p.GetCommandItem(&id.into())).ok().map(list)
}

fn connect(class: &str) -> Result<ICommandProvider> {
    let clsid = windows_core::GUID::try_from(class.trim_matches(['{', '}'])).map_err(|_| windows_core::Error::from(E_INVALIDARG))?;
    let object: IExtension = unsafe { CoCreateInstance(&clsid, None, CLSCTX_LOCAL_SERVER) }?;
    let provider: ICommandProvider = object.GetProvider(ProviderType::Commands)?.cast()?;
    // Windows only passes between processes the interfaces it knows of, and no method names the one of an icon's font. An
    // object that is nothing else makes it known, if it is asked before any icon is.
    if let Ok(stubs) = provider.cast::<ICommandProvider2>().and_then(|p| p.GetApiExtensionStubs()) {
        stubs.iter().flatten().for_each(|s| drop(s.cast::<IExtendedAttributesProvider>()));
    }
    Ok(provider)
}

enum Target {
    Command(ICommand),
    /// A page already open, watched for changes while it is kept.
    Page(ICommand, #[allow(dead_code)] Option<windows_core::EventRevoker>),
}

/// One of the dock's pins. Its events are heard while it is kept.
struct Band {
    pin: Pin,
    item: ICommandItem,
    page: Option<IListPage>,
    items: Vec<(ICommandItem, Entry, Option<windows_core::EventRevoker>)>,
    _changed: Option<windows_core::EventRevoker>,
}

/// The objects of the extensions, by number.
pub struct Objects {
    out: Outbox,
    /// Where a page's "my items changed" goes.
    requests: mpsc::Sender<Request>,
    table: HashMap<u32, Target>,
    next: u32,
    providers: Vec<ICommandProvider>,
    /// The ids of the extensions they are of.
    loaded: Vec<String>,
    bands: Vec<Band>,
}

impl Objects {
    pub fn new(out: Outbox, requests: mpsc::Sender<Request>) -> Self {
        Self { out, requests, table: HashMap::new(), next: 0, providers: vec![], loaded: vec![], bands: vec![] }
    }

    fn keep(&mut self, command: ICommand) -> u32 {
        self.next += 1;
        self.table.insert(self.next, Target::Command(command));
        self.next
    }

    fn entry(&mut self, item: &ICommandItem) -> Option<Entry> {
        let command = item.Command().ok()?;
        let mut more = vec![];
        for context in item.MoreCommands().iter().flat_map(|a| a.iter().flatten()).take(20) {
            // Separators are not commands.
            let Ok(context) = context.cast::<ICommandContextItem>() else { continue };
            let Ok(item) = context.cast::<ICommandItem>() else { continue };
            let Ok(command) = item.Command() else { continue };
            let name = Some(text(item.Title())).filter(|t| !t.is_empty()).unwrap_or_else(|| text(command.Name()));
            let (id, page) = (text(command.Id()), command.cast::<IPage>().is_ok());
            more.push(More { handle: self.keep(command), id, name, page });
        }
        let name = text(command.Name());
        let title = Some(text(item.Title())).filter(|t| !t.is_empty()).unwrap_or_else(|| name.clone());
        let (icon, font) = Some(icon(item.Icon())).filter(|i| !i.0.is_empty()).unwrap_or_else(|| icon(command.Icon()));
        let (id, page) = (text(command.Id()), command.cast::<IPage>().is_ok());
        Some(Entry { handle: self.keep(command), id, title, sub: text(item.Subtitle()), icon, font, name, page, more })
    }

    pub fn provider(&mut self, provider: &ICommandProvider, id: String, name: &str) -> Result<Provider> {
        let host: IExtensionHost = HostObject(self.out.clone()).into();
        log_err("greet the extension", provider.InitializeWithHost(&host));
        let commands = provider.TopLevelCommands()?.iter().flatten().take(MOST).filter_map(|c| self.entry(c)).collect();
        let bands = bands(provider).iter().filter_map(|b| self.entry(b)).collect();
        self.providers.push(provider.clone());
        let own = text(provider.DisplayName());
        Ok(Provider { id, name: if own.is_empty() { name.into() } else { own }, commands, bands })
    }

    fn find(&self, id: &str) -> Option<ICommand> {
        let inside = |p: &ICommandProvider| bands(p).iter().filter_map(|b| items(&b.Command().ok()?.cast().ok()?).ok()).flatten().collect::<Vec<_>>();
        let menus = |p: &ICommandProvider| {
            let rows = p.TopLevelCommands().iter().flat_map(|a| a.iter().flatten().cloned()).chain(inside(p)).collect::<Vec<_>>();
            rows.iter().filter_map(|i| i.MoreCommands().ok()).flat_map(|a| a.iter().flatten().filter_map(|c| c.cast().ok()).collect::<Vec<ICommandItem>>()).find(|c| named(c, id))
        };
        self.providers.iter().find_map(|p| pinned(p, id).map(|f| f.0).or_else(|| inside(p).into_iter().find(|i| named(i, id))).or_else(|| menus(p)))?.Command().ok()
    }

    fn forget(&mut self, entry: &Entry) {
        for handle in entry.more.iter().map(|m| m.handle).chain([entry.handle]) {
            self.table.remove(&handle);
        }
    }

    pub fn pin(&mut self, provider: &ICommandProvider, pin: Pin) {
        let Some((item, page)) = pinned(provider, &pin.1) else { return };
        let (n, requests) = (self.bands.len(), self.requests.clone());
        // Heard before they are read, so that no change is lost.
        let changed = page.as_ref().and_then(|p| {
            p.ItemsChanged(move |_, _| {
                let _ = requests.send(Request::BandChanged(n));
            })
            .ok()
        });
        self.bands.push(Band { pin, item, page, items: vec![], _changed: changed });
        log_err("read a band of an extension", self.read_band(n));
    }

    fn read_band(&mut self, n: usize) -> Result<()> {
        let Some(band) = self.bands.get_mut(n) else { return Ok(()) };
        let new = match &band.page {
            Some(page) => items(page)?,
            None => vec![band.item.clone()],
        };
        for (_, old, _) in std::mem::take(&mut band.items) {
            self.forget(&old);
        }
        for item in new {
            let (at, requests) = (self.bands[n].items.len(), self.requests.clone());
            let changed = item.PropChanged(move |_, _| {
                let _ = requests.send(Request::ItemChanged(n, at));
            });
            if let Some(entry) = self.entry(&item) {
                self.bands[n].items.push((item, entry, changed.ok()));
            }
        }
        Ok(())
    }

    fn send_bands(&self) {
        self.out.send(Reply::Bands(self.bands.iter().map(|b| Shown { pin: b.pin.clone(), items: b.items.iter().map(|i| i.1.clone()).collect() }).collect()));
    }

    fn page(&mut self, handle: u32, page: &ICommand) -> Result<Page> {
        let mut out = Page { handle, ..Default::default() };
        if let Ok(shown) = page.cast::<IPage>() {
            out.title = text(shown.Title());
            out.loading = shown.IsLoading().unwrap_or(false);
        }
        if let Ok(list) = page.cast::<IListPage>() {
            out.placeholder = text(list.PlaceholderText());
            out.dynamic = page.cast::<IDynamicListPage>().is_ok();
            for item in list.GetItems()?.iter().flatten().take(MOST) {
                if let Some(entry) = item.cast::<ICommandItem>().ok().and_then(|i| self.entry(&i)) {
                    out.items.push(entry);
                }
            }
        } else if let Ok(content) = page.cast::<IContentPage>() {
            for part in content.GetContent()?.iter().flatten() {
                // Forms and trees are not drawn.
                if let Ok(body) = part.cast::<IMarkdownContent>().and_then(|m| m.Body()) {
                    out.text.extend(blocks(&body.to_string_lossy()));
                } else if let Ok(plain) = part.cast::<IPlainTextContent>() {
                    let body = text(plain.Text());
                    if !body.is_empty() {
                        out.text.push((body + "\n", plain.FontFamily() == Ok(FontFamily::Monospace)));
                    }
                }
            }
        }
        Ok(out)
    }

    fn outcome(&mut self, result: ICommandResult) -> Result<Option<Outcome>> {
        let kind = result.Kind()?;
        Ok(Some(match kind {
            CommandResultKind::Dismiss => Outcome::Dismiss,
            CommandResultKind::GoHome => Outcome::GoHome,
            CommandResultKind::GoBack => Outcome::GoBack,
            CommandResultKind::Hide => Outcome::Hide,
            CommandResultKind::ShowToast => {
                let toast = result.Args()?.cast::<IToastArgs>()?;
                let next = match toast.Result() {
                    Ok(r) => self.outcome(r)?,
                    Err(_) => None,
                };
                Outcome::Toast(text(toast.Message()), Box::new(next.unwrap_or(Outcome::Dismiss)))
            }
            CommandResultKind::Confirm => {
                let ask = result.Args()?.cast::<IConfirmationArgs>()?;
                let question = format!("{}\n{}", text(ask.Title()), text(ask.Description()));
                Outcome::Confirm { question, handle: self.keep(ask.PrimaryCommand()?) }
            }
            // Going to a page by its id needs the provider to make it; few extensions use it.
            _ => Outcome::KeepOpen,
        }))
    }

    /// Opens `handle` as a page or invokes it.
    pub fn run(&mut self, handle: u32) -> Result<()> {
        let Some(Target::Command(command) | Target::Page(command, _)) = self.table.get(&handle) else { return Ok(()) };
        let command = command.clone();
        // So that what the extension opens may come to the front.
        let _ = unsafe { CoAllowSetForegroundWindow(&command, None) };
        if command.cast::<IPage>().is_ok() {
            let requests = self.requests.clone();
            let changed = command.cast::<INotifyItemsChanged>().and_then(|n| {
                n.ItemsChanged(move |_, _| {
                    let _ = requests.send(Request::Changed(handle));
                })
            });
            self.table.insert(handle, Target::Page(command.clone(), changed.ok()));
            let page = self.page(handle, &command)?;
            self.out.send(Reply::Page(page));
        } else {
            let result = command.cast::<IInvokableCommand>()?.Invoke(None::<&IInspectable>)?;
            if let Some(outcome) = self.outcome(result)? {
                self.out.send(Reply::Done(outcome));
            }
        }
        Ok(())
    }

    pub fn serve(&mut self, request: Request) -> Result<()> {
        match request {
            Request::Run(handle) => self.run(handle),
            Request::Search(handle, query) => {
                let Some(Target::Page(page, _)) = self.table.get(&handle) else { return Ok(()) };
                let page = page.clone();
                page.cast::<IDynamicListPage>()?.SetSearchText(&query.into())?;
                let page = self.page(handle, &page)?;
                self.out.send(Reply::Page(page));
                Ok(())
            }
            Request::Changed(handle) => {
                let Some(Target::Page(page, _)) = self.table.get(&handle) else { return Ok(()) };
                let page = page.clone();
                let page = self.page(handle, &page)?;
                self.out.send(Reply::Page(page));
                Ok(())
            }
            Request::Find(id) => {
                if let Some(command) = self.find(&id) {
                    let handle = self.keep(command);
                    self.out.send(Reply::Found(handle));
                }
                Ok(())
            }
            Request::Bands(pins) => {
                self.bands.clear();
                self.table.clear();
                self.send_bands();
                if pins.is_empty() {
                    return Ok(());
                }
                for extension in installed()?.into_iter().filter(|e| !e.id.starts_with(POWERTOYS) && pins.iter().any(|p| p.0 == e.id)) {
                    for class in &extension.classes {
                        // It is not told about us: it has one host at a time, and that is the palette.
                        match connect(class) {
                            Ok(provider) => pins.iter().filter(|p| p.0 == extension.id).for_each(|p| self.pin(&provider, p.clone())),
                            Err(e) => log_err("start an extension", Err(e)),
                        }
                    }
                    self.send_bands();
                }
                Ok(())
            }
            Request::BandChanged(n) => {
                self.read_band(n)?;
                self.send_bands();
                Ok(())
            }
            Request::ItemChanged(n, at) => {
                let Some((item, old, _)) = self.bands.get(n).and_then(|b| b.items.get(at)) else { return Ok(()) };
                let (item, old) = (item.clone(), old.clone());
                if let Some(entry) = self.entry(&item) {
                    self.forget(&old);
                    self.bands[n].items[at].1 = entry;
                    self.send_bands();
                }
                Ok(())
            }
            Request::Installed(disabled) => {
                let found = wanted(&disabled)?;
                if found.iter().map(|e| &e.id).eq(&self.loaded) { Ok(()) } else { self.load(found) }
            }
            Request::Load(disabled) => self.load(wanted(&disabled)?),
        }
    }

    fn load(&mut self, extensions: Vec<Installed>) -> Result<()> {
        self.table.clear();
        self.providers.clear();
        self.loaded = extensions.iter().map(|e| e.id.clone()).collect();
        let mut providers = vec![];
        for extension in &extensions {
            for class in &extension.classes {
                match self.start(extension, class) {
                    Ok(p) => providers.push(p),
                    Err(e) => log_err("start an extension", Err(e)),
                }
            }
            // What answered already is shown while the rest start.
            self.out.send(Reply::Providers(providers.clone()));
        }
        if extensions.is_empty() {
            self.out.send(Reply::Providers(vec![]));
        }
        Ok(())
    }

    fn start(&mut self, extension: &Installed, class: &str) -> Result<Provider> {
        self.provider(&connect(class)?, extension.id.clone(), &extension.name)
    }
}

/// Starts the thread that talks to the extensions. It lives as long as the sender.
pub fn start(out: Outbox) -> mpsc::Sender<Request> {
    let (sender, requests) = mpsc::channel();
    let again = sender.clone();
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut objects = Objects::new(out, again);
        for request in requests {
            log_err("ask an extension", objects.serve(request));
        }
    });
    sender
}

#[cfg(test)]
mod tests;
