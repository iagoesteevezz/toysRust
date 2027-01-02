//! What each module's page shows. A module without an entry here still gets a page with its switch,
//! so adding one is: an entry in `PAGES` with the property names and defaults of PowerToys.
use super::Window;
use crate::editors::Editor;
use crate::{settings::Hotkey, ui::widgets::Tone};

pub type Text = (&'static str, &'static str);

pub enum Kind {
    /// The title of a group of cards.
    Group,
    /// Nothing to set: a card that only heads an expander.
    None,
    Switch(bool),
    /// A tick box in a row of an expander.
    Check(bool),
    /// A tick box that is ticked while the property is off.
    Unticks(bool),
    /// A shortcut, and a switch saved in this other property that shows the action.
    Action(&'static str),
    /// A switch saved as a combo box: `first` is what the first option saves.
    Flag { default: bool, first: bool, options: &'static [Text; 2] },
    /// Shown in seconds, saved in milliseconds.
    Seconds { default: i32, min: i32, max: i32 },
    /// Two numbers in one card, each with its own property.
    Pair(&'static [Field; 2]),
    /// Minutes after midnight, typed as HH:MM.
    Clock(i32),
    /// The day or the time of a moment saved as `2030-01-31T18:00:00+00:00`, shown in local time.
    Date,
    Time,
    /// A strip with something to know, and perhaps a link.
    Info(Tone, Option<(Text, &'static str)>),
    /// A link in a row of its own.
    Link(&'static str),
    Number { default: i32, min: i32, max: i32 },
    Slider { default: f64, min: f64, max: f64, step: f64 },
    /// Saved as the position of the chosen option.
    Choice { default: i32, options: &'static [Text] },
    /// Saved as the word of the chosen option, shown with its text.
    Words { default: &'static str, options: &'static [(&'static str, Text)] },
    /// Saved as the number of the chosen option.
    Numbers { default: i32, options: &'static [(i32, Text)] },
    /// `{"width": x, "height": y}`
    Size { width: i32, height: i32 },
    Color { default: &'static str, alpha: bool },
    Keys(Hotkey),
    Text,
    /// Excluded applications, one per line.
    Apps,
    /// Lines of a box, saved as a list.
    List,
    /// Saved as the number of the chosen option.
    Values { default: i32, options: &'static [(i32, Text)] },
    /// Opens a window of the module: a button with this text, or the whole card if it is empty.
    Open(Window, Text),
    /// A button with this text that sets the named event of the resident process.
    Signal(&'static str, Text),
    /// A folder, chosen with a button of this text.
    Folder(Text),
    /// Quick Accent's character sets, chosen in a dialog.
    Sets(&'static [(&'static str, Text)]),
    /// Mouse Jump's window as it would look on two made-up screens.
    JumpPreview,
    /// Light Switch's location, chosen in a dialog.
    Location,
    /// Advanced Paste's key and model of AI, typed or chosen from those the service has.
    Model,
    /// Light Switch's picture of the day, and the warning that replaces it without a location.
    Timeline,
    LocationWarning,
    /// Mouse Highlighter's mode, saved as `spotlight_mode` and `ripple_mode`.
    Highlight,
    /// A button that chooses a file; the card says which one it is.
    File(Text),
    /// A button that opens the font dialog.
    Font(Text),
    /// PowerToys' instructions, as text. With a shortcut's key and default, `{0}` is it with Shift toggled.
    Faq(Option<(&'static str, Hotkey)>),
    /// ZoomIt's break background: none, the faded desktop or a picture, saved as two switches.
    Background(&'static [Text]),
    /// An info bar that lists what may be typed in a box, and what each stands for.
    Legend(&'static [(&'static str, Text)]),
    /// Color Picker's copied format, among the ones shown.
    CopiedFormat,
    /// Color Picker's list of formats.
    ColorFormats,
    /// Image Resizer's presets.
    Sizes,
    /// The OCR languages of Windows.
    OcrLanguage,
    /// The microphones of Windows, saved as ZoomIt names them.
    Microphone,
    /// The texts Advanced Paste keeps, with a button that erases them.
    KeptClipboard,
}

/// A condition on a whole number (switches count as 0 or 1): (property, default, bit per value).
pub type When = (&'static str, i64, u32);

pub struct Field {
    pub key: &'static str,
    pub title: Text,
    pub desc: Text,
    pub kind: Kind,
    /// Shown only while this holds.
    pub when: Option<When>,
    /// Usable only while this holds.
    pub gray: Option<When>,
    /// The same for a property that holds a word: (key, default, word).
    pub word: Option<(&'static str, &'static str, &'static str)>,
    /// A row of the expander that the field before it heads.
    pub sub: bool,
    /// The expander this field heads starts open.
    pub open: bool,
}

/// How PowerToys writes a property that is not in the file yet.
#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    /// `"key": x`
    Bare,
    /// `"key": {"value": x}`, except shortcuts.
    Wrapped,
    /// Shortcuts too.
    AllWrapped,
    /// All but these.
    Except(&'static [&'static str]),
    /// `"key": x` at the top level of a file of its own, not settings.json.
    Flat(&'static str),
    /// Wrapped, except these keys, which are at the top level of a second file, wrapped too.
    Split(&'static str, &'static [&'static str]),
    /// In the registry, as ZoomIt keeps them.
    Registry,
}

pub struct Page {
    pub key: &'static str,
    pub shape: Shape,
    /// Version PowerToys expects in a new file.
    pub version: &'static str,
    pub fields: &'static [Field],
}

pub fn of(key: &str) -> Option<&'static Page> {
    PAGES.iter().find(|p| p.key == key)
}

const fn field(key: &'static str, title: Text, kind: Kind) -> Field {
    Field { key, title, desc: ("", ""), kind, when: None, gray: None, word: None, sub: false, open: false }
}
/// A card with PowerToys' title and description.
const fn card(key: &'static str, title: Text, desc: Text, kind: Kind) -> Field {
    Field { desc, ..field(key, title, kind) }
}
/// One of PowerToys' texts, by the name of its resource: written as `res("…")` so `build.rs` packs it.
const fn res(key: &'static str) -> Text {
    (key, "")
}
const NONE: Text = ("", "");
/// The texts Advanced Paste keeps, here and in Privacy.
pub const KEPT_CLIPBOARD: (Text, Text) = (
    ("Advanced Paste's clipboard history", "Historial del portapapeles de Advanced Paste"),
    ("The texts you have copied, kept after a restart. Encrypted: only your Windows user can read them.", "Los textos que has copiado, guardados tras reiniciar. Cifrados: solo tu usuario de Windows puede leerlos."),
);
// Not written in the fields, where two words side by side would be taken for a text and its translation.
const MP4: &str = "MP4";
const GIF: &str = "GIF";
const fn group(title: Text) -> Field {
    field("", title, Kind::Group)
}
const fn sub(f: Field) -> Field {
    Field { sub: true, ..f }
}
const fn open(f: Field) -> Field {
    Field { open: true, ..f }
}
const fn switch(key: &'static str, default: bool, en: &'static str, es: &'static str) -> Field {
    field(key, (en, es), Kind::Switch(default))
}
const fn number(key: &'static str, (default, min, max): (i32, i32, i32), en: &'static str, es: &'static str) -> Field {
    field(key, (en, es), Kind::Number { default, min, max })
}
const fn win(ctrl: bool, shift: bool, alt: bool, key: u8) -> Hotkey {
    Hotkey { win: true, ctrl, shift, alt, key }
}
const fn ctrl(key: u8) -> Hotkey {
    Hotkey { win: false, ctrl: true, shift: false, alt: false, key }
}
const fn apps(key: &'static str) -> Field {
    sub(field(key, res("AlwaysOnTop_ExcludedApps_TextBoxControl.PlaceholderText"), Kind::Apps))
}
const fn only(f: Field, key: &'static str, default: i64, value: i64) -> Field {
    Field { when: Some((key, default, 1 << value)), ..f }
}
/// Shown while the value is one of those in `mask`.
const fn any(f: Field, key: &'static str, default: i64, mask: u32) -> Field {
    Field { when: Some((key, default, mask)), ..f }
}
/// Usable while the value is one of those in `mask`.
const fn gray(f: Field, key: &'static str, default: i64, mask: u32) -> Field {
    Field { gray: Some((key, default, mask)), ..f }
}
/// Usable while this switch is on.
const fn with(f: Field, key: &'static str, default: bool) -> Field {
    gray(f, key, default as i64, 2)
}
const fn only_word(f: Field, key: &'static str, default: &'static str, want: &'static str) -> Field {
    Field { word: Some((key, default, want)), ..f }
}
// Named, so that it is not taken for a text and its translation.
const OTHER: &str = "other";
const NO_KEYS: Hotkey = Hotkey { win: false, ctrl: false, shift: false, alt: false, key: 0 };
/// One of Advanced Paste's actions: its shortcut and whether it is shown.
const fn action(key: &'static str, shown: &'static str, title: Text) -> Field {
    field(key, title, Kind::Action(shown))
}
const fn paste_file(f: Field) -> Field {
    with(f, "additional-actions/paste-as-file/isShown", true)
}
/// Shown while Quick Accent has no character set.
const fn no_sets(f: Field) -> Field {
    let none = "";
    only_word(f, "selected_lang", "ALL", none)
}
/// Shown with this schedule of Light Switch.
const fn scheduled(f: Field, mode: &'static str) -> Field {
    only_word(f, "scheduleMode", "Off", mode)
}
const CLICK: &[Text] = &[res("ColorPicker_PickColorThenEditor.Content"), res("ColorPicker_PickColorAndClose.Content"), res("ColorPicker_Close.Content")];
const HIGHLIGHT: &str = super::HIGHLIGHT;
const fn custom(f: Field) -> Field {
    only_word(f, "preview_type", "Bezelled", "Custom")
}
/// Quick Accent's character sets, with the codes and names of PowerToys.
pub const LANGUAGES: &[(&str, Text)] = &[
    ("BE_CYRL", res("QuickAccent_SelectedLanguage_Belarusian_Cyrillic")), ("BE", res("QuickAccent_SelectedLanguage_Belarusian")), ("BG", res("QuickAccent_SelectedLanguage_Bulgarian")),
    ("CA", res("QuickAccent_SelectedLanguage_Catalan")), ("CRH", res("QuickAccent_SelectedLanguage_Crimean")), ("HR", res("QuickAccent_SelectedLanguage_Croatian")), ("CUR", res("QuickAccent_SelectedLanguage_Currency")),
    ("CZ", res("QuickAccent_SelectedLanguage_Czech")), ("DK", res("QuickAccent_SelectedLanguage_Danish")), ("NL", res("QuickAccent_SelectedLanguage_Dutch")), ("EPO", res("QuickAccent_SelectedLanguage_Esperanto")), ("EST", res("QuickAccent_SelectedLanguage_Estonian")),
    ("FI", res("QuickAccent_SelectedLanguage_Finnish")), ("FR", res("QuickAccent_SelectedLanguage_French")), ("GA", res("QuickAccent_SelectedLanguage_Gaeilge")), ("GD", res("QuickAccent_SelectedLanguage_Gaidhlig")), ("DE", res("QuickAccent_SelectedLanguage_German")),
    ("EL", res("QuickAccent_SelectedLanguage_Greek")), ("GRC", res("QuickAccent_SelectedLanguage_Greek_Polytonic")), ("HE", res("QuickAccent_SelectedLanguage_Hebrew")), ("HU", res("QuickAccent_SelectedLanguage_Hungarian")),
    ("IS", res("QuickAccent_SelectedLanguage_Icelandic")), ("IPA", res("QuickAccent_SelectedLanguage_IPA")), ("IT", res("QuickAccent_SelectedLanguage_Italian")), ("KU", res("QuickAccent_SelectedLanguage_Kurdish")), ("LT", res("QuickAccent_SelectedLanguage_Lithuanian")),
    ("MK", res("QuickAccent_SelectedLanguage_Macedonian")), ("MT", res("QuickAccent_SelectedLanguage_Maltese")), ("MI", res("QuickAccent_SelectedLanguage_Maori")), ("ROM", res("QuickAccent_SelectedLanguage_Romanization")),
    ("NO", res("QuickAccent_SelectedLanguage_Norwegian")), ("PI", res("QuickAccent_SelectedLanguage_Pinyin")), ("PJT", res("QuickAccent_SelectedLanguage_Pitjantjatjara")), ("PL", res("QuickAccent_SelectedLanguage_Polish")), ("PT", res("QuickAccent_SelectedLanguage_Portuguese")),
    ("PIE", res("QuickAccent_SelectedLanguage_Proto_Indo_European")), ("RO", res("QuickAccent_SelectedLanguage_Romanian")), ("SR", res("QuickAccent_SelectedLanguage_Serbian")), ("SR_CYRL", res("QuickAccent_SelectedLanguage_Serbian_Cyrillic")),
    ("SK", res("QuickAccent_SelectedLanguage_Slovak")), ("SL", res("QuickAccent_SelectedLanguage_Slovenian")), ("SP", res("QuickAccent_SelectedLanguage_Spanish")), ("SPECIAL", res("QuickAccent_SelectedLanguage_Special")),
    ("SV", res("QuickAccent_SelectedLanguage_Swedish")), ("TK", res("QuickAccent_SelectedLanguage_Turkish")), ("VI", res("QuickAccent_SelectedLanguage_Vietnamese")), ("CY", res("QuickAccent_SelectedLanguage_Welsh")),
];

/// What Hot Corners can do, in the order of `hot_corners::ACTIONS`.
const CORNER_ACTIONS: &[Text] = &[
    ("Nothing", "Nada"), ("Task View", "Vista de tareas"), ("Show the desktop", "Mostrar el escritorio"), ("Start menu", "Menú Inicio"), ("Notifications", "Notificaciones"),
    ("Quick settings", "Configuración rápida"), ("Lock the computer", "Bloquear el equipo"), ("Turn off the screen", "Apagar la pantalla"), ("Command Palette", "Command Palette"),
];

/// Where `modules::plate` can be, in its order.
const PLACES: &[Text] = &[
    ("Top left", "Arriba a la izquierda"), ("Top center", "Arriba en el centro"), ("Top right", "Arriba a la derecha"),
    ("Bottom left", "Abajo a la izquierda"), ("Bottom center", "Abajo en el centro"), ("Bottom right", "Abajo a la derecha"),
];

pub const PAGES: &[Page] = &[
    // The key and the layout, above these, are drawn by `mwb.rs`.
    Page {
        key: "MouseWithoutBorders",
        shape: Shape::Except(&["MachineMatrixString", "ToggleEasyMouseShortcut", "LockMachineShortcut", "Switch2AllPCShortcut", "ReconnectShortcut"]),
        version: "1.1",
        fields: &[
            group(res("MouseWithoutBorders_Settings.Header")),
            card("mouse", res("MouseWithoutBorders_MouseBehavior.Header"), NONE, Kind::None),
            sub(field("WrapMouse", res("MouseWithoutBorders_WrapMouse.Content"), Kind::Check(true))),
            sub(card("MoveMouseRelatively", res("MouseWithoutBorders_MoveMouseRelatively.Header"), res("MouseWithoutBorders_MoveMouseRelatively.Description"), Kind::Check(false))),
            sub(field("BlockMouseAtScreenCorners", res("MouseWithoutBorders_BlockMouseAtScreenCorners.Content"), Kind::Check(false))),
            sub(card("HideMouseAtScreenEdge", res("MouseWithoutBorders_HideMouseAtScreenEdge.Header"), res("MouseWithoutBorders_HideMouseAtScreenEdge.Description"), Kind::Check(true))),
            open(card("ShareClipboard", res("MouseWithoutBorders_ShareClipboard.Header"), res("MouseWithoutBorders_ShareClipboard.Description"), Kind::Switch(true))),
            sub(with(field("TransferFile", res("MouseWithoutBorders_TransferFile.Content"), Kind::Check(true)), "ShareClipboard", true)),
            card("SameSubnetOnly", res("MouseWithoutBorders_SameSubnetOnly.Header"), res("MouseWithoutBorders_SameSubnetOnly.Description"), Kind::Switch(false)),
            card("BlockScreenSaverOnOtherMachines", res("MouseWithoutBorders_BlockScreenSaverOnOtherMachines.Header"), res("MouseWithoutBorders_BlockScreenSaverOnOtherMachines.Description"), Kind::Switch(true)),
            card("ShowClipboardAndNetworkStatusMessages", res("MouseWithoutBorders_ShowClipboardAndNetworkStatusMessages.Header"), res("MouseWithoutBorders_ShowClipboardAndNetworkStatusMessages.Description"), Kind::Switch(false)),
            group(res("MouseWithoutBorders_EasyMouseSettings_Group.Header")),
            card("EasyMouse", res("MouseWithoutBorders_EasyMouseOption.Header"), res("MouseWithoutBorders_EasyMouseOption.Description"), Kind::Choice { default: 1, options: &[
                res("MouseWithoutBorders_EasyMouseOption_Disabled.Content"),
                res("MouseWithoutBorders_EasyMouseOption_Enabled.Content"),
                res("MouseWithoutBorders_EasyMouseOption_Ctrl.Content"),
                res("MouseWithoutBorders_EasyMouseOption_Shift.Content"),
            ] }),
            sub(gray(card("DisableEasyMouseWhenForegroundWindowIsFullscreen", res("MouseWithoutBorders_DisableEasyMouseWhenForegroundWindowIsFullscreen.Header"), res("MouseWithoutBorders_DisableEasyMouseWhenForegroundWindowIsFullscreen.Description"), Kind::Switch(true)), "EasyMouse", 1, 0b1110)),
            sub(field("easy-mouse-host", res("MouseWithoutBorders_CanOnlyStopEasyMouseIfMovingFromHostMachine.Title"), Kind::Info(Tone::Info, None))),
            with(card("ignored", res("MouseWithoutBorders_DisableEasyMouseWhenForegroundWindowIsFullscreen_Expander.Header"), res("MouseWithoutBorders_DisableEasyMouseWhenForegroundWindowIsFullscreen_Expander.Description"), Kind::None), "DisableEasyMouseWhenForegroundWindowIsFullscreen", true),
            sub(with(field("EasyMouseFullscreenSwitchBlockExcludedApps", res("MouseWithoutBorders_DisableEasyMouseWhenForegroundWindowIsFullscreen_TextBoxControl.PlaceholderText"), Kind::List), "DisableEasyMouseWhenForegroundWindowIsFullscreen", true)),
            group(res("MouseWithoutBorders_KeyboardShortcuts_Group.Header")),
            card("shortcuts", res("MouseWithoutBorders_Shortcuts.Header"), res("MouseWithoutBorders_Shortcuts.Description"), Kind::None),
            sub(card("ToggleEasyMouseShortcut", res("MouseWithoutBorders_ToggleEasyMouseShortcut.Header"), res("MouseWithoutBorders_ToggleEasyMouseShortcut.Description"), Kind::Keys(win(true, false, true, b'E')))),
            sub(card("LockMachineShortcut", res("MouseWithoutBorders_LockMachinesShortcut.Header"), res("MouseWithoutBorders_LockMachinesShortcut.Description"), Kind::Keys(win(true, false, true, b'L')))),
            sub(field("Switch2AllPCShortcut", res("MouseWithoutBorders_Switch2AllPcShortcut.Header"), Kind::Keys(NO_KEYS))),
            sub(field("ReconnectShortcut", res("MouseWithoutBorders_ReconnectShortcut.Header"), Kind::Keys(win(true, false, true, b'R')))),
            sub(card("HotKeySwitchMachine", res("MouseWithoutBorders_SwitchBetweenMachineShortcut.Header"), res("MouseWithoutBorders_SwitchBetweenMachineShortcut.Description"), Kind::Values { default: 0x70, options: &[
                (0x70, res("MouseWithoutBorders_SwitchBetweenMachineShortcut_F1.Content")),
                (0x31, res("MouseWithoutBorders_SwitchBetweenMachineShortcut_1.Content")),
                (0, res("MouseWithoutBorders_EasyMouseOption_Disabled.Content")),
            ] })),
            group(res("MouseWithoutBorders_AdvancedSettings_Group.Header")),
            open(card("mapping", res("MouseWithoutBorders_IPAddressMapping.Header"), res("MouseWithoutBorders_IPAddressMapping.Description"), Kind::None)),
            sub(field("Name2IP", res("MouseWithoutBorders_IPAddressMapping_TextBoxControl.PlaceholderText"), Kind::Apps)),
        ],
    },
    Page {
        key: "AlwaysOnTop",
        shape: Shape::AllWrapped,
        version: "1.0",
        fields: &[
            group(res("AlwaysOnTop_Activation_GroupSettings.Header")),
            open(card("hotkey", res("AlwaysOnTop_ActivationShortcut.Header"), res("AlwaysOnTop_ActivationShortcut.Description"), Kind::Keys(win(true, false, false, b'T')))),
            sub(card("increase-opacity-hotkey", res("AlwaysOnTop_IncreaseOpacityShortcut.Header"), res("AlwaysOnTop_IncreaseOpacityShortcut.Description"), Kind::Keys(win(true, false, false, 0xBB)))),
            sub(card("decrease-opacity-hotkey", res("AlwaysOnTop_DecreaseOpacityShortcut.Header"), res("AlwaysOnTop_DecreaseOpacityShortcut.Description"), Kind::Keys(win(true, false, false, 0xBD)))),
            sub(field("do-not-activate-on-game-mode", res("AlwaysOnTop_GameMode.Content"), Kind::Check(true))),
            sub(card("show-in-system-menu", res("AlwaysOnTop_ContextMenuEnabled.Header"), res("AlwaysOnTop_ContextMenuEnabled.Description"), Kind::Check(false))),
            group(res("AlwaysOnTop_Behavior_GroupSettings.Header")),
            open(field("frame-enabled", res("AlwaysOnTop_FrameEnabled.Header"), Kind::Switch(true))),
            sub(with(field("frame-accent-color", res("AlwaysOnTop_FrameColor_Mode.Header"), Kind::Flag { default: true, first: false, options: &[res("AlwaysOnTop_Radio_Custom_Color.Content"), res("AlwaysOnTop_Radio_Windows_Default.Content")] }), "frame-enabled", true)),
            sub(with(only(field("frame-color", res("AlwaysOnTop_FrameColor.Header"), Kind::Color { default: "#0099cc", alpha: false }), "frame-accent-color", 1, 0), "frame-enabled", true)),
            sub(with(field("frame-opacity", res("AlwaysOnTop_FrameOpacity.Header"), Kind::Slider { default: 100., min: 0., max: 100., step: 1. }), "frame-enabled", true)),
            sub(with(field("frame-thickness", res("AlwaysOnTop_FrameThickness.Header"), Kind::Slider { default: 4., min: 1., max: 30., step: 1. }), "frame-enabled", true)),
            sub(field("round-corners-enabled", res("AlwaysOnTop_RoundCorners.Content"), Kind::Check(true))),
            field("sound-enabled", res("AlwaysOnTop_Sound.Header"), Kind::Switch(true)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("AlwaysOnTop_ExcludedApps.Header"), res("AlwaysOnTop_ExcludedApps.Description"), Kind::None)),
            apps("excluded-apps"),
        ],
    },
    Page {
        key: "Awake",
        shape: Shape::Bare,
        version: "1.0",
        fields: &[
            group(res("Awake_BehaviorSettingsGroup.Header")),
            card("mode", res("Awake_ModeSettingsCard.Header"), res("Awake_ModeSettingsCard.Description"), Kind::Choice { default: 0, options: &[
                res("Awake_NoKeepAwakeSelector.Content"),
                res("Awake_IndefiniteKeepAwakeSelector.Content"),
                res("Awake_TemporaryKeepAwakeSelector.Content"),
                res("Awake_ExpirableKeepAwakeSelector.Content"),
            ] }),
            open(only(card("expiration", res("Awake_ExpirationSettingsExpander.Header"), res("Awake_ExpirationSettingsExpander.Description"), Kind::None), "mode", 0, 3)),
            sub(field("expirationDateTime", res("Awake_ExpirationSettingsExpander_Date.Header"), Kind::Date)),
            sub(field("expirationDateTime#time", res("Awake_ExpirationSettingsExpander_Time.Header"), Kind::Time)),
            only(field("interval", res("Awake_IntervalSettingsCard.Header"), Kind::Pair(&[
                field("intervalHours", res("Awake_IntervalHoursInput.Header"), Kind::Number { default: 0, min: 0, max: 100_000 }),
                field("intervalMinutes", res("Awake_IntervalMinutesInput.Header"), Kind::Number { default: 1, min: 0, max: 60 }),
            ])), "mode", 0, 2),
            gray(card("keepDisplayOn", res("Awake_DisplaySettingsCard.Header"), res("Awake_DisplaySettingsCard.Description"), Kind::Switch(false)), "mode", 0, 0b1110),
            gray(card("allowDisplayOffWhileLocked", res("Awake_AllowDisplayOffWhileLockedSettingsCard.Header"), res("Awake_AllowDisplayOffWhileLockedSettingsCard.Description"), Kind::Switch(true)), "mode", 0, 0b1110),
            card("show_tray_icon", ("Icon next to the clock", "Icono junto al reloj"), ("Blue while the computer is kept awake, gray while it is not. Click it to change it", "Azul mientras el equipo se mantiene activo y gris cuando no. Haz clic en él para cambiarlo"), Kind::Switch(true)),
            group(res("Shortcut.Header")),
            field("toggle_shortcut", ("Turn Awake on or off", "Activar o desactivar Awake"), Kind::Keys(NO_KEYS)),
            field("minutes_30_shortcut", ("Keep awake for 30 minutes", "Mantener activo 30 minutos"), Kind::Keys(NO_KEYS)),
            field("hour_1_shortcut", ("Keep awake for 1 hour", "Mantener activo 1 hora"), Kind::Keys(NO_KEYS)),
            field("hours_2_shortcut", ("Keep awake for 2 hours", "Mantener activo 2 horas"), Kind::Keys(NO_KEYS)),
        ],
    },
    Page {
        key: "ColorPicker",
        shape: Shape::Bare,
        version: "2.1",
        fields: &[
            group(res("Shortcut.Header")),
            card("ActivationShortcut", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(win(false, true, false, b'C'))),
            field("activationaction", res("ColorPicker_ActivationAction.Header"), Kind::Choice { default: 1, options: &[res("ColorPicker_OpenEditor.Content"), res("ColorPicker_PickColor.Content")] }),
            card("mouse-actions", res("ColorPicker_MouseActions.Header"), res("ColorPicker_MouseActions.Description"), Kind::None),
            sub(field("primaryclickaction", res("ColorPicker_PrimaryClick.Header"), Kind::Choice { default: 0, options: CLICK })),
            sub(field("middleclickaction", res("ColorPicker_MiddleClick.Header"), Kind::Choice { default: 1, options: CLICK })),
            sub(field("secondaryclickaction", res("ColorPicker_SecondaryClick.Header"), Kind::Choice { default: 2, options: CLICK })),
            group(res("ColorFormats.Header")),
            card("copiedcolorrepresentation", res("ColorPicker_CopiedColorRepresentation.Header"), res("ColorPicker_CopiedColorRepresentation.Description"), Kind::CopiedFormat),
            card("showcolorname", res("ColorPicker_ShowColorName.Header"), res("ColorPicker_ShowColorName.Description"), Kind::Switch(false)),
            card("editoralwaysontop", ("Keep the editor on top", "Mantener el editor encima"), ("The editor stays above other windows, even when you switch to another app", "El editor queda por encima de las demás ventanas, también al pasar a otra aplicación"), Kind::Switch(true)),
            switch("changecursor", false, "Cross pointer while picking", "Puntero en cruz al elegir"),
            number("colorhistorylimit", (20, 0, 1000), "Colors to remember", "Colores que se recuerdan"),
            group(res("ColorPicker_Editor.Header")),
            field("formats", res("ColorPicker_ColorFormats.Header"), Kind::ColorFormats),
        ],
    },
    Page {
        key: "FindMyMouse",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            field("activation_method", res("MouseUtils_FindMyMouse_ActivationMethod.Header"), Kind::Choice { default: 0, options: &[res("MouseUtils_FindMyMouse_ActivationDoubleControlPress.Content"), res("MouseUtils_FindMyMouse_ActivationDoubleRightControlPress.Content"), res("MouseUtils_FindMyMouse_ActivationShakeMouse.Content"), res("MouseUtils_FindMyMouse_ActivationCustomizedShortcut.Content")] }),
            sub(any(field("include_win_key", res("MouseUtils_Include_Win_Key.Content"), Kind::Check(false)), "activation_method", 0, 0b0011)),
            sub(only(card("shaking_minimum_distance", res("MouseUtils_FindMyMouse_ShakingMinimumDistance.Header"), res("MouseUtils_FindMyMouse_ShakingMinimumDistance.Description"), Kind::Number { default: 1000, min: 0, max: 1000000 }), "activation_method", 0, 2)),
            sub(only(card("shaking_interval_ms", res("MouseUtils_FindMyMouse_ShakingIntervalMs.Header"), res("MouseUtils_FindMyMouse_ShakingIntervalMs.Description"), Kind::Number { default: 1000, min: 100, max: 10000 }), "activation_method", 0, 2)),
            sub(only(card("shaking_factor", res("MouseUtils_FindMyMouse_ShakingFactor.Header"), res("MouseUtils_FindMyMouse_ShakingFactor.Description"), Kind::Number { default: 400, min: 150, max: 10000 }), "activation_method", 0, 2)),
            sub(only(card("activation_shortcut", res("MouseUtils_FindMyMouse_ActivationShortcut.Header"), res("MouseUtils_FindMyMouse_ActivationShortcut.Description"), Kind::Keys(win(false, true, false, b'F'))), "activation_method", 0, 3)),
            sub(field("do_not_activate_on_game_mode", res("MouseUtils_Prevent_Activation_On_Game_Mode.Content"), Kind::Check(true))),
            card("appearance", res("Appearance_Behavior.Header"), NONE, Kind::None),
            sub(field("background_color", res("MouseUtils_FindMyMouse_BackgroundColor.Header"), Kind::Color { default: "#80000000", alpha: true })),
            sub(field("spotlight_color", res("MouseUtils_FindMyMouse_SpotlightColor.Header"), Kind::Color { default: "#80FFFFFF", alpha: true })),
            sub(field("spotlight_radius", res("MouseUtils_FindMyMouse_SpotlightRadius.Header"), Kind::Number { default: 100, min: 5, max: 2000 })),
            sub(card("spotlight_initial_zoom", res("MouseUtils_FindMyMouse_SpotlightInitialZoom.Header"), res("MouseUtils_FindMyMouse_SpotlightInitialZoom.Description"), Kind::Slider { default: 9., min: 1., max: 40., step: 1. })),
            sub(card("animation_duration_ms", res("MouseUtils_FindMyMouse_AnimationDurationMs.Header"), res("MouseUtils_FindMyMouse_AnimationDurationMs.Description"), Kind::Number { default: 500, min: 0, max: 10000 })),
            card("excluded", res("MouseUtils_FindMyMouse_ExcludedApps.Header"), res("MouseUtils_FindMyMouse_ExcludedApps.Description"), Kind::None),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "MouseHighlighter",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("activation_shortcut", res("MouseUtils_MouseHighlighter_ActivationShortcut.Header"), res("MouseUtils_MouseHighlighter_ActivationShortcut.Description"), Kind::Keys(win(false, true, false, b'H'))),
            sub(field("auto_activate", res("MouseUtils_AutoActivate.Content"), Kind::Check(false))),
            card("highlight_mode", res("MouseUtils_MouseHighlighter_Appearance.Header"), res("MouseUtils_MouseHighlighter_Appearance.Description"), Kind::Highlight),
            sub(any(field("left_button_click_color", res("MouseUtils_MouseHighlighter_PrimaryButtonClickColor.Header"), Kind::Color { default: "#a6BFFF00", alpha: true }), HIGHLIGHT, 0, 0b110)),
            sub(any(field("right_button_click_color", res("MouseUtils_MouseHighlighter_SecondaryButtonClickColor.Header"), Kind::Color { default: "#a600BFFF", alpha: true }), HIGHLIGHT, 0, 0b110)),
            sub(any(field("always_color", res("MouseUtils_MouseHighlighter_AlwaysColor.Header"), Kind::Color { default: "#00FF0000", alpha: true }), HIGHLIGHT, 0, 0b011)),
            sub(any(field("highlight_radius", res("MouseUtils_MouseHighlighter_HighlightRadius.Header"), Kind::Number { default: 30, min: 5, max: 2000 }), HIGHLIGHT, 0, 0b011)),
            sub(any(field("highlight_fade_delay_ms", res("MouseUtils_MouseHighlighter_FadeDelayMs.Header"), Kind::Number { default: 400, min: 0, max: 60000 }), HIGHLIGHT, 0, 0b011)),
            sub(any(field("highlight_fade_duration_ms", res("MouseUtils_MouseHighlighter_FadeDurationMs.Header"), Kind::Number { default: 400, min: 0, max: 60000 }), HIGHLIGHT, 0, 0b011)),
            sub(any(field("ripple_size", res("MouseUtils_MouseHighlighter_RippleSize.Header"), Kind::Number { default: 60, min: 10, max: 300 }), HIGHLIGHT, 0, 0b100)),
            sub(any(field("ripple_intensity", res("MouseUtils_MouseHighlighter_RippleIntensity.Header"), Kind::Slider { default: 0.7, min: 0.15, max: 1.35, step: 0.05 }), HIGHLIGHT, 0, 0b100)),
            sub(any(field("ripple_duration_ms", res("MouseUtils_MouseHighlighter_RippleDurationMs.Header"), Kind::Number { default: 480, min: 60, max: 2000 }), HIGHLIGHT, 0, 0b100)),
            sub(any(field("ripple_show_drag_trail", res("MouseUtils_MouseHighlighter_RippleShowDragTrail.Header"), Kind::Check(true)), HIGHLIGHT, 0, 0b100)),
            sub(any(field("ripple_show_release_pulse", res("MouseUtils_MouseHighlighter_RippleShowReleasePulse.Header"), Kind::Check(true)), HIGHLIGHT, 0, 0b100)),
        ],
    },
    Page {
        key: "MousePointerCrosshairs",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("activation_shortcut", res("MouseUtils_MousePointerCrosshairs_ActivationShortcut.Header"), res("MouseUtils_MousePointerCrosshairs_ActivationShortcut.Description"), Kind::Keys(win(false, false, true, b'P'))),
            sub(field("auto_activate", res("MouseUtils_AutoActivate.Content"), Kind::Check(false))),
            card("appearance", res("Appearance_Behavior.Header"), NONE, Kind::None),
            sub(field("crosshairs_color", res("MouseUtils_MousePointerCrosshairs_CrosshairsColor.Header"), Kind::Color { default: "#FF0000", alpha: false })),
            sub(field("crosshairs_opacity", res("MouseUtils_MousePointerCrosshairs_CrosshairsOpacity.Header"), Kind::Slider { default: 75., min: 1., max: 100., step: 1. })),
            sub(field("crosshairs_radius", res("MouseUtils_MousePointerCrosshairs_CrosshairsRadius.Header"), Kind::Number { default: 20, min: 0, max: 500 })),
            sub(field("crosshairs_thickness", res("MouseUtils_MousePointerCrosshairs_CrosshairsThickness.Header"), Kind::Number { default: 5, min: 1, max: 50 })),
            sub(field("crosshairs_border_color", res("MouseUtils_MousePointerCrosshairs_CrosshairsBorderColor.Header"), Kind::Color { default: "#FFFFFF", alpha: false })),
            sub(field("crosshairs_border_size", res("MouseUtils_MousePointerCrosshairs_CrosshairsBorderSize.Header"), Kind::Number { default: 1, min: 0, max: 50 })),
            sub(field("crosshairs_orientation", res("MouseUtils_MousePointerCrosshairs_CrosshairsOrientation.Header"), Kind::Choice { default: 0, options: &[res("MouseUtils_MousePointerCrosshairs_CrosshairsOrientation_Both.Content"), res("MouseUtils_MousePointerCrosshairs_CrosshairsOrientation_Vertical.Content"), res("MouseUtils_MousePointerCrosshairs_CrosshairsOrientation_Horizontal.Content")] })),
            sub(field("crosshairs_auto_hide", res("MouseUtils_MousePointerCrosshairs_CrosshairsAutoHide.Content"), Kind::Check(false))),
            sub(field("crosshairs_is_fixed_length_enabled", res("MouseUtils_MousePointerCrosshairs_IsCrosshairsFixedLengthEnabled.Header"), Kind::Switch(false))),
            sub(with(field("crosshairs_fixed_length", res("MouseUtils_MousePointerCrosshairs_CrosshairsFixedLength.Header"), Kind::Number { default: 1, min: 1, max: 10000 }), "crosshairs_is_fixed_length_enabled", false)),
            card("gliding_cursor_activation_shortcut", res("MouseUtils_GlidingCursor.Header"), res("MouseUtils_GlidingCursor.Description"), Kind::Keys(win(false, false, true, 0xBE))),
            sub(card("gliding_travel_speed", res("MouseUtils_GlidingCursor_InitialSpeed.Header"), res("MouseUtils_GlidingCursor_InitialSpeed.Description"), Kind::Slider { default: 25., min: 5., max: 60., step: 1. })),
            sub(card("gliding_delay_speed", res("MouseUtils_GlidingCursor_DelaySpeed.Header"), res("MouseUtils_GlidingCursor_DelaySpeed.Description"), Kind::Slider { default: 5., min: 5., max: 60., step: 1. })),
        ],
    },
    Page {
        key: "FancyZones",
        shape: Shape::AllWrapped,
        version: "1.0",
        fields: &[
            group(res("FancyZones_Editor_GroupSettings.Header")),
            card("editor", res("FancyZones_LaunchEditorButtonControl.Header"), res("FancyZones_LaunchEditorButtonControl.Description"), Kind::Open(Window::Zones, NONE)),
            card("fancyzones_editor_hotkey", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(win(false, true, false, 0xC0))),
            card("use_cursorpos_editor_startupscreen", res("FancyZones_UseCursorPosEditorStartupScreen.Header"), res("FancyZones_UseCursorPosEditorStartupScreen.Description"), Kind::Flag { default: true, first: false, options: &[res("FancyZones_LaunchPositionScreen.Content"), res("FancyZones_LaunchPositionMouse.Content")] }),
            group(res("FancyZones_Zones.Header")),
            open(card("zone-behavior", res("FancyZones_ZoneBehavior_GroupSettings.Header"), res("FancyZones_ZoneBehavior_GroupSettings.Description"), Kind::None)),
            sub(field("fancyzones_shiftDrag", res("FancyZones_ShiftDragCheckBoxControl_Header.Content"), Kind::Check(true))),
            sub(field("fancyzones_mouseSwitch", res("FancyZones_MouseDragCheckBoxControl_Header.Content"), Kind::Check(false))),
            sub(field("fancyzones_mouseMiddleClickSpanningMultipleZones", res("FancyZones_MouseMiddleClickSpanningMultipleZonesCheckBoxControl_Header.Content"), Kind::Check(false))),
            sub(field("fancyzones_mouseWheelLayoutSwitch", res("FancyZones_MouseWheelLayoutSwitchCheckBoxControl_Header.Content"), Kind::Check(false))),
            sub(field("fancyzones_show_on_all_monitors", res("FancyZones_ShowZonesOnAllMonitorsCheckBoxControl.Content"), Kind::Check(false))),
            sub(card("fancyzones_span_zones_across_monitors", res("FancyZones_SpanZonesAcrossMonitors.Header"), res("FancyZones_SpanZonesAcrossMonitors.Description"), Kind::Check(false))),
            sub(field("fancyzones_overlappingZonesAlgorithm", res("FancyZones_OverlappingZones.Header"), Kind::Choice { default: 0, options: &[
                res("FancyZones_OverlappingZonesSmallest.Content"),
                res("FancyZones_OverlappingZonesLargest.Content"),
                res("FancyZones_OverlappingZonesPositional.Content"),
                res("FancyZones_OverlappingZonesClosestCenter.Content"),
            ] })),
            open(card("fancyzones_systemTheme", res("FancyZones_Zone_Appearance.Header"), res("FancyZones_Zone_Appearance.Description"), Kind::Flag { default: true, first: false, options: &[res("FancyZones_Radio_Custom_Colors.Content"), res("FancyZones_Radio_Default_Theme.Content")] })),
            sub(field("fancyzones_showZoneNumber", res("FancyZones_ShowZoneNumberCheckBoxControl.Content"), Kind::Check(true))),
            sub(field("fancyzones_highlight_opacity", res("FancyZones_HighlightOpacity.Header"), Kind::Slider { default: 50., min: 0., max: 100., step: 1. })),
            sub(only(field("fancyzones_zoneHighlightColor", res("FancyZones_ZoneHighlightColor.Header"), Kind::Color { default: "#008CFF", alpha: false }), "fancyzones_systemTheme", 1, 0)),
            sub(only(field("fancyzones_zoneColor", res("FancyZones_InActiveColor.Header"), Kind::Color { default: "#AACDFF", alpha: false }), "fancyzones_systemTheme", 1, 0)),
            sub(only(field("fancyzones_zoneBorderColor", res("FancyZones_BorderColor.Header"), Kind::Color { default: "#FFFFFF", alpha: false }), "fancyzones_systemTheme", 1, 0)),
            sub(only(field("fancyzones_zoneNumberColor", res("FancyZones_NumberColor.Header"), Kind::Color { default: "#000000", alpha: false }), "fancyzones_systemTheme", 1, 0)),
            card("fancyzones_layoutNameLabelEnabled", res("FancyZones_LayoutNameLabel_GroupSettings.Header"), res("FancyZones_LayoutNameLabel_GroupSettings.Description"), Kind::Switch(true)),
            sub(with(field("fancyzones_layoutNameLabelPlacement", res("FancyZones_LayoutNameLabelPlacement.Header"), Kind::Choice { default: 1, options: &[
                res("FancyZones_LayoutNameLabelPlacementTopLeft.Content"),
                res("FancyZones_LayoutNameLabelPlacementTopCenter.Content"),
                res("FancyZones_LayoutNameLabelPlacementTopRight.Content"),
                res("FancyZones_LayoutNameLabelPlacementCenter.Content"),
                res("FancyZones_LayoutNameLabelPlacementBottomLeft.Content"),
                res("FancyZones_LayoutNameLabelPlacementBottomCenter.Content"),
                res("FancyZones_LayoutNameLabelPlacementBottomRight.Content"),
            ] }), "fancyzones_layoutNameLabelEnabled", true)),
            sub(with(field("fancyzones_layoutNameLabelTextColor", res("FancyZones_LayoutNameLabelTextColor.Header"), Kind::Color { default: "#FFFFFF", alpha: false }), "fancyzones_layoutNameLabelEnabled", true)),
            sub(with(field("fancyzones_layoutNameLabelBackgroundColor", res("FancyZones_LayoutNameLabelBackgroundColor.Header"), Kind::Color { default: "#262626", alpha: false }), "fancyzones_layoutNameLabelEnabled", true)),
            sub(with(field("fancyzones_layoutNameLabelFontSize", res("FancyZones_LayoutNameLabelFontSize.Header"), Kind::Number { default: 36, min: 8, max: 128 }), "fancyzones_layoutNameLabelEnabled", true)),
            sub(with(field("fancyzones_layoutNameLabelPadding", res("FancyZones_LayoutNameLabelPadding.Header"), Kind::Number { default: 12, min: 0, max: 64 }), "fancyzones_layoutNameLabelEnabled", true)),
            sub(with(field("fancyzones_layoutNameLabelDuration", res("FancyZones_LayoutNameLabelDuration.Header"), Kind::Number { default: 1500, min: 300, max: 10_000 }), "fancyzones_layoutNameLabelEnabled", true)),
            group(res("FancyZones_Windows.Header")),
            open(card("window-behavior", res("FancyZones_WindowBehavior_GroupSettings.Header"), res("FancyZones_WindowBehavior_GroupSettings.Description"), Kind::None)),
            sub(field("fancyzones_displayOrWorkAreaChange_moveWindows", res("FancyZones_DisplayOrWorkAreaChangeMoveWindowsCheckBoxControl.Content"), Kind::Check(true))),
            sub(field("fancyzones_zoneSetChange_moveWindows", res("FancyZones_ZoneSetChangeMoveWindows.Content"), Kind::Check(false))),
            sub(field("fancyzones_appLastZone_moveWindows", res("FancyZones_AppLastZoneMoveWindows.Content"), Kind::Check(false))),
            sub(field("fancyzones_openWindowOnActiveMonitor", res("FancyZones_OpenWindowOnActiveMonitor.Content"), Kind::Check(false))),
            sub(field("fancyzones_restoreSize", res("FancyZones_RestoreSize.Content"), Kind::Check(false))),
            sub(field("fancyzones_makeDraggedWindowTransparent", res("FancyZones_MakeDraggedWindowTransparentCheckBoxControl.Content"), Kind::Check(true))),
            sub(field("fancyzones_allowChildWindowSnap", res("FancyZones_AllowChildWindowSnap.Content"), Kind::Check(false))),
            sub(field("fancyzones_disableRoundCornersOnSnap", res("FancyZones_DisableRoundCornersOnWindowSnap.Content"), Kind::Check(false))),
            open(field("fancyzones_windowSwitching", res("FancyZones_WindowSwitching_GroupSettings.Header"), Kind::Switch(true))),
            sub(with(field("fancyzones_nextTab_hotkey", res("FancyZones_HotkeyNextTabControl.Header"), Kind::Keys(win(false, false, false, 0x22))), "fancyzones_windowSwitching", true)),
            sub(with(field("fancyzones_prevTab_hotkey", res("FancyZones_HotkeyPrevTabControl.Header"), Kind::Keys(win(false, false, false, 0x21))), "fancyzones_windowSwitching", true)),
            open(card("fancyzones_monitorRotation", res("FancyZones_MonitorRotation.Header"), res("FancyZones_MonitorRotation.Description"), Kind::Switch(false))),
            sub(with(card("fancyzones_monitorRotation_hotkey", res("FancyZones_MonitorRotationHotkeyControl.Header"), res("FancyZones_MonitorRotationHotkeyControl.Description"), Kind::Keys(Hotkey { win: false, ctrl: false, shift: false, alt: true, key: b'X' })), "fancyzones_monitorRotation", false)),
            open(card("fancyzones_overrideSnapHotkeys", res("FancyZones_OverrideSnapHotkeys.Header"), res("FancyZones_OverrideSnapHotkeys.Description"), Kind::Switch(false))),
            sub(with(field("fancyzones_moveWindowsBasedOnPosition", res("FancyZones_MoveWindow.Header"), Kind::Flag { default: false, first: false, options: &[res("FancyZones_MoveWindowLeftRightBasedOnZoneIndex.Text"), res("FancyZones_MoveWindowBasedOnRelativePosition.Text")] }), "fancyzones_overrideSnapHotkeys", false)),
            sub(with(field("fancyzones_moveWindowAcrossMonitors", res("FancyZones_MoveWindowsAcrossAllMonitorsCheckBoxControl.Content"), Kind::Check(false)), "fancyzones_overrideSnapHotkeys", false)),
            open(card("fancyzones_moveToZone", ("Move the window to a zone by its number", "Mover la ventana a una zona por su número"), ("The number that each zone shows; 0 is the tenth. Windows no longer uses these keys for the taskbar", "El número que muestra cada zona; el 0 es la décima. Windows deja de usar estas teclas para la barra de tareas"), Kind::Switch(false))),
            sub(with(field("fancyzones_moveToZone_keys", ("Keys", "Teclas"), Kind::Choice { default: 0, options: &[("Win + Alt + number", "Win + Alt + número"), ("Win + Shift + number", "Win + Mayús + número"), ("Win + Ctrl + number", "Win + Ctrl + número")] }), "fancyzones_moveToZone", false)),
            group(res("FancyZones_Layouts.Header")),
            card("fancyzones_quickLayoutSwitch", res("FancyZones_QuickLayoutSwitch.Header"), res("FancyZones_QuickLayoutSwitch.Description"), Kind::Switch(true)),
            sub(with(field("fancyzones_flashZonesOnQuickSwitch", res("FancyZones_FlashZonesOnQuickSwitch.Content"), Kind::Check(true)), "fancyzones_quickLayoutSwitch", true)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("FancyZones_ExcludeApps.Header"), res("FancyZones_ExcludeApps.Description"), Kind::None)),
            apps("fancyzones_excluded_apps"),
        ],
    },
    Page {
        key: "CursorWrap",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            field("activation_shortcut", res("MouseUtils_CursorWrap_ActivationShortcut.Header"), Kind::Keys(win(false, false, true, b'U'))),
            sub(field("auto_activate", res("MouseUtils_AutoActivate.Content"), Kind::Check(false))),
            sub(field("disable_wrap_during_drag", res("MouseUtils_CursorWrap_DisableWrapDuringDrag.Content"), Kind::Check(true))),
            sub(field("wrap_mode", res("MouseUtils_CursorWrap_WrapMode.Header"), Kind::Choice { default: 0, options: &[res("MouseUtils_CursorWrap_WrapMode_Both.Content"), res("MouseUtils_CursorWrap_WrapMode_VerticalOnly.Content"), res("MouseUtils_CursorWrap_WrapMode_HorizontalOnly.Content")] })),
            sub(card("activation_mode", res("MouseUtils_CursorWrap_ActivationMode.Header"), res("MouseUtils_CursorWrap_ActivationMode.Description"), Kind::Choice { default: 0, options: &[res("MouseUtils_CursorWrap_ActivationMode_Always.Content"), res("MouseUtils_CursorWrap_ActivationMode_HoldingCtrl.Content"), res("MouseUtils_CursorWrap_ActivationMode_HoldingShift.Content")] })),
            sub(field("disable_cursor_wrap_on_single_monitor", res("MouseUtils_CursorWrap_DisableOnSingleMonitor.Content"), Kind::Check(false))),
            sub(field("disable_cursor_wrap_in_game_mode", res("MouseUtils_CursorWrap_DisableInGameMode.Content"), Kind::Check(false))),
        ],
    },
    Page {
        key: "MouseButtonLock",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("options", res("MouseUtils_MouseButtonLock_Options.Header"), res("MouseUtils_MouseButtonLock_Options.Description"), Kind::None),
            sub(card("lmb_lock_enabled", res("MouseUtils_MouseButtonLock_LmbLock_Header.Text"), res("MouseUtils_MouseButtonLock_LmbLock_Description.Text"), Kind::Check(false))),
            sub(field("mouse-settings", res("MouseUtils_MouseButtonLock_LmbLock_Link.Text"), Kind::Link("ms-settings:mousetouchpad"))),
            sub(field("rmb_lock_enabled", res("MouseUtils_MouseButtonLock_RmbLock.Content"), Kind::Check(true))),
            sub(field("mmb_lock_enabled", res("MouseUtils_MouseButtonLock_MmbLock.Content"), Kind::Check(false))),
            sub(card("hold_duration_ms", res("MouseUtils_MouseButtonLock_HoldDuration.Header"), res("MouseUtils_MouseButtonLock_HoldDuration.Description"), Kind::Slider { default: 1200., min: 200., max: 2200., step: 100. })),
            sub(card("move_cancel_pixels", res("MouseUtils_MouseButtonLock_MoveCancelPixels.Header"), res("MouseUtils_MouseButtonLock_MoveCancelPixels.Description"), Kind::Number { default: 5, min: 0, max: 100 })),
        ],
    },
    Page {
        key: "AutoHideCursor",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("behavior", res("MouseUtils_AutoHideCursor_Behavior.Header"), res("MouseUtils_AutoHideCursor_Behavior.Description"), Kind::None),
            sub(card("hide_on_typing", res("MouseUtils_AutoHideCursor_HideOnTyping.Header"), res("MouseUtils_AutoHideCursor_HideOnTyping.Description"), Kind::Check(true))),
            sub(card("hide_on_idle", res("MouseUtils_AutoHideCursor_HideOnIdle.Header"), res("MouseUtils_AutoHideCursor_HideOnIdle.Description"), Kind::Check(false))),
            sub(with(card("idle_delay_ms", res("MouseUtils_AutoHideCursor_IdleDelay.Header"), res("MouseUtils_AutoHideCursor_IdleDelay.Description"), Kind::Seconds { default: 5, min: 1, max: 60 }), "hide_on_idle", false)),
        ],
    },
    Page {
        key: "AltWindowCycle",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("AltWindowCycle_Activation_GroupSettings.Header")),
            card("next_window_shortcut", res("AltWindowCycle_NextWindowShortcut.Header"), res("AltWindowCycle_NextWindowShortcut.Description"), Kind::Keys(Hotkey { win: false, ctrl: false, shift: false, alt: true, key: 0xC0 })),
            card("previous_window_shortcut", res("AltWindowCycle_PreviousWindowShortcut.Header"), res("AltWindowCycle_PreviousWindowShortcut.Description"), Kind::Keys(Hotkey { win: false, ctrl: false, shift: true, alt: true, key: 0xC0 })),
        ],
    },
    Page {
        key: "GrabAndMove",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("touchpad", res("GrabAndMove_TouchpadInfoBar.Title"), res("GrabAndMove_TouchpadInfoBar.Message"), Kind::Info(Tone::Info, None)),
            group(res("GrabAndMove_BehaviorSettingsGroup.Header")),
            open(field("modifierKey", res("GrabAndMove_ModifierKey.Header"), Kind::Choice { default: 0, options: &[res("GrabAndMove_ModifierKey_Alt.Content"), res("GrabAndMove_ModifierKey_Win.Content")] })),
            sub(only(field("shouldAbsorbAlt", res("GrabAndMove_ShouldAbsorbAlt.Content"), Kind::Check(true)), "modifierKey", 0, 0)),
            sub(card("useAltResize", res("GrabAndMove_UseAltResize.Header"), res("GrabAndMove_UseAltResize.Description"), Kind::Check(true))),
            sub(with(card("oppositeResizeModifier", ("Opposite-edge resize modifier", "Tecla para el borde opuesto"), ("Hold this key together with the activation modifier and drag with either mouse button to resize the opposite edge or corner. Choose a key that avoids your input-language and application shortcuts.", "Mantenla pulsada junto con la tecla de activación y arrastra con cualquier botón del ratón para mover el borde o la esquina opuestos. Elige una tecla que no choque con tu idioma ni con los atajos de tus programas."), Kind::Choice { default: 0, options: &[
                res("GrabAndMove_OppositeResizeModifier_Ctrl.Content"),
                res("GrabAndMove_OppositeResizeModifier_Shift.Content"),
                ("Disabled", "Deshabilitado"),
            ] }), "useAltResize", true)),
            field("doNotActivateOnGameMode", res("GrabAndMove_DoNotActivateOnGameMode.Header"), Kind::Switch(true)),
            card("showGeometry", res("GrabAndMove_ShowGeometry.Header"), res("GrabAndMove_ShowGeometry.Description"), Kind::Switch(false)),
            card("separateMove", ("Move windows", "Mover ventanas"), ("Hold the modifier key and slide one finger on the touchpad or touchscreen to move a window.", "Mantén pulsada la tecla modificadora y desliza un dedo por el panel táctil o la pantalla táctil para mover una ventana."), Kind::Switch(false)),
            open(card("separateResize", ("Resize windows with two fingers", "Cambiar el tamaño de las ventanas con dos dedos"), ("Hold the modifier key and use two fingers on the touchpad or touchscreen.", "Mantén pulsada la tecla modificadora y usa dos dedos en el panel táctil o la pantalla táctil."), Kind::Switch(false))),
            sub(with(card("separatePinch", ("Resize gesture", "Gesto para cambiar el tamaño"), ("For drag, start outside the center of the window and slide both fingers together. For pinch, spread two fingers apart or bring them together.", "Para arrastrar, empieza fuera del centro de la ventana y desliza los dos dedos a la vez. Para pellizcar, separa o junta dos dedos."), Kind::Flag { default: false, first: false, options: &[("Two-finger drag", "Arrastrar con dos dedos"), ("Pinch to resize", "Pellizcar para cambiar el tamaño")] }), "separateResize", true)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("GrabAndMove_ExcludeApps.Header"), res("GrabAndMove_ExcludeApps.Description"), Kind::None)),
            apps("excluded_apps"),
            open(card("excluded-for-modifier", res("GrabAndMove_ExcludeAppsForModifier.Header"), res("GrabAndMove_ExcludeAppsForModifier.Description"), Kind::None)),
            sub(field("excluded_apps_for_modifier", res("GrabAndMove_ExcludeAppsForModifier_TextBoxControl.PlaceholderText"), Kind::Apps)),
        ],
    },
    Page {
        key: "MouseJump",
        shape: Shape::Wrapped,
        version: "1.1",
        fields: &[
            card("activation_shortcut", res("MouseUtils_MouseJump_ActivationShortcut.Header"), res("MouseUtils_MouseJump_ActivationShortcut.Description"), Kind::Keys(win(false, true, false, b'D'))),
            field("thumbnail_size", res("MouseUtils_MouseJump_ThumbnailSize.Header"), Kind::Size { width: 1600, height: 1200 }),
            card("appearance", res("MouseUtils_MouseJump_Appearance.Header"), NONE, Kind::None),
            sub(field("preview", res("MouseUtils_MouseJump_Appearance.Header"), Kind::JumpPreview)),
            sub(card("preview_type", res("MouseUtils_MouseJump_PreviewType.Header"), res("MouseUtils_MouseJump_PreviewType.Description"), Kind::Words { default: "Bezelled", options: &[("Compact", res("MouseUtils_MouseJump_PreviewType_Compact.Text")), ("Bezelled", res("MouseUtils_MouseJump_PreviewType_Bezelled.Text")), ("Custom", res("MouseUtils_MouseJump_PreviewType_Custom.Text"))] })),
            sub(custom(card("background_color_1", res("MouseUtils_MouseJump_BackgroundColor1.Header"), res("MouseUtils_MouseJump_BackgroundColor1.Description"), Kind::Color { default: "#0D57D2", alpha: false }))),
            sub(custom(card("background_color_2", res("MouseUtils_MouseJump_BackgroundColor2.Header"), res("MouseUtils_MouseJump_BackgroundColor2.Description"), Kind::Color { default: "#0344C0", alpha: false }))),
            sub(custom(card("border_thickness", res("MouseUtils_MouseJump_BorderThickness.Header"), res("MouseUtils_MouseJump_BorderThickness.Description"), Kind::Number { default: 6, min: 0, max: 25 }))),
            sub(custom(card("border_color", res("MouseUtils_MouseJump_BorderColor.Header"), res("MouseUtils_MouseJump_BorderColor.Description"), Kind::Color { default: "#0078D4", alpha: false }))),
            sub(custom(card("border_3d_depth", res("MouseUtils_MouseJump_Border3dDepth.Header"), res("MouseUtils_MouseJump_Border3dDepth.Description"), Kind::Number { default: 0, min: 0, max: 25 }))),
            sub(custom(card("border_padding", res("MouseUtils_MouseJump_BorderPadding.Header"), res("MouseUtils_MouseJump_BorderPadding.Description"), Kind::Number { default: 4, min: 0, max: 25 }))),
            sub(custom(card("bezel_thickness", res("MouseUtils_MouseJump_BezelThickness.Header"), res("MouseUtils_MouseJump_BezelThickness.Description"), Kind::Number { default: 15, min: 0, max: 25 }))),
            sub(custom(card("bezel_color", res("MouseUtils_MouseJump_BezelColor.Header"), res("MouseUtils_MouseJump_BezelColor.Description"), Kind::Color { default: "#222222", alpha: false }))),
            sub(custom(card("bezel_3d_depth", res("MouseUtils_MouseJump_Bezel3dDepth.Header"), res("MouseUtils_MouseJump_Bezel3dDepth.Description"), Kind::Number { default: 3, min: 0, max: 25 }))),
            sub(custom(card("screen_margin", res("MouseUtils_MouseJump_ScreenMargin.Header"), res("MouseUtils_MouseJump_ScreenMargin.Description"), Kind::Number { default: 4, min: 0, max: 25 }))),
            sub(custom(card("screen_color_1", res("MouseUtils_MouseJump_ScreenColor1.Header"), res("MouseUtils_MouseJump_ScreenColor1.Description"), Kind::Color { default: "#191970", alpha: false }))),
            sub(custom(card("screen_color_2", res("MouseUtils_MouseJump_ScreenColor2.Header"), res("MouseUtils_MouseJump_ScreenColor2.Description"), Kind::Color { default: "#191970", alpha: false }))),
        ],
    },
    Page {
        key: "LightSwitch",
        shape: Shape::AllWrapped,
        version: "1.0",
        fields: &[
            group(res("LightSwitch_ShortcutsSettingsGroup.Header")),
            card("toggle-theme-hotkey", res("LightSwitch_ThemeToggle_Shortcut.Header"), res("LightSwitch_ThemeToggle_Shortcut.Description"), Kind::Keys(win(true, true, false, b'D'))),
            group(res("LightSwitch_ScheduleSettingsGroup.Header")),
            open(card("scheduleMode", res("LightSwitch_ModeSettingsExpander.Header"), res("LightSwitch_ModeSettingsExpander.Description"), Kind::Words { default: "Off", options: &[
                ("Off", res("LightSwitch_ModeOff.Content")),
                ("FixedHours", res("LightSwitch_ModeManual.Content")),
                ("SunsetToSunrise", res("LightSwitch_ModeSunsetToSunrise.Content")),
                ("FollowNightLight", res("LightSwitch_ModeFollowNightLight.Content")),
                ("ExternalMonitor", ("With an external monitor", "Con un monitor externo")),
            ] })),
            sub(scheduled(card("monitor_theme", ("Theme with an external monitor", "Tema con un monitor externo"), ("With only the built-in screen, the other one. A desktop computer always counts as connected", "Solo con la pantalla integrada, el contrario. Un equipo de sobremesa cuenta siempre como conectado"), Kind::Words { default: "Light", options: &[("Light", res("Radio_Theme_Light.Content")), ("Dark", res("Radio_Theme_Dark.Content"))] }), "ExternalMonitor")),
            sub(scheduled(field("darkTime", res("LightSwitch_TurnOnDarkMode.Header"), Kind::Clock(1200)), "FixedHours")),
            sub(scheduled(field("lightTime", res("LightSwitch_TurnOffDarkMode.Header"), Kind::Clock(480)), "FixedHours")),
            sub(scheduled(card("location", res("LightSwitch_LocationSettingsCard.Header"), res("LightSwitch_LocationSettingsCard.Description"), Kind::Location), "SunsetToSunrise")),
            sub(scheduled(card("offsets", res("LightSwitch_OffsetSettingsCard.Header"), res("LightSwitch_OffsetSettingsCard.Description"), Kind::Pair(&[
                field("sunrise_offset", res("LightSwitch_SunriseText.Text"), Kind::Number { default: 0, min: -1439, max: 1439 }),
                field("sunset_offset", res("LightSwitch_SunsetText.Text"), Kind::Number { default: 0, min: -1439, max: 1439 }),
            ])), "SunsetToSunrise")),
            sub(scheduled(field("timeline", NONE, Kind::Timeline), "FixedHours")),
            sub(scheduled(field("timeline-sun", NONE, Kind::Timeline), "SunsetToSunrise")),
            sub(scheduled(field("schedule-off", res("LightSwitch_ScheduleOffMessage.Title"), Kind::Info(Tone::Info, None)), "Off")),
            sub(scheduled(field("night-light", res("LightSwitch_FollowNightLightCardMessage.Text"), Kind::Info(Tone::Info, Some((res("LightSwitch_NightLightSettingsButton.Content"), "ms-settings:nightlight")))), "FollowNightLight")),
            scheduled(field("location-warning", NONE, Kind::LocationWarning), "SunsetToSunrise"),
            group(res("LightSwitch_BehaviorSettingsGroup.Header")),
            open(card("apply-to", res("LightSwitch_ApplyDarkModeExpander.Header"), res("LightSwitch_ApplyDarkModeExpander.Description"), Kind::None)),
            sub(card("changeSystem", ("Taskbar and Start", "Barra de tareas e Inicio"), ("Also the notification area and Quick Settings, as Windows changes them together. Clear it to leave them as they are", "También el área de notificación y la configuración rápida, porque Windows las cambia juntas. Desmárcala para dejarlas como están"), Kind::Check(true))),
            sub(card("changeApps", res("LightSwitch_AppsCheckbox.Header"), ("Browsers, File Explorer, Settings and the rest of the apps that follow Windows", "Navegadores, Explorador de archivos, Configuración y el resto de aplicaciones que siguen a Windows"), Kind::Check(true))),
            with(card("keep_accent", ("Keep the accent color of the taskbar", "Conservar el color de énfasis de la barra de tareas"), ("If it is off, the color is taken away with the light theme and comes back with the dark one", "Si está desactivado, el color se quita con el tema claro y vuelve con el oscuro"), Kind::Switch(false)), "changeSystem", true),
            group(("Do not disturb", "No molestar")),
            card("wait_full_screen", ("Wait while something is in full screen", "Esperar mientras haya algo a pantalla completa"), ("The schedule changes the theme when the game, film or presentation is over. The shortcut always works", "El horario cambia el tema cuando termina el juego, la película o la presentación. El atajo funciona siempre"), Kind::Switch(false)),
            open(card("excluded", ("Wait while one of these apps is in front", "Esperar mientras una de estas aplicaciones esté delante"), ("The schedule changes the theme when you go to another window", "El horario cambia el tema cuando pasas a otra ventana"), Kind::None)),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "PowerDisplay",
        shape: Shape::Bare,
        version: "1",
        fields: &[
            group(res("PowerDisplayGroupHeader.Header")),
            open(card("flyout", res("PowerDisplayFlyoutHeader.Header"), NONE, Kind::Signal(crate::modules::POWER_DISPLAY_TOGGLE, res("PowerDisplay_LaunchButton.Content")))),
            sub(field("activation_shortcut", res("PowerDisplay_ActivationShortcut.Header"), Kind::Keys(win(true, true, false, b'P')))),
            sub(card("monitor_refresh_delay", res("PowerDisplay_MonitorRefreshDelay.Header"), res("PowerDisplay_MonitorRefreshDelay.Description"), Kind::Numbers { default: 5, options: &[(1, ("1", "1")), (2, ("2", "2")), (3, ("3", "3")), (5, ("5", "5")), (10, ("10", "10"))] })),
            sub(card("mouse_wheel_control_mode", res("PowerDisplay_MouseWheelControlMode.Header"), res("PowerDisplay_MouseWheelControlMode.Description"), Kind::Choice { default: 0, options: &[
                res("PowerDisplay_MouseWheelControlMode_Off.Content"),
                res("PowerDisplay_MouseWheelControlMode_PrimaryDisplay.Content"),
                res("PowerDisplay_MouseWheelControlMode_AllDisplays.Content"),
            ] })),
            sub(card("mouse_wheel_increment", res("PowerDisplay_MouseWheelIncrement.Header"), res("PowerDisplay_MouseWheelIncrement.Description"), Kind::Numbers { default: 5, options: &[(1, ("1", "1")), (2, ("2", "2")), (5, ("5", "5")), (10, ("10", "10")), (15, ("15", "15")), (20, ("20", "20")), (25, ("25", "25"))] })),
            sub(card("brightness_up_shortcut", ("Brightness up", "Subir el brillo"), ("By the step above, on the monitors of the mouse wheel, or on all of them if it is off", "Lo que diga el paso de arriba, en los monitores de la rueda del ratón, o en todos si está desactivada"), Kind::Keys(NO_KEYS))),
            sub(field("brightness_down_shortcut", ("Brightness down", "Bajar el brillo"), Kind::Keys(NO_KEYS))),
            sub(field("restore_settings_on_startup", res("PowerDisplay_RestoreSettingsOnStartup.Content"), Kind::Check(false))),
            sub(field("show_system_tray_icon", res("PowerDisplay_ShowSystemTrayIcon.Content"), Kind::Check(true))),
            sub(field("show_profile_switcher", res("PowerDisplay_ShowProfileSwitcher.Content"), Kind::Check(true))),
            sub(field("show_identify_monitors_button", res("PowerDisplay_ShowIdentifyMonitorsButton.Content"), Kind::Check(true))),
        ],
    },
    Page {
        key: "TextExtractor",
        shape: Shape::Bare,
        version: "1",
        fields: &[
            field("snipping-tool", res("TextExtractor_UseSnippingToolWarning.Title"), Kind::Info(Tone::Info, None)),
            field("ocr-languages", res("TextExtractor_SupportedLanguages.Title"), Kind::Info(Tone::Info, Some((res("TextExtractor_SupportedLanguages_Link.Content"), super::catalog::docs!("supported-languages"))))),
            group(res("Shortcut.Header")),
            card("ActivationShortcut", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(win(false, true, false, b'T'))),
            field("PreferredLanguage", res("TextExtractor_Languages.Header"), Kind::OcrLanguage),
            card("DefaultCaptureMode", ("Default capture mode", "Modo de captura predeterminado"), ("Sets the default format for text from a selected region. Press S or T to temporarily toggle single line or table for the current capture.", "El formato del texto de la zona elegida. Pulsa S o T para cambiar a una sola línea o a tabla solo en esa captura."), Kind::Choice { default: 0, options: &[
                ("Normal", "Normal"),
                ("Single line", "Una sola línea"),
                ("Table", "Tabla"),
            ] }),
        ],
    },
    Page {
        key: "CropAndLock",
        shape: Shape::AllWrapped,
        version: "0.0.1",
        fields: &[
            group(res("CropAndLock_Activation_GroupSettings.Header")),
            card("thumbnail-hotkey", res("CropAndLock_ThumbnailActivation_Shortcut.Header"), res("CropAndLock_ThumbnailActivation_Shortcut.Description"), Kind::Keys(win(true, true, false, b'T'))),
            card("reparent-hotkey", res("CropAndLock_ReparentActivation_Shortcut.Header"), res("CropAndLock_ReparentActivation_Shortcut.Description"), Kind::Keys(win(true, true, false, b'R'))),
            card("screenshot-hotkey", res("CropAndLock_ScreenshotActivation_Shortcut.Header"), res("CropAndLock_ScreenshotActivation_Shortcut.Description"), Kind::Keys(win(true, true, false, b'S'))),
        ],
    },
    Page {
        key: "AdvancedPaste",
        shape: Shape::Wrapped,
        version: "1",
        fields: &[
            group(res("AdvancedPaste_BehaviorSettingsGroup.Header")),
            open(field("advanced-paste-ui-hotkey", res("AdvancedPasteUI_Shortcut.Header"), Kind::Keys(win(false, true, false, b'V')))),
            sub(field("EnableClipboardPreview", res("AdvancedPaste_EnableClipboardPreview.Content"), Kind::Check(true))),
            sub(field("CloseAfterLosingFocus", res("AdvancedPaste_CloseAfterLosingFocus.Content"), Kind::Check(false))),
            sub(card("ShowCustomPreview", res("AdvancedPaste_ShowCustomPreviewSettingsCard.Header"), res("AdvancedPaste_ShowCustomPreviewSettingsCard.Description"), Kind::Check(true))),
            group(("Clipboard history", "Historial del portapapeles")),
            card(crate::modules::advanced_paste::keep::KEY, ("Keep the clipboard history after a restart", "Conservar el historial del portapapeles tras reiniciar"), ("Windows forgets it when the computer restarts. ToysRust keeps the texts you copy, the last 200 of 30 days, and shows them with Windows' own. What programs mark as private, such as passwords, is never kept.", "Windows lo olvida al reiniciar el equipo. ToysRust guarda los textos que copias, los últimos 200 de 30 días, y los muestra con los de Windows. Nunca guarda lo que los programas marcan como privado, como las contraseñas."), Kind::Switch(false)),
            card("kept-clipboard", KEPT_CLIPBOARD.0, KEPT_CLIPBOARD.1, Kind::KeptClipboard),
            group(res("AdvancedPaste_Direct_Access_Hotkeys_GroupSettings.Header")),
            field("paste-as-plain-hotkey", res("PasteAsPlainText_Shortcut.Header"), Kind::Keys(win(true, false, true, b'V'))),
            field("paste-as-markdown-hotkey", res("PasteAsMarkdown_Shortcut.Header"), Kind::Keys(NO_KEYS)),
            field("paste-as-json-hotkey", res("PasteAsJson_Shortcut.Header"), Kind::Keys(NO_KEYS)),
            action("additional-actions/image-to-text/shortcut", "additional-actions/image-to-text/isShown", res("ImageToText.Header")),
            field("additional-actions/paste-as-file/isShown", res("PasteAsFile.Header"), Kind::Switch(true)),
            sub(paste_file(action("additional-actions/paste-as-file/paste-as-txt-file/shortcut", "additional-actions/paste-as-file/paste-as-txt-file/isShown", res("PasteAsTxtFile.Header")))),
            sub(paste_file(action("additional-actions/paste-as-file/paste-as-png-file/shortcut", "additional-actions/paste-as-file/paste-as-png-file/isShown", res("PasteAsPngFile.Header")))),
            sub(paste_file(action("additional-actions/paste-as-file/paste-as-jpg-file/shortcut", "additional-actions/paste-as-file/paste-as-jpg-file/isShown", res("PasteAsJpgFile.Header")))),
            sub(paste_file(card("paste-as-jpg-quality", res("PasteAsJpgQuality.Header"), res("PasteAsJpgQuality.Description"), Kind::Slider { default: 90., min: 1., max: 100., step: 1. }))),
            sub(paste_file(action("additional-actions/paste-as-file/paste-as-html-file/shortcut", "additional-actions/paste-as-file/paste-as-html-file/isShown", res("PasteAsHtmlFile.Header")))),
            group(("Paste with AI", "Pegar con IA")),
            card("ai_enabled", ("Paste with AI", "Pegar con IA"), ("Rewrites the copied text as you say, with an AI service or a program on this computer. Nothing is sent until you use it.", "Reescribe el texto copiado como le digas, con un servicio de IA o un programa de este equipo. No se envía nada hasta que lo usas."), Kind::Switch(false)),
            with(field("ai_provider", ("AI service", "Servicio de IA"), Kind::Words { default: "ollama", options: &[
                ("ollama", ("Ollama", "Ollama")), ("lmstudio", ("LM Studio", "LM Studio")), ("gemini", ("Google Gemini", "Google Gemini")),
                ("openai", ("OpenAI", "OpenAI")), ("openrouter", ("OpenRouter", "OpenRouter")), ("other", ("Other", "Otro")),
            ] }), "ai_enabled", false),
            with(only_word(field("ai_address", ("Address", "Dirección"), Kind::Text), "ai_provider", "ollama", OTHER), "ai_enabled", false),
            with(card("ai_model", ("Model", "Modelo"), ("Its name as the service writes it.", "Su nombre tal como lo escribe el servicio."), Kind::Model), "ai_enabled", false),
        ],
    },
    Page {
        key: "Keyboard Manager",
        shape: Shape::Wrapped,
        version: "1",
        fields: &[
            group(res("KeyboardManager_Editor.Header")),
            open(card("editor", res("KeyboardManager_OpenNewEditor.Header"), res("KeyboardManager_OpenNewEditor.Description"), Kind::Open(Window::Keyboard, res("KeyboardManager_LaunchEditor_Button.Content")))),
            sub(card("EditorShortcut", res("KeyboardManager_Editor_Open_Shortcut.Header"), res("KeyboardManager_Editor_Open_Shortcut.Description"), Kind::Keys(crate::modules::KEYBOARD_EDITOR_SHORTCUT))),
        ],
    },
    Page {
        key: "QuickAccent",
        shape: Shape::Except(&["activation_key", "do_not_activate_on_game_mode", "show_description", "sort_by_usage_frequency", "start_selection_from_the_left"]),
        version: "0.0.1",
        fields: &[
            group(res("QuickAccent_Activation_GroupSettings.Header")),
            open(card("activation_key", res("QuickAccent_Activation_Shortcut.Header"), res("QuickAccent_Activation_Shortcut.Description"), Kind::Choice { default: 2, options: &[res("QuickAccent_Activation_Key_Arrows.Content"), res("QuickAccent_Activation_Key_Space.Content"), res("QuickAccent_Activation_Key_Either.Content"), res("QuickAccent_Activation_Key_PressAndHold.Content")] })),
            sub(only(card("hold_duration_ms", res("QuickAccent_HoldDurationMs.Header"), res("QuickAccent_HoldDurationMs.Description"), Kind::Number { default: 500, min: 100, max: 3000 }), "activation_key", 2, 3)),
            sub(field("do_not_activate_on_game_mode", res("QuickAccent_Prevent_Activation_On_Game_Mode.Content"), Kind::Check(true))),
            group(res("QuickAccent_Language.Header")),
            card("selected_lang", res("QuickAccent_SelectedLanguage.Header"), res("QuickAccent_SelectedLanguage.Description"), Kind::Sets(LANGUAGES)),
            card("guide", res("QuickAccent_ReferenceGuide_Card.Header"), res("QuickAccent_ReferenceGuide_Card.Description"), Kind::Open(Window::AccentGuide, NONE)),
            no_sets(card("no-sets", res("QuickAccent_NoCharacterSets.Title"), res("QuickAccent_NoCharacterSets.Message"), Kind::Info(Tone::Warn, None))),
            group(res("QuickAccent_Toolbar.Header")),
            field("toolbar_position", res("QuickAccent_ToolbarPosition.Header"), Kind::Words { default: "Top center", options: &[("Top center", res("QuickAccent_ToolbarPosition_TopCenter.Content")), ("Bottom center", res("QuickAccent_ToolbarPosition_BottomCenter.Content")), ("Left", res("QuickAccent_ToolbarPosition_Left.Content")), ("Right", res("QuickAccent_ToolbarPosition_Right.Content")), ("Top right corner", res("QuickAccent_ToolbarPosition_TopRightCorner.Content")), ("Top left corner", res("QuickAccent_ToolbarPosition_TopLeftCorner.Content")), ("Bottom right corner", res("QuickAccent_ToolbarPosition_BottomRightCorner.Content")), ("Bottom left corner", res("QuickAccent_ToolbarPosition_BottomLeftCorner.Content")), ("Center", res("QuickAccent_ToolbarPosition_Center.Content"))] }),
            field("show_description", res("QuickAccent_Description_Indicator.Header"), Kind::Switch(false)),
            card("sort_by_usage_frequency", res("QuickAccent_SortByUsageFrequency_Indicator.Header"), res("QuickAccent_SortByUsageFrequency_Indicator.Description"), Kind::Switch(false)),
            card("start_selection_from_the_left", res("QuickAccent_StartSelectionFromTheLeft_Indicator.Header"), res("QuickAccent_StartSelectionFromTheLeft_Indicator.Description"), Kind::Switch(false)),
            group(res("QuickAccent_Behavior.Header")),
            any(card("input_time_ms", res("QuickAccent_InputTimeMs.Header"), res("QuickAccent_InputTimeMs.Description"), Kind::Number { default: 300, min: 100, max: 10_000 }), "activation_key", 2, 0b0111),
            card("excluded", res("QuickAccent_ExcludedApps.Header"), res("QuickAccent_ExcludedApps.Description"), Kind::None),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "Measure Tool",
        shape: Shape::Except(&["ActivationShortcut", "ContinuousCapture", "DrawFeetOnCross", "PerColorChannelEdgeDetection"]),
        version: "1",
        fields: &[
            group(res("MeasureTool_ActivationSettings.Header")),
            card("ActivationShortcut", res("MeasureTool_ActivationShortcut.Header"), res("MeasureTool_ActivationShortcut.Description"), Kind::Keys(win(true, true, false, b'M'))),
            card("DefaultMeasureStyle", res("MeasureTool_DefaultMeasureStyle.Header"), res("MeasureTool_DefaultMeasureStyle.Description"), Kind::Choice { default: 0, options: &[
                res("MeasureTool_DefaultMeasureStyle_None.Content"),
                res("MeasureTool_DefaultMeasureStyle_Bounds.Content"),
                res("MeasureTool_DefaultMeasureStyle_Spacing.Content"),
                res("MeasureTool_DefaultMeasureStyle_Horizontal_Spacing.Content"),
                res("MeasureTool_DefaultMeasureStyle_Vertical_Spacing.Content"),
            ] }),
            group(res("MeasureTool_Settings.Header")),
            card("ContinuousCapture", res("MeasureTool_ContinuousCapture.Header"), res("MeasureTool_ContinuousCapture.Description"), Kind::Switch(false)),
            only(field("continuous-warning", res("MeasureTool_ContinuousCapture_Information.Title"), Kind::Info(Tone::Warn, None)), "ContinuousCapture", 0, 1),
            card("PerColorChannelEdgeDetection", res("MeasureTool_PerColorChannelEdgeDetection.Header"), res("MeasureTool_PerColorChannelEdgeDetection.Description"), Kind::Switch(false)),
            field("PixelTolerance", res("MeasureTool_PixelTolerance.Header"), Kind::Slider { default: 30., min: 0., max: 255., step: 1. }),
            card("UnitsOfMeasure", res("MeasureTool_UnitsOfMeasure.Header"), res("MeasureTool_UnitsOfMeasure.Description"), Kind::Choice { default: 0, options: &[
                res("MeasureTool_UnitsOfMeasure_Pixels.Content"),
                res("MeasureTool_UnitsOfMeasure_Inches.Content"),
                res("MeasureTool_UnitsOfMeasure_Centimeters.Content"),
                res("MeasureTool_UnitsOfMeasure_Millimeters.Content"),
                res("MeasureTool_UnitsOfMeasure_DIP.Content"),
            ] }),
            card("DrawFeetOnCross", res("MeasureTool_DrawFeetOnCross.Header"), res("MeasureTool_DrawFeetOnCross.Description"), Kind::Switch(true)),
            field("MeasureCrossColor", res("MeasureTool_MeasureCrossColor.Header"), Kind::Color { default: "#FF4500", alpha: false }),
        ],
    },
    Page {
        key: "Shortcut Guide",
        shape: Shape::Wrapped,
        version: "2.0",
        fields: &[
            group(res("Shortcut.Header")),
            card("open_shortcutguide", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(win(false, true, false, 0xBF))),
            card("win_key_action", res("ShortcutGuide_WindowsKeyAction.Header"), res("ShortcutGuide_WindowsKeyAction.Description"), Kind::Choice { default: 1, options: &[
                res("ShortcutGuide_WindowsKeyAction_Off.Content"),
                res("ShortcutGuide_WindowsKeyAction_TaskbarIndicators.Content"),
                res("ShortcutGuide_WindowsKeyAction_OpenShortcutGuide.Content"),
            ] }),
            sub(gray(field("press_time", res("ShortcutGuide_PressTime.Header"), Kind::Number { default: 900, min: 100, max: 5000 }), "win_key_action", 1, 0b110)),
            sub(only(field("close_on_windows_key_release", res("ShortcutGuide_CloseOnWindowsKeyRelease.Content"), Kind::Check(true)), "win_key_action", 1, 2)),
            group(res("Appearance_Behavior.Header")),
            field("theme", res("ColorModeHeader.Header"), Kind::Words { default: "system", options: &[
                ("dark", res("Radio_Theme_Dark.Content")),
                ("light", res("Radio_Theme_Light.Content")),
                ("system", res("Radio_Theme_Default.Content")),
            ] }),
            field("colors-link", res("Windows_Color_Settings.Content"), Kind::Link("ms-settings:colors")),
            field("window_position", res("ShortcutGuide_WindowPosition.Header"), Kind::Choice { default: 0, options: &[res("ShortcutGuide_WindowPosition_Left.Content"), res("ShortcutGuide_WindowPosition_Right.Content")] }),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("ShortcutGuide_DisabledApps.Header"), res("ShortcutGuide_DisabledApps.Description"), Kind::None)),
            apps("disabled_apps"),
        ],
    },
    Page {
        key: "PowerRename",
        shape: Shape::Flat("power-rename-settings.json"),
        version: "",
        fields: &[
            group(res("PowerRename_ShellIntegration.Header")),
            field("ExtendedContextMenuOnly", res("PowerRename_Toggle_ContextMenu.Header"), Kind::Flag { default: false, first: false, options: &[res("PowerRename_Toggle_StandardContextMenu.Content"), res("PowerRename_Toggle_ExtendedContextMenu.Content")] }),
            sub(field("ShowIcon", res("PowerRename_Toggle_HideIcon.Content"), Kind::Unticks(true))),
            card("extended-info", res("ExtendedContextMenuInfo.Title"), NONE, Kind::Info(Tone::Info, None)),
            group(res("PowerRename_AutoCompleteHeader.Header")),
            open(field("MRUEnabled", res("PowerRename_Toggle_AutoComplete.Header"), Kind::Switch(true))),
            sub(with(field("MaxMRUSize", res("PowerRename_Toggle_MaxDispListNum.Header"), Kind::Number { default: 10, min: 0, max: 20 }), "MRUEnabled", true)),
            field("PersistState", res("PowerRename_Toggle_RestoreFlagsOnLaunch.Header"), Kind::Switch(true)),
            group(res("PowerRename_BehaviorHeader.Header")),
            card("UseBoostLib", res("PowerRename_Toggle_UseBoostLib.Header"), res("PowerRename_Toggle_UseBoostLib.Description"), Kind::Switch(false)),
        ],
    },
    Page {
        key: "Peek",
        shape: Shape::Split("preview-settings.json", &["SourceCodeWrapText", "SourceCodeTryFormat", "SourceCodeFontSize", "SourceCodeMaxFileSize"]),
        version: "0.0.2",
        fields: &[
            group(res("Peek_Activation_GroupSettings.Header")),
            card("EnableSpaceToActivate", res("Peek_ActivationMethod.Header"), res("Peek_ActivationMethod.Description"), Kind::Flag { default: true, first: false, options: &[res("Peek_ActivationMethod_CustomizedShortcut.Content"), res("Peek_ActivationMethod_SpaceBar.Content")] }),
            only(card("ActivationShortcut", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(Hotkey { win: false, ctrl: true, shift: false, alt: false, key: 0x20 })), "EnableSpaceToActivate", 1, 0),
            group(res("Peek_BehaviorHeader.Header")),
            field("AlwaysOnTop", res("Peek_AlwaysOnTop.Header"), Kind::Switch(false)),
            field("ShowTaskbarIcon", res("Peek_ShowTaskbarIcon.Header"), Kind::Switch(true)),
            field("CloseAfterLosingFocus", res("Peek_CloseAfterLosingFocus.Header"), Kind::Switch(false)),
            card("ConfirmFileDelete", res("Peek_ConfirmFileDelete.Header"), res("Peek_ConfirmFileDelete.Description"), Kind::Switch(true)),
            card("ShowFilePreviewTooltip", res("Peek_ShowFilePreviewTooltip.Header"), res("Peek_ShowFilePreviewTooltip.Description"), Kind::Switch(true)),
            group(res("Peek_Preview_GroupSettings.Header")),
            card("source-code", res("Peek_SourceCode_Header.Header"), res("Peek_SourceCode_Header.Description"), Kind::None),
            sub(field("SourceCodeWrapText", res("Peek_SourceCode_WrapText.Content"), Kind::Check(false))),
            sub(card("SourceCodeTryFormat", res("Peek_SourceCode_TryFormat.Header"), res("Peek_SourceCode_TryFormat.Description"), Kind::Check(false))),
            sub(card("SourceCodeFontSize", res("Peek_SourceCode_FontSize.Header"), res("Peek_SourceCode_FontSize.Description"), Kind::Number { default: 14, min: 6, max: 72 })),
            sub(card("SourceCodeMaxFileSize", res("Peek_SourceCode_MaxFileSize.Header"), res("Peek_SourceCode_MaxFileSize.Description"), Kind::Number { default: 10240, min: 1, max: 102400 })),
        ],
    },
    Page {
        key: "Image Resizer",
        shape: Shape::Wrapped,
        version: "1",
        fields: &[
            group(res("ImageResizer_CustomSizes.Header")),
            field("imageresizer_sizes", res("ImageResizer_Presets.Header"), Kind::Sizes),
            group(res("Encoding.Header")),
            card("imageresizer_fallbackEncoder", res("ImageResizer_FallBackEncoderText.Header"), res("ImageResizer_FallBackEncoderText.Description"), Kind::Words { default: "1b7cfaf4-713f-473c-bbcd-6137425faeaf", options: &[("1b7cfaf4-713f-473c-bbcd-6137425faeaf", res("ImageResizer_FallbackEncoder_PNG.Content")), ("0af1d87e-fcfe-4188-bdeb-a7906471cbe3", res("ImageResizer_FallbackEncoder_BMP.Content")), ("19e4a5aa-5662-4fc5-a0c0-1758028e1057", res("ImageResizer_FallbackEncoder_JPEG.Content")), ("163bcc30-e2e9-4f0b-961d-a3e9fdb788a3", res("ImageResizer_FallbackEncoder_TIFF.Content")), ("57a37caa-367a-4540-916b-f183c5093a4b", res("ImageResizer_FallbackEncoder_WMPhoto.Content")), ("1f8a5601-7d4d-4cbd-9c82-1bc8d4eeb9a5", res("ImageResizer_FallbackEncoder_GIF.Content"))] }),
            field("imageresizer_jpegQualityLevel", res("ImageResizer_Encoding.Header"), Kind::Slider { default: 90., min: 1., max: 100., step: 1. }),
            field("imageresizer_pngInterlaceOption", res("ImageResizer_PNGInterlacing.Header"), Kind::Choice { default: 0, options: &[res("Default.Content"), res("On.Content"), res("Off.Content")] }),
            field("imageresizer_tiffCompressOption", res("ImageResizer_TIFFCompression.Header"), Kind::Choice { default: 0, options: &[res("ImageResizer_ENCODER_TIFF_Default.Content"), res("ImageResizer_ENCODER_TIFF_None.Content"), res("ImageResizer_ENCODER_TIFF_CCITT3.Content"), res("ImageResizer_ENCODER_TIFF_CCITT4.Content"), res("ImageResizer_ENCODER_TIFF_LZW.Content"), res("ImageResizer_ENCODER_TIFF_RLE.Content"), res("ImageResizer_ENCODER_TIFF_Zip.Content")] }),
            group(res("File.Header")),
            card("imageresizer_fileName", res("ImageResizer_FilenameFormatHeader.Header"), res("ImageResizer_FilenameFormatHeader.Description"), Kind::Text),
            field("parameters", res("ImageResizer_FileFormatDescription.Text"), Kind::Legend(&[("%1", res("ImageResizer_Formatting_Filename.Text")), ("%2", res("ImageResizer_Formatting_Sizename.Text")), ("%3", res("ImageResizer_Formatting_SelectedWidth.Text")), ("%4", res("ImageResizer_Formatting_SelectedHeight.Text")), ("%5", res("ImageResizer_Formatting_ActualWidth.Text")), ("%6", res("ImageResizer_Formatting_ActualHeight.Text"))])),
            card("imageresizer_keepDateModified", res("ImageResizer_FileModifiedDate.Header"), res("ImageResizer_FileModifiedDate.Description"), Kind::Flag { default: false, first: true, options: &[res("ImageResizer_UseOriginalDate.Content"), res("ImageResizer_UseResizeDate.Content")] }),
        ],
    },
    Page {
        key: "File Explorer",
        shape: Shape::Wrapped,
        version: "1",
        fields: &[
            group(res("FileExplorerPreview_PreviewPane.Header")),
            card("outlook", res("FileExplorerPreview_PreviewHandlerOutlookIncompatibility.Title"), NONE, Kind::Info(Tone::Warn, None)),
            card("svg-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_SVG.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_SVG.Description"), Kind::Switch(true)),
            sub(with(field("svg-previewer-background-color-mode", res("FileExplorerPreview_Preview_SVG_Color_Mode.Header"), Kind::Choice { default: 0, options: &[res("FileExplorerPreview_Preview_SVG_Color_Mode_Default.Content"), res("FileExplorerPreview_Preview_SVG_Color_Solid_Color.Content"), res("FileExplorerPreview_Preview_SVG_Checkered_Shade.Content")] }), "svg-previewer-toggle-setting", true)),
            sub(with(only(field("svg-previewer-background-solid-color", res("FileExplorerPreview_Preview_SVG_Background_Color.Header"), Kind::Color { default: "#FFFFFF", alpha: false }), "svg-previewer-background-color-mode", 0, 1), "svg-previewer-toggle-setting", true)),
            sub(with(only(field("svg-previewer-background-checkered-shade", res("FileExplorerPreview_Preview_SVG_Checkered_Shade_Mode.Header"), Kind::Choice { default: 0, options: &[res("FileExplorerPreview_Preview_SVG_Checkered_Shade_1.Content"), res("FileExplorerPreview_Preview_SVG_Checkered_Shade_2.Content"), res("FileExplorerPreview_Preview_SVG_Checkered_Shade_3.Content")] }), "svg-previewer-background-color-mode", 0, 2), "svg-previewer-toggle-setting", true)),
            card("monaco-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_Monaco.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_Monaco.Description"), Kind::Switch(true)),
            sub(with(field("monaco-previewer-toggle-setting-word-wrap", res("FileExplorerPreview_ToggleSwitch_Monaco_Wrap_Text.Content"), Kind::Check(true)), "monaco-previewer-toggle-setting", true)),
            sub(with(card("monaco-previewer-toggle-try-format", res("FileExplorerPreview_ToggleSwitch_Monaco_Try_Format.Header"), res("FileExplorerPreview_ToggleSwitch_Monaco_Try_Format.Description"), Kind::Check(false)), "monaco-previewer-toggle-setting", true)),
            sub(with(card("monaco-previewer-max-file-size", res("FileExplorerPreview_Toggle_Monaco_Max_File_Size.Header"), res("FileExplorerPreview_Toggle_Monaco_Max_File_Size.Description"), Kind::Number { default: 50, min: 2, max: 100 }), "monaco-previewer-toggle-setting", true)),
            sub(with(card("monaco-previewer-font-size", res("FileExplorerPreview_Toggle_Monaco_Font_Size.Header"), res("FileExplorerPreview_Toggle_Monaco_Font_Size.Description"), Kind::Number { default: 14, min: 2, max: 100 }), "monaco-previewer-toggle-setting", true)),
            card("md-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_MD.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_MD.Description"), Kind::Switch(true)),
            sub(with(card("md-previewer-local-images-setting", res("FileExplorerPreview_ToggleSwitch_Preview_MD_LocalImages.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_MD_LocalImages.Description"), Kind::Switch(false)), "md-previewer-toggle-setting", true)),
            card("pdf-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_PDF.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_PDF.Description"), Kind::Switch(false)),
            card("gcode-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_GCODE.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_GCODE.Description"), Kind::Switch(true)),
            card("bgcode-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_BGCODE.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_BGCODE.Description"), Kind::Switch(true)),
            card("qoi-previewer-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Preview_QOI.Header"), res("FileExplorerPreview_ToggleSwitch_Preview_QOI.Description"), Kind::Switch(true)),
            group(res("FileExplorerPreview_IconThumbnail_GroupSettings.Header")),
            card("reboot", res("FileExplorerPreview_RebootRequired.Title"), NONE, Kind::Info(Tone::Info, None)),
            card("remote", res("FileExplorerPreview_ThumbnailsMightNotAppearOnRemoteFolders.Title"), NONE, Kind::Info(Tone::Warn, None)),
            card("svg-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_SVG.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_SVG.Description"), Kind::Switch(true)),
            card("pdf-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_PDF.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_PDF.Description"), Kind::Switch(false)),
            card("gcode-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_GCODE.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_GCODE.Description"), Kind::Switch(true)),
            card("bgcode-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_BGCODE.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_BGCODE.Description"), Kind::Switch(true)),
            card("qoi-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_QOI.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_QOI.Description"), Kind::Switch(true)),
            card("stl-thumbnail-toggle-setting", res("FileExplorerPreview_ToggleSwitch_Thumbnail_STL.Header"), res("FileExplorerPreview_ToggleSwitch_Thumbnail_STL.Description"), Kind::Switch(true)),
            sub(with(field("stl-thumbnail-color-setting", res("FileExplorerPreview_Color_Thumbnail_STL.Header"), Kind::Color { default: "#FFC924", alpha: false }), "stl-thumbnail-toggle-setting", true)),
        ],
    },
    Page {
        key: "File Locksmith",
        shape: Shape::Flat("file-locksmith-settings.json"),
        version: "",
        fields: &[
            group(res("FileLocksmith_ShellIntegration.Header")),
            field("showInExtendedContextMenu", res("FileLocksmith_Toggle_ContextMenu.Header"), Kind::Flag { default: false, first: false, options: &[res("FileLocksmith_Toggle_StandardContextMenu.Content"), res("FileLocksmith_Toggle_ExtendedContextMenu.Content")] }),
            card("extended-info", res("ExtendedContextMenuInfo.Title"), NONE, Kind::Info(Tone::Info, None)),
            group(("End task", "Finalizar tarea")),
            card("confirmOnlyForOthers", ("Skip confirmation for processes you own", "No pedir confirmación para tus procesos"), ("File Locksmith still asks if it cannot verify that you own the process. When off, it asks before ending every process.", "File Locksmith pregunta igualmente si no puede comprobar que el proceso es tuyo. Si está desactivado, pregunta antes de finalizar cualquiera."), Kind::Switch(false)),
        ],
    },
    Page {
        key: "NewPlus",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("NewPlus_Templates.Header")),
            field("TemplateLocation", res("NewPlus_Templates_Location.Header"), Kind::Folder(res("NewPlus_Templates_Location_Change.Content"))),
            field("template-help", res("NewPlus_Templates_Location_Learn_More.Content"), Kind::Link(super::catalog::docs!("templates-location"))),
            card("backup-warning", res("NewPlus_TemplatesNotBackupAndRestoreWarning.Title"), NONE, Kind::Info(Tone::Info, None)),
            group(res("NewPlus_Display_Options.Header")),
            field("HideFileExtension", res("NewPlus_Hide_File_Extension_Toggle.Header"), Kind::Switch(true)),
            card("HideStartingDigits", res("NewPlus_Hide_Starting_Digits_Toggle.Header"), res("NewPlus_Hide_Starting_Digits_Description.Text"), Kind::Switch(true)),
            group(res("NewPlus_behavior.Header")),
            field("ReplaceVariables", res("NewPlus_Behaviour_Replace_Variables_Toggle.Header"), Kind::Switch(false)),
            field("variables", NONE, Kind::Legend(&[("$YYYY", res("NewPlus_Year_YYYY_Variable_Description.Text")), ("$MM", res("NewPlus_Month_MM_Variable_Description.Text")), ("$DD", res("NewPlus_Day_DD_Variable_Description.Text")), ("$hh", res("NewPlus_Hour_hh_Variable_Description.Text")), ("$mm", res("NewPlus_Minute_mm_Variable_Description.Text")), ("$ss", res("NewPlus_Second_ss_Variable_Description.Text"))])),
            field("variables-help", res("NewPlus_Behaviour_Replace_Variables_Learn_More.Content"), Kind::Link(super::catalog::docs!("variables"))),
        ],
    },
    Page {
        key: "Hosts",
        shape: Shape::Except(&["AdditionalLinesPosition", "Encoding", "BackupPath", "DeleteBackupsMode", "DeleteBackupsDays", "DeleteBackupsCount"]),
        version: "1.0",
        fields: &[
            group(res("Hosts_Activation_GroupSettings.Header")),
            card("open", res("Hosts_LaunchButtonControl.Header"), res("Hosts_LaunchButtonControl.Description"), Kind::Open(Window::Editor(Editor::Hosts), NONE)),
            card("LaunchAdministrator", res("Hosts_Toggle_LaunchAdministrator.Header"), res("Hosts_Toggle_LaunchAdministrator.Description"), Kind::Switch(true)),
            field("ShowStartupWarning", res("Hosts_Toggle_ShowStartupWarning.Header"), Kind::Switch(true)),
            group(res("Hosts_Behavior_GroupSettings.Header")),
            card("AdditionalLinesPosition", res("Hosts_AdditionalLinesPosition.Header"), res("Hosts_AdditionalLinesPosition.Description"), Kind::Choice { default: 0, options: &[res("Hosts_AdditionalLinesPosition_Top.Content"), res("Hosts_AdditionalLinesPosition_Bottom.Content")] }),
            card("LoopbackDuplicates", res("Hosts_Toggle_LoopbackDuplicates.Header"), res("Hosts_Toggle_LoopbackDuplicates.Description"), Kind::Switch(false)),
            card("NoLeadingSpaces", res("Hosts_NoLeadingSpaces.Header"), res("Hosts_NoLeadingSpaces.Description"), Kind::Switch(false)),
            card("Encoding", res("Hosts_Encoding.Header"), res("Hosts_Encoding.Description"), Kind::Choice { default: 0, options: &[res("Hosts_Encoding_Utf8.Content"), res("Hosts_Encoding_Utf8Bom.Content")] }),
            group(res("Hosts_Backup_GroupSettings.Header")),
            open(card("BackupHosts", res("Hosts_Backup.Header"), res("Hosts_Backup.Description"), Kind::Switch(true))),
            sub(with(field("BackupPath", res("Hosts_Backup_Location.Header"), Kind::Folder(res("Hosts_ButtonSelectLocation.Text"))), "BackupHosts", true)),
            sub(with(field("DeleteBackupsMode", res("Hosts_Delete_Backup.Header"), Kind::Choice { default: 2, options: &[res("Hosts_DeleteBackupMode_Never.Content"), res("Hosts_DeleteBackupMode_CountBased.Content"), res("Hosts_DeleteBackupMode_AgeAndCountBased.Content")] }), "BackupHosts", true)),
            sub(with(only(card("DeleteBackupsCount", res("Hosts_Backup_CountInput_Header"), res("Hosts_Backup_CountInput_Description"), Kind::Number { default: 5, min: 0, max: 10000 }), "DeleteBackupsMode", 2, 1), "BackupHosts", true)),
            sub(with(only(card("DeleteBackupsDays", res("Hosts_Backup_DaysInput.Header"), res("Hosts_Backup_DaysInput.Description"), Kind::Number { default: 15, min: 1, max: 10000 }), "DeleteBackupsMode", 2, 2), "BackupHosts", true)),
            sub(with(only(card("DeleteBackupsCount#age", res("Hosts_Backup_CountInput_Header"), res("Hosts_Backup_CountInput_Age_Description"), Kind::Number { default: 5, min: 0, max: 10000 }), "DeleteBackupsMode", 2, 2), "BackupHosts", true)),
        ],
    },

    Page {
        key: "EnvironmentVariables",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("EnvironmentVariables_Activation_GroupSettings.Header")),
            card("open", res("EnvironmentVariables_LaunchButtonControl.Header"), res("EnvironmentVariables_LaunchButtonControl.Description"), Kind::Open(Window::Editor(Editor::Environment), NONE)),
            card("LaunchAdministrator", res("EnvironmentVariables_Toggle_LaunchAdministrator.Header"), res("EnvironmentVariables_Toggle_LaunchAdministrator.Description"), Kind::Switch(true)),
        ],
    },
    Page {
        key: "RegistryPreview",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("RegistryPreview_Launch_GroupSettings.Header")),
            field("open", res("RegistryPreview_LaunchButtonControl.Header"), Kind::Open(Window::Editor(Editor::Registry), NONE)),
        ],
    },
    Page {
        key: "CmdNotFound",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("open", res("CmdNotFound_Enable.Header"), res("CmdNotFound_Enable.Description"), Kind::Open(Window::Editor(Editor::CommandNotFound), NONE)),
        ],
    },
    Page {
        key: "Workspaces",
        shape: Shape::AllWrapped,
        version: "0.0.1",
        fields: &[
            group(res("Workspaces_Activation_GroupSettings.Header")),
            card("hotkey", res("Workspaces_ActivationShortcut.Header"), res("Workspaces_ActivationShortcut.Description"), Kind::Keys(win(true, false, false, 0xC0))),
            card("open", res("Workspaces_LaunchEditorButtonControl.Header"), res("Workspaces_LaunchEditorButtonControl.Description"), Kind::Open(Window::Editor(Editor::Workspaces), NONE)),
        ],
    },
    Page {
        key: "ZoomIt",
        shape: Shape::Registry,
        version: "1.0",
        fields: &[
            group(res("ZoomIt_BehaviorGroup.Header")),
            field("ShowTrayIcon", res("ZoomIt_Toggle_ShowTrayIcon.Header"), Kind::Switch(true)),
            group(res("ZoomIt_ZoomGroup.Header")),
            open(field("ToggleKey", res("ZoomIt_Zoom_Shortcut.Header"), Kind::Keys(ctrl(b'1')))),
            sub(field("AnimnateZoom", res("ZoomIt_Toggle_AnimateZoom.Content"), Kind::Check(true))),
            sub(field("SmoothImage", res("ZoomIt_Toggle_SmoothZoomedImage.Content"), Kind::Check(true))),
            sub(field("ZoominSliderLevel", res("ZoomIt_Slider_InitialMagnification.Header"), Kind::Slider { default: 3., min: 0., max: 5., step: 1. })),
            sub(field("zoom-faq", res("ZoomIt_ZoomFAQ.Text"), Kind::Faq(None))),
            group(res("ZoomIt_LiveZoomGroup.Header")),
            open(field("LiveZoomToggleKey", res("ZoomIt_LiveZoom_Shortcut.Header"), Kind::Keys(ctrl(b'4')))),
            sub(field("live-faq", res("ZoomIt_LiveZoom_Shortcut_Draw"), Kind::Faq(Some(("LiveZoomToggleKey", ctrl(b'4')))))),
            group(res("ZoomIt_DrawGroup.Header")),
            open(field("DrawToggleKey", res("ZoomIt_Draw_Shortcut.Header"), Kind::Keys(ctrl(b'2')))),
            sub(field("draw-faq", res("ZoomIt_DrawFAQ.Text"), Kind::Faq(None))),
            group(res("ZoomIt_TypeGroup.Header")),
            open(field("Font", res("ZoomIt_Type_TextFont.Header"), Kind::Font(res("ZoomIt_Type_Font_Button.Content")))),
            sub(field("type-faq", res("ZoomIt_TypeFAQ.Text"), Kind::Faq(None))),
            group(res("ZoomIt_DemoTypeGroup.Header")),
            open(field("DemoTypeToggleKey", res("ZoomIt_DemoType_Shortcut.Header"), Kind::Keys(ctrl(b'7')))),
            sub(field("DemoTypeFile", res("ZoomIt_DemoType_File.Header"), Kind::File(res("ZoomIt_DemoType_File_BrowseButton.Content")))),
            sub(field("DemoTypeUserDrivenMode", res("ZoomIt_DemoType_Toggle_UserDrivenMode.Content"), Kind::Check(false))),
            sub(card("DemoTypeSpeedSlider", res("ZoomIt_DemoType_SpeedSlider.Header"), res("ZoomIt_DemoType_SpeedSlider_Thumbnail_Explanation"), Kind::Slider { default: 55., min: 10., max: 100., step: 1. })),
            sub(field("demotype-faq", res("ZoomIt_DemoTypeFAQ"), Kind::Faq(Some(("DemoTypeToggleKey", ctrl(b'7')))))),
            group(res("ZoomIt_BreakGroup.Header")),
            open(field("BreakTimerKey", res("ZoomIt_Break_Shortcut.Header"), Kind::Keys(ctrl(b'3')))),
            sub(field("BreakTimeout", res("ZoomIt_Break_Timeout.Header"), Kind::Number { default: 10, min: 1, max: 99 })),
            sub(field("ShowExpiredTime", res("ZoomIt_Break_ShowExpiredTime.Content"), Kind::Check(true))),
            sub(field("BreakPlaySoundFile", res("ZoomIt_Break_PlaySoundsFile.Content"), Kind::Check(false))),
            sub(only(field("BreakSoundFile", res("ZoomIt_Break_SoundFile.Header"), Kind::File(res("ZoomIt_Break_SoundFile_BrowseButton.Content"))), "BreakPlaySoundFile", 0, 1)),
            sub(field("BreakOpacity", res("ZoomIt_Break_TimerOpacity.Header"), Kind::Slider { default: 100., min: 1., max: 100., step: 1. })),
            sub(field("BreakTimerPosition", res("ZoomIt_Break_TimerPosition.Header"), Kind::Choice { default: 4, options: &[res("ZoomIt_Break_TimerPosition_TopLeftCorner.Content"), res("ZoomIt_Break_TimerPosition_TopCenter.Content"), res("ZoomIt_Break_TimerPosition_TopRightCorner.Content"), res("ZoomIt_Break_TimerPosition_Left.Content"), res("ZoomIt_Break_TimerPosition_Center.Content"), res("ZoomIt_Break_TimerPosition_Right.Content"), res("ZoomIt_Break_TimerPosition_BottomLeftCorner.Content"), res("ZoomIt_Break_TimerPosition_BottomCenter.Content"), res("ZoomIt_Break_TimerPosition_BottomRightCorner.Content")] })),
            sub(field("background", res("ZoomIt_Break_ShowBackgroundBitmap.Header"), Kind::Background(&[res("ZoomIt_Break_BackgroundImage_None.Content"), res("ZoomIt_Break_ShowFadedDesktop.Content"), res("ZoomIt_Break_ShowImageFile.Content")]))),
            sub(only(field("BreakBackgroundFile", res("ZoomIt_Break_BackgroundFile.Header"), Kind::File(res("ZoomIt_Break_BackgroundFile_BrowseButton.Content"))), "BreakShowBackgroundFile", 0, 1)),
            sub(only(field("BreakBackgroundStretch", res("ZoomIt_Break_BackgroundStretch.Content"), Kind::Check(false)), "BreakShowBackgroundFile", 0, 1)),
            sub(field("BreakLockWorkstation", res("ZoomIt_Break_LockWorkstation.Content"), Kind::Check(false))),
            sub(field("break-faq", res("ZoomIt_BreakFAQ.Text"), Kind::Faq(None))),
            group(res("ZoomIt_RecordGroup.Header")),
            open(field("RecordToggleKey", res("ZoomIt_Record_Shortcut.Header"), Kind::Keys(ctrl(b'5')))),
            sub(only_word(field("RecordScalingMP4", res("ZoomIt_Record_Scaling.Header"), Kind::Slider { default: 100., min: 10., max: 100., step: 10. }), "RecordFormat", MP4, MP4)),
            sub(only_word(field("RecordScalingGIF", res("ZoomIt_Record_Scaling.Header"), Kind::Slider { default: 50., min: 10., max: 100., step: 10. }), "RecordFormat", MP4, GIF)),
            sub(field("RecordAspectRatio", res("ZoomIt_Record_AspectRatio.Content"), Kind::Check(false))),
            sub(field("RecordFormat", res("ZoomIt_Record_Format.Header"), Kind::Words { default: MP4, options: &[(GIF, (GIF, GIF)), (MP4, (MP4, MP4))] })),
            sub(field("CaptureSystemAudio", res("ZoomIt_Record_CaptureSystemAudio.Content"), Kind::Check(true))),
            sub(field("CaptureAudio", res("ZoomIt_Record_CaptureAudio.Content"), Kind::Check(false))),
            sub(only(field("MicMonoMix", res("ZoomIt_Record_MicMonoMix.Content"), Kind::Check(false)), "CaptureAudio", 0, 1)),
            sub(only(field("MicrophoneDeviceId", res("ZoomIt_Record_Microphone.Header"), Kind::Microphone), "CaptureAudio", 0, 1)),
            group(res("ZoomIt_MirrorGroup.Header")),
            card("MirrorToggleKey", res("ZoomIt_Mirror_Shortcut.Header"), res("ZoomIt_MirrorGroup.Description"), Kind::Keys(ctrl(b'9'))),
            group(res("ZoomIt_SnipGroup.Header")),
            field("SnipToggleKey", res("ZoomIt_Snip_Shortcut.Header"), Kind::Keys(ctrl(b'6'))),
            field("SnipSaveToggleKey", res("ZoomIt_SnipSave_Shortcut.Header"), Kind::Keys(Hotkey { win: false, ctrl: true, shift: true, alt: false, key: b'6' })),
            card("SnipCopyToClipboard", res("ZoomIt_SnipCopyToClipboard.Header"), res("ZoomIt_SnipCopyToClipboard.Description"), Kind::Switch(false)),
            card("SnipOcrToggleKey", res("ZoomIt_SnipOcr_Shortcut.Header"), res("ZoomIt_SnipOcr_Shortcut.Description"), Kind::Keys(Hotkey { win: false, ctrl: true, shift: false, alt: true, key: b'6' })),
            card("SnipPanoramaToggleKey", res("ZoomIt_Panorama_Shortcut.Header"), res("ZoomIt_Panorama_Shortcut.Description"), Kind::Keys(ctrl(b'8'))),
            field("SnipPanoramaSaveToggleKey", res("ZoomIt_PanoramaSave_Shortcut.Header"), Kind::Keys(Hotkey { win: false, ctrl: true, shift: true, alt: false, key: b'8' })),
        ],
    },
    Page {
        key: "HotCorners",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(("Corners", "Esquinas")),
            field("top_left", ("Top left", "Arriba a la izquierda"), Kind::Choice { default: 0, options: CORNER_ACTIONS }),
            field("top_right", ("Top right", "Arriba a la derecha"), Kind::Choice { default: 0, options: CORNER_ACTIONS }),
            field("bottom_left", ("Bottom left", "Abajo a la izquierda"), Kind::Choice { default: 0, options: CORNER_ACTIONS }),
            field("bottom_right", ("Bottom right", "Abajo a la derecha"), Kind::Choice { default: 0, options: CORNER_ACTIONS }),
            group(("Behavior", "Comportamiento")),
            card("delay_ms", ("Delay (ms)", "Espera (ms)"), ("How long the pointer rests in the corner before anything happens", "Cuánto tiempo está el puntero en la esquina antes de que ocurra algo"), Kind::Number { default: 300, min: 0, max: 5000 }),
            card("skip_full_screen", ("Do nothing while an app fills the screen", "No hacer nada mientras una aplicación ocupa toda la pantalla"), ("Games, films and presentations", "Juegos, películas y presentaciones"), Kind::Switch(true)),
        ],
    },
    Page {
        key: "MicMute",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            card("activation_shortcut", ("Mute or unmute", "Silenciar o activar"), ("Works in every app, without opening it", "Funciona en todas las aplicaciones, sin abrirlas"), Kind::Keys(win(false, true, false, b'A'))),
            group(("Sign on the screen", "Aviso en pantalla")),
            card("sign", ("Show it", "Mostrarlo"), ("A small icon says that the microphone is off", "Un icono pequeño dice que el micrófono está apagado"), Kind::Choice { default: 0, options: &[("While it is muted", "Mientras está silenciado"), ("Only for a moment", "Solo un momento"), ("Never", "Nunca")] }),
            any(field("position", ("Position", "Posición"), Kind::Choice { default: 1, options: PLACES }), "sign", 0, 0b11),
        ],
    },
    // Its devices are listed below by `special.rs`.
    Page {
        key: "AudioSwitch",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            card("playback_shortcut", ("Next playback device", "Siguiente dispositivo de salida"), ("Speakers, headphones, a monitor…", "Altavoces, auriculares, un monitor…"), Kind::Keys(Hotkey { win: false, ctrl: true, shift: false, alt: true, key: 0x7A })),
            card("recording_shortcut", ("Next microphone", "Siguiente micrófono"), ("", ""), Kind::Keys(Hotkey { win: false, ctrl: true, shift: false, alt: true, key: 0x76 })),
            card("calls", ("Change it for calls too", "Cambiarlo también para las llamadas"), ("Windows keeps the device of calls apart", "Windows guarda aparte el dispositivo de las llamadas"), Kind::Switch(true)),
            group(("Sign on the screen", "Aviso en pantalla")),
            card("sign", ("Show the name of the new device", "Mostrar el nombre del nuevo dispositivo"), ("", ""), Kind::Switch(true)),
            with(field("position", ("Position", "Posición"), Kind::Choice { default: 1, options: PLACES }), "sign", true),
        ],
    },
    Page {
        key: "ReopenWindow",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            card("memory", ("The list is only kept in memory.", "La lista solo está en la memoria."), ("It is forgotten when you turn this off or ToysRust closes. Nothing is saved or sent.", "Se olvida al desactivar esto o al cerrar ToysRust. No se guarda ni se envía nada."), Kind::Info(Tone::Info, None)),
            group(res("Shortcut.Header")),
            card("reopen_shortcut", ("Reopen the window closed last", "Reabrir la última ventana cerrada"), ("Press it again for the one before", "Vuelve a pulsarlo para la anterior"), Kind::Keys(win(true, true, false, b'Z'))),
            field("reopen_action", ("When you press it", "Al pulsarlo"), Kind::Choice { default: 0, options: &[("Reopen the window at once", "Reabrir la ventana directamente"), ("Show the list to choose", "Mostrar la lista para elegir")] }),
            card("list_shortcut", ("Show the closed windows", "Mostrar las ventanas cerradas"), ("Choose one with the keyboard or the mouse", "Elige una con el teclado o el ratón"), Kind::Keys(win(true, true, false, b'H'))),
            group(("Behavior", "Comportamiento")),
            card("remember", ("Windows remembered", "Ventanas que se recuerdan"), ("", ""), Kind::Number { default: 10, min: 1, max: 50 }),
            card("folders", ("File Explorer windows", "Ventanas del Explorador de archivos"), ("They open in the same folder", "Se abren en la misma carpeta"), Kind::Switch(true)),
            card("programs", ("Programs", "Programas"), ("With the documents they were opened with. Other options are not repeated.", "Con los documentos con los que se abrieron. Las demás opciones no se repiten."), Kind::Switch(true)),
            card("restore_place", ("Put the window back in its place", "Devolver la ventana a su sitio"), ("Same screen, size and maximized state", "Misma pantalla, mismo tamaño y maximizada si lo estaba"), Kind::Switch(true)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", ("Programs not to remember", "Programas que no se recuerdan"), ("One per line", "Uno por línea"), Kind::None)),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "DropShelf",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            card("activation_shortcut", ("Show or hide the shelf", "Mostrar u ocultar la bandeja"), ("What is on it is kept until ToysRust closes", "Lo que hay en ella se conserva hasta que ToysRust se cierra"), Kind::Keys(win(false, true, false, b'B'))),
            group(("Shaking the mouse", "Agitar el ratón")),
            open(field("shake", ("Show the shelf by shaking the mouse while dragging", "Mostrar la bandeja agitando el ratón al arrastrar"), Kind::Switch(true))),
            sub(with(field("sensitivity", ("Sensitivity", "Sensibilidad"), Kind::Choice { default: 1, options: &[("Low", "Baja"), ("Normal", "Normal"), ("High", "Alta")] }), "shake", true)),
            group(("Behavior", "Comportamiento")),
            card("keep", ("Keep the items after dragging them out", "Conservar los elementos después de sacarlos"), ("", ""), Kind::Switch(false)),
            card("close_empty", ("Close the shelf when it is empty", "Cerrar la bandeja cuando esté vacía"), ("Also one that a shake showed and got nothing", "También la que apareció al agitar y no recibió nada"), Kind::Switch(true)),
            card("elevated", ("Programs run as administrator.", "Programas ejecutados como administrador."), ("Windows does not let you drag between them and the shelf", "Windows no deja arrastrar entre ellos y la bandeja"), Kind::Info(Tone::Info, None)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("FancyZones_ExcludeApps.Header"), ("The shelf does not appear while one of these apps is in front", "La bandeja no aparece mientras una de estas aplicaciones está delante"), Kind::None)),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "ActiveWindow",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            card("activation_shortcut", ("Turn on or off", "Activar o desactivar"), ("Until ToysRust starts again", "Hasta que ToysRust se vuelva a iniciar"), Kind::Keys(win(true, true, false, b'F'))),
            group(("Appearance", "Aspecto")),
            open(field("border", ("Border around the active window", "Borde alrededor de la ventana activa"), Kind::Switch(true))),
            sub(with(field("thickness", ("Thickness (px)", "Grosor (px)"), Kind::Slider { default: 3., min: 1., max: 20., step: 1. }), "border", true)),
            sub(with(field("accent_color", ("Use the accent color of Windows", "Usar el color de énfasis de Windows"), Kind::Check(true)), "border", true)),
            sub(only(field("border_color", ("Color", "Color"), Kind::Color { default: "#0078D4", alpha: false }), "accent_color", 1, 0)),
            sub(with(field("round_corners", ("Round corners", "Esquinas redondeadas"), Kind::Check(true)), "border", true)),
            open(field("dim", ("Darken the rest of the screen", "Oscurecer el resto de la pantalla"), Kind::Switch(false))),
            sub(with(field("dim_level", ("How dark (%)", "Cuánto (%)"), Kind::Slider { default: 40., min: 5., max: 95., step: 5. }), "dim", false)),
            group(res("ExcludedApps.Header")),
            open(card("excluded", res("FancyZones_ExcludeApps.Header"), ("Windows of these apps get no border and darken nothing", "Las ventanas de estas aplicaciones no llevan borde ni oscurecen nada"), Kind::None)),
            apps("excluded_apps"),
        ],
    },
    Page {
        key: "KeysOnScreen",
        shape: Shape::Wrapped,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            open(card("activation_shortcut", ("Start or stop showing the keys", "Empezar o dejar de mostrar las teclas"), ("They are only shown after you turn it on", "Solo se muestran después de activarlo"), Kind::Keys(win(false, true, false, b'K')))),
            sub(field("auto_activate", res("MouseUtils_AutoActivate.Content"), Kind::Check(false))),
            group(("What is shown", "Qué se muestra")),
            card("letters", ("Letters too, not only shortcuts", "También las letras, no solo los atajos"), ("Everything you type is seen, passwords included", "Se ve todo lo que escribes, también las contraseñas"), Kind::Switch(false)),
            group(("Appearance", "Aspecto")),
            field("size", ("Text size", "Tamaño del texto"), Kind::Slider { default: 28., min: 12., max: 96., step: 2. }),
            field("position", ("Position", "Posición"), Kind::Choice { default: 4, options: PLACES }),
            field("duration_ms", ("Seconds on the screen", "Segundos en pantalla"), Kind::Seconds { default: 2, min: 1, max: 20 }),
        ],
    },
    // Its plugins are listed below by `run_plugins.rs`. PowerToys' options that would do nothing
    // here (keyboard hook, input smoothing, pinyin, thumbnails) are left out.
    Page {
        key: "PowerToys Run",
        shape: Shape::Bare,
        version: "1.0",
        fields: &[
            group(res("Shortcut.Header")),
            open(card("open_powerlauncher", res("Activation_Shortcut.Header"), res("Activation_Shortcut.Description"), Kind::Keys(Hotkey { win: false, ctrl: false, shift: false, alt: true, key: 0x20 }))),
            sub(field("ignore_hotkeys_in_fullscreen", res("PowerLauncher_IgnoreHotkeysInFullScreen.Content"), Kind::Check(false))),
            sub(field("override_win_r_key", res("PowerLauncher_OverrideWinRKey.Content"), Kind::Check(false))),
            group(res("PowerLauncher_SearchResults.Header")),
            open(card("search_query_results_with_delay", res("PowerLauncher_SearchQueryResultsWithDelay.Header"), res("PowerLauncher_SearchQueryResultsWithDelay.Description"), Kind::Switch(true))),
            sub(with(card("search_input_delay_fast", res("PowerLauncher_FastSearchInputDelayMs.Header"), res("PowerLauncher_FastSearchInputDelayMs.Description"), Kind::Number { default: 50, min: 0, max: 500 }), "search_query_results_with_delay", true)),
            sub(with(card("search_input_delay", res("PowerLauncher_SlowSearchInputDelayMs.Header"), res("PowerLauncher_SlowSearchInputDelayMs.Description"), Kind::Number { default: 150, min: 0, max: 1000 }), "search_query_results_with_delay", true)),
            open(field("maximum_number_of_results", res("PowerLauncher_MaximumNumberOfResults.Header"), Kind::Number { default: 4, min: 1, max: 20 })),
            sub(field("clear_input_on_launch", res("PowerLauncher_ClearInputOnLaunch.Content"), Kind::Check(false))),
            open(card("search_query_tuning_enabled", res("PowerLauncher_SearchQueryTuningEnabled.Header"), res("PowerLauncher_SearchQueryTuningEnabled.Description"), Kind::Switch(false))),
            sub(with(card("search_clicked_item_weight", res("PowerLauncher_SearchClickedItemWeight.Header"), res("PowerLauncher_SearchClickedItemWeight.Description"), Kind::Number { default: 5, min: 0, max: 1000 }), "search_query_tuning_enabled", false)),
            card("tab_selects_context_buttons", res("PowerLauncher_TabSelectsContextButtons.Header"), res("PowerLauncher_TabSelectsContextButtons.Description"), Kind::Switch(true)),
            card("use_pinyin", res("PowerLauncher_UsePinyin.Header"), res("PowerLauncher_UsePinyin.Description"), Kind::Switch(false)),
            card("generate_thumbnails_from_files", res("PowerLauncher_GenerateThumbnailsFromFiles.Header"), res("PowerLauncher_GenerateThumbnailsFromFiles.Description"), Kind::Switch(true)),
            group(res("Run_PositionAppearance_GroupSettings.Header")),
            card("startupPosition", res("Run_PositionHeader.Header"), res("Run_PositionHeader.Description"), Kind::Choice { default: 0, options: &[res("Run_Radio_Position_Cursor.Content"), res("Run_Radio_Position_Primary_Monitor.Content"), res("Run_Radio_Position_Focus.Content")] }),
            field("theme", res("ColorModeHeader.Header"), Kind::Numbers { default: 0, options: &[(2, res("Radio_Theme_Dark.Content")), (1, res("Radio_Theme_Light.Content")), (0, res("Radio_Theme_Default.Content"))] }),
            card("show_plugins_overview", res("PowerLauncher_ShowPluginKeywords.Header"), res("PowerLauncher_ShowPluginKeywords.Description"), Kind::Choice { default: 0, options: &[res("ShowPluginsOverview_All.Content"), res("ShowPluginsOverview_NonGlobal.Content"), res("ShowPluginsOverview_None.Content")] }),
            card("title_fontsize", res("PowerLauncher_TitleFontSize.Header"), res("PowerLauncher_TitleFontSize.Description"), Kind::Slider { default: 16., min: 12., max: 24., step: 1. }),
        ],
    },
];
