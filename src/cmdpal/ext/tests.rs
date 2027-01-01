//! A made-up extension in this process, to check what is asked of one and what is made of its
//! answers. Real ones live in other processes, which no test starts.
use super::*;
use std::cell::RefCell;

type Text = windows_core::Result<HSTRING>;
fn said(s: &str) -> Text {
    Ok(s.into())
}
fn none<T>() -> windows_core::Result<T> {
    Err(E_NOTIMPL.into())
}

macro_rules! command_parts {
    ($type:ty, $name:literal, $id:literal) => {
        impl INotifyPropChanged_Impl for $type {
            fn PropChanged(&self, _: Ref<TypedEventHandler<IInspectable, IPropChangedEventArgs>>) -> windows_core::Result<i64> {
                Ok(1)
            }
            fn RemovePropChanged(&self, _: i64) -> windows_core::Result<()> {
                Ok(())
            }
        }
        impl ICommand_Impl for $type {
            fn Name(&self) -> Text {
                said($name)
            }
            fn Id(&self) -> Text {
                said($id)
            }
            fn Icon(&self) -> windows_core::Result<IIconInfo> {
                none()
            }
        }
    };
}

#[implement(ICommand, INotifyPropChanged, IInvokableCommand)]
struct Greet;
command_parts!(Greet_Impl, "Greet", "fake.greet");
impl IInvokableCommand_Impl for Greet_Impl {
    fn Invoke(&self, _: Ref<IInspectable>) -> windows_core::Result<ICommandResult> {
        Ok(Ask.into())
    }
}

#[implement(ICommandResult)]
struct Ask;
impl ICommandResult_Impl for Ask_Impl {
    fn Kind(&self) -> windows_core::Result<CommandResultKind> {
        Ok(CommandResultKind::Hide)
    }
    fn Args(&self) -> windows_core::Result<ICommandResultArgs> {
        none()
    }
}

#[implement(ICommandItem, INotifyPropChanged)]
struct Row(ICommand, &'static str);
// Only this test's thread has it.
unsafe impl Send for Row {}
unsafe impl Sync for Row {}
impl INotifyPropChanged_Impl for Row_Impl {
    fn PropChanged(&self, _: Ref<TypedEventHandler<IInspectable, IPropChangedEventArgs>>) -> windows_core::Result<i64> {
        Ok(1)
    }
    fn RemovePropChanged(&self, _: i64) -> windows_core::Result<()> {
        Ok(())
    }
}
impl ICommandItem_Impl for Row_Impl {
    fn Command(&self) -> windows_core::Result<ICommand> {
        Ok(self.0.clone())
    }
    fn MoreCommands(&self) -> windows_core::Result<Array<IContextItem>> {
        none()
    }
    fn Icon(&self) -> windows_core::Result<IIconInfo> {
        none()
    }
    fn Title(&self) -> Text {
        said(self.1)
    }
    fn Subtitle(&self) -> Text {
        said("sub")
    }
}

macro_rules! provider_parts {
    ($type:ty) => {
        impl IClosable_Impl for $type {
            fn Close(&self) -> windows_core::Result<()> {
                Ok(())
            }
        }
        impl INotifyItemsChanged_Impl for $type {
            fn ItemsChanged(&self, _: Ref<TypedEventHandler<IInspectable, IItemsChangedEventArgs>>) -> windows_core::Result<i64> {
                Ok(1)
            }
            fn RemoveItemsChanged(&self, _: i64) -> windows_core::Result<()> {
                Ok(())
            }
        }
        impl ICommandProvider_Impl for $type {
            fn Id(&self) -> Text {
                said("fake")
            }
            fn DisplayName(&self) -> Text {
                said("Fake extension")
            }
            fn Icon(&self) -> windows_core::Result<IIconInfo> {
                none()
            }
            fn Settings(&self) -> windows_core::Result<ICommandSettings> {
                none()
            }
            fn Frozen(&self) -> windows_core::Result<bool> {
                Ok(true)
            }
            fn TopLevelCommands(&self) -> windows_core::Result<Array<ICommandItem>> {
                let mut out = Array::<ICommandItem>::with_len(1);
                out[0] = Some(Row(Greet.into(), "Say hello").into());
                Ok(out)
            }
            fn FallbackCommands(&self) -> windows_core::Result<Array<IFallbackCommandItem>> {
                none()
            }
            fn GetCommand(&self, _: &HSTRING) -> windows_core::Result<ICommand> {
                none()
            }
            fn InitializeWithHost(&self, _: Ref<IExtensionHost>) -> windows_core::Result<()> {
                Ok(())
            }
        }
    };
}

#[implement(ICommandProvider, IClosable, INotifyItemsChanged)]
struct Fake;
provider_parts!(Fake_Impl);

#[test]
fn an_extension_is_listed_and_its_command_run() {
    let (replies, inbox) = mpsc::channel();
    let (requests, _keep) = mpsc::channel();
    let mut objects = Objects::new(Outbox { replies, wake: 0 }, requests);
    let fake: ICommandProvider = Fake.into();
    let provider = objects.provider(&fake, "pkg!ext".into(), "package name").unwrap();
    assert_eq!((provider.id.as_str(), provider.name.as_str()), ("pkg!ext", "Fake extension"));
    let entry = &provider.commands[0];
    assert_eq!((entry.title.as_str(), entry.sub.as_str(), entry.id.as_str(), entry.name.as_str()), ("Say hello", "sub", "fake.greet", "Greet"));
    objects.run(entry.handle).unwrap();
    assert!(matches!(inbox.try_recv().unwrap(), Reply::Done(Outcome::Hide)));
}

type Heard<T> = TypedEventHandler<IInspectable, T>;
thread_local! {
    /// The titles of the items of the band.
    static TITLES: RefCell<Vec<&'static str>> = const { RefCell::new(vec![]) };
    /// Who hears about the band, and about its items, by what they gave up their place with.
    static LIST: RefCell<Option<Heard<IItemsChangedEventArgs>>> = const { RefCell::new(None) };
    static ITEMS: RefCell<HashMap<i64, (usize, Heard<IPropChangedEventArgs>)>> = RefCell::new(HashMap::new());
}

/// An extension with a band: a list of meters drawn with a font of its own.
#[implement(IListPage, ICommand, IPage, INotifyItemsChanged, INotifyPropChanged)]
struct Hud;
command_parts!(Hud_Impl, "HUD", "fake.hud");
impl INotifyItemsChanged_Impl for Hud_Impl {
    fn ItemsChanged(&self, heard: Ref<Heard<IItemsChangedEventArgs>>) -> windows_core::Result<i64> {
        LIST.set(heard.cloned());
        Ok(1)
    }
    fn RemoveItemsChanged(&self, _: i64) -> windows_core::Result<()> {
        LIST.set(None);
        Ok(())
    }
}
impl IPage_Impl for Hud_Impl {
    fn Title(&self) -> Text {
        said("HUD")
    }
    fn IsLoading(&self) -> windows_core::Result<bool> {
        Ok(false)
    }
    fn AccentColor(&self) -> windows_core::Result<OptionalColor> {
        none()
    }
}
impl IListPage_Impl for Hud_Impl {
    fn SearchText(&self) -> Text {
        none()
    }
    fn PlaceholderText(&self) -> Text {
        none()
    }
    fn ShowDetails(&self) -> windows_core::Result<bool> {
        Ok(false)
    }
    fn Filters(&self) -> windows_core::Result<IFilters> {
        none()
    }
    fn GridProperties(&self) -> windows_core::Result<IGridProperties> {
        none()
    }
    fn HasMoreItems(&self) -> windows_core::Result<bool> {
        Ok(false)
    }
    fn EmptyContent(&self) -> windows_core::Result<ICommandItem> {
        none()
    }
    fn GetItems(&self) -> windows_core::Result<Array<IListItem>> {
        let mut out = Array::<IListItem>::with_len(TITLES.with_borrow(Vec::len));
        out.iter_mut().enumerate().for_each(|(i, item)| *item = Some(Meter(i).into()));
        Ok(out)
    }
    fn LoadMore(&self) -> windows_core::Result<()> {
        Ok(())
    }
}

#[implement(IListItem, ICommandItem, INotifyPropChanged)]
struct Meter(usize);
impl INotifyPropChanged_Impl for Meter_Impl {
    fn PropChanged(&self, heard: Ref<Heard<IPropChangedEventArgs>>) -> windows_core::Result<i64> {
        ITEMS.with_borrow_mut(|all| {
            let token = all.keys().max().unwrap_or(&0) + 1;
            all.insert(token, (self.0, heard.ok()?.clone()));
            Ok(token)
        })
    }
    fn RemovePropChanged(&self, token: i64) -> windows_core::Result<()> {
        ITEMS.with_borrow_mut(|all| all.remove(&token));
        Ok(())
    }
}
impl ICommandItem_Impl for Meter_Impl {
    fn Command(&self) -> windows_core::Result<ICommand> {
        Ok(Greet.into())
    }
    fn MoreCommands(&self) -> windows_core::Result<Array<IContextItem>> {
        let mut out = Array::<IContextItem>::with_len(1);
        out[0] = Some(Choice.into());
        Ok(out)
    }
    fn Icon(&self) -> windows_core::Result<IIconInfo> {
        Ok(Glyph.into())
    }
    fn Title(&self) -> Text {
        said(TITLES.with_borrow(|t| t[self.0]))
    }
    fn Subtitle(&self) -> Text {
        said("sub")
    }
}
impl IListItem_Impl for Meter_Impl {
    fn Tags(&self) -> windows_core::Result<Array<ITag>> {
        none()
    }
    fn Details(&self) -> windows_core::Result<IDetails> {
        none()
    }
    fn Section(&self) -> Text {
        none()
    }
    fn TextToSuggest(&self) -> Text {
        none()
    }
}

/// What the menu of a meter has.
#[implement(ICommandContextItem, ICommandItem, IContextItem, INotifyPropChanged, ICommand)]
struct Choice;
command_parts!(Choice_Impl, "Edit", "fake.edit");
impl IContextItem_Impl for Choice_Impl {}
impl ICommandItem_Impl for Choice_Impl {
    fn Command(&self) -> windows_core::Result<ICommand> {
        Ok(Choice.into())
    }
    fn MoreCommands(&self) -> windows_core::Result<Array<IContextItem>> {
        none()
    }
    fn Icon(&self) -> windows_core::Result<IIconInfo> {
        none()
    }
    fn Title(&self) -> Text {
        said("")
    }
    fn Subtitle(&self) -> Text {
        said("")
    }
}
impl ICommandContextItem_Impl for Choice_Impl {
    fn IsCritical(&self) -> windows_core::Result<bool> {
        Ok(false)
    }
    fn RequestedShortcut(&self) -> windows_core::Result<KeyChord> {
        none()
    }
}

#[implement(IIconInfo, IIconData, IExtendedAttributesProvider)]
struct Glyph;
impl IIconInfo_Impl for Glyph_Impl {
    fn Light(&self) -> windows_core::Result<IIconData> {
        Ok(Glyph.into())
    }
    fn Dark(&self) -> windows_core::Result<IIconData> {
        Ok(Glyph.into())
    }
}
impl IIconData_Impl for Glyph_Impl {
    fn Icon(&self) -> Text {
        said("\u{E000}\u{300}")
    }
    fn Data(&self) -> windows_core::Result<IRandomAccessStreamReference> {
        none()
    }
}
impl IExtendedAttributesProvider_Impl for Glyph_Impl {
    fn GetProperties(&self) -> windows_core::Result<windows_collections::IMap<HSTRING, IInspectable>> {
        let set = windows::Foundation::Collections::PropertySet::new()?;
        set.Insert(&"FontFamily".into(), &windows::Foundation::PropertyValue::CreateString(&"Meters".into())?)?;
        set.cast()
    }
}

#[implement(ICommandProvider4, ICommandProvider3, ICommandProvider2, ICommandProvider, IClosable, INotifyItemsChanged)]
struct Docked;
provider_parts!(Docked_Impl);
impl ICommandProvider2_Impl for Docked_Impl {
    fn GetApiExtensionStubs(&self) -> windows_core::Result<Array<IInspectable>> {
        none()
    }
}
impl ICommandProvider3_Impl for Docked_Impl {
    fn GetDockBands(&self) -> windows_core::Result<Array<ICommandItem>> {
        let mut out = Array::<ICommandItem>::with_len(1);
        out[0] = Some(Row(Hud.into(), "Meters").into());
        Ok(out)
    }
}
impl ICommandProvider4_Impl for Docked_Impl {
    fn GetCommandItem(&self, id: &HSTRING) -> windows_core::Result<ICommandItem> {
        if *id == "fake.hidden" { Ok(Row(Greet.into(), "Hidden").into()) } else { none() }
    }
}

fn shown(inbox: &mpsc::Receiver<Reply>) -> Vec<(String, Vec<String>)> {
    let Some(Reply::Bands(all)) = inbox.try_iter().last() else { panic!("no bands") };
    all.into_iter().map(|b| (b.pin.1, b.items.into_iter().map(|i| i.title).collect())).collect()
}

#[test]
fn a_band_shows_its_items_and_follows_their_changes() {
    let (replies, inbox) = mpsc::channel();
    let (sender, requests) = mpsc::channel();
    let mut objects = Objects::new(Outbox { replies, wake: 0 }, sender);
    let docked: ICommandProvider = Docked.into();
    TITLES.set(vec!["Claude", "Codex"]);
    for id in ["fake.hud", "fake.greet", "fake.hidden", "fake.gone"] {
        objects.pin(&docked, ("pkg!ext".into(), id.into()));
    }
    objects.send_bands();
    // A band is its items; a command of the home page, or one asked for by its id, is itself. One that is not there is left out.
    let band = |titles: &[&str]| ("fake.hud".to_string(), titles.iter().map(|t| t.to_string()).collect::<Vec<_>>());
    let rest = [("fake.greet".into(), vec!["Say hello".into()]), ("fake.hidden".into(), vec!["Hidden".into()])];
    assert_eq!(shown(&inbox), [vec![band(&["Claude", "Codex"])], rest.to_vec()].concat());
    let meter = objects.bands[0].items[1].1.clone();
    assert_eq!((meter.icon.as_str(), meter.font.as_str(), meter.page), ("\u{E000}\u{300}", "Meters", false));
    assert!(matches!(&meter.more[..], [More { id, name, page: false, .. }] if id == "fake.edit" && name == "Edit"));
    let kept = objects.table.len();

    // An item says that it changed: only it is read again, and what it was is forgotten.
    TITLES.set(vec!["not read", "Codex 2"]);
    let heard = ITEMS.with_borrow(|all| all.values().find(|h| h.0 == 1).unwrap().1.clone());
    heard.Invoke(None, None).unwrap();
    requests.try_iter().for_each(|r| objects.serve(r).unwrap());
    assert_eq!(shown(&inbox)[0], band(&["Claude", "Codex 2"]));
    assert!(!objects.table.contains_key(&meter.handle) && !objects.table.contains_key(&meter.more[0].handle) && objects.table.len() == kept);

    // The list says that it has other items.
    TITLES.set(vec!["Claude", "Codex", "New"]);
    LIST.with_borrow(Clone::clone).unwrap().Invoke(None, None).unwrap();
    requests.try_iter().for_each(|r| objects.serve(r).unwrap());
    assert_eq!(shown(&inbox)[0], band(&["Claude", "Codex", "New"]));
    assert_eq!(ITEMS.with_borrow(HashMap::len), 3);

    // Without pins nothing is heard any more, and the extension may rest.
    objects.serve(Request::Bands(vec![])).unwrap();
    assert!(shown(&inbox).is_empty() && objects.table.is_empty());
    assert!(LIST.with_borrow(Option::is_none) && ITEMS.with_borrow(HashMap::is_empty));
}

#[test]
fn the_palette_finds_what_a_band_opens() {
    let (replies, inbox) = mpsc::channel();
    let (requests, _keep) = mpsc::channel();
    let mut objects = Objects::new(Outbox { replies, wake: 0 }, requests);
    TITLES.set(vec!["Claude"]);
    let provider = objects.provider(&Docked.into(), "pkg!ext".into(), "").unwrap();
    assert_eq!((provider.bands.len(), provider.bands[0].id.as_str(), provider.bands[0].title.as_str(), provider.bands[0].page), (1, "fake.hud", "Meters", true));
    for id in ["fake.hud", "fake.greet", "fake.hidden", "fake.edit"] {
        objects.serve(Request::Find(id.into())).unwrap();
        assert!(matches!(inbox.try_recv(), Ok(Reply::Found(_))), "{id}");
    }
    objects.serve(Request::Find("fake.gone".into())).unwrap();
    assert!(inbox.try_recv().is_err());
}

#[test]
fn the_extensions_of_this_computer_can_be_listed() {
    // Listing reads their manifests; none of them is started.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    for e in installed().unwrap() {
        assert!(!e.classes.is_empty() && e.id.contains('!'), "{e:?}");
        println!("{e:?}");
    }
}

#[test]
fn the_code_of_a_page_is_kept_as_it_comes() {
    let piece = |s: &str, code: bool| (s.to_string(), code);
    assert_eq!(blocks("Hi\n\n```text\n  | |\n ~~~\n```\nBye"), [piece("Hi\n\n", false), piece("  | |\n ~~~\n", true), piece("Bye\n", false)]);
    assert_eq!(blocks("~~~~\na\n~~~\nb"), [piece("a\n~~~\nb\n", true)], "a shorter fence does not close it, nor is one needed");
    assert_eq!((blocks("```one line```"), blocks("```\n```")), (vec![piece("```one line```\n", false)], vec![]));
}
