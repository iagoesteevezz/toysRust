//! UI Automation: lets screen readers and other assistive programs see and use the controls. Each node
//! of the last pass is one element; all of them hang directly from the window.
#![allow(non_upper_case_globals)]
use super::{gfx::import, *};
use std::cell::{Cell, RefCell};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::SAFEARRAY, Ole::*, Variant::*},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    },
    core::{implement, *},
};

/// Copy of what the window shows. It is only kept up to date once somebody asks.
struct Snapshot {
    hwnd: HWND,
    scale: f32,
    focus: Id,
    nodes: Vec<Node>,
}

thread_local! {
    static SNAPSHOT: RefCell<Snapshot> = const { RefCell::new(Snapshot { hwnd: HWND(std::ptr::null_mut()), scale: 1., focus: 0, nodes: vec![] }) };
    static IN_USE: Cell<bool> = const { Cell::new(false) };
    static ACTIONS: RefCell<Vec<Ev>> = const { RefCell::new(vec![]) };
}

const ROOT: Id = 0;

/// Requests from assistive programs, to run like any other input.
pub(super) fn take_actions() -> Vec<Ev> {
    ACTIONS.take()
}

fn act(ev: Ev) -> Result<()> {
    ACTIONS.with_borrow_mut(|a| a.push(ev));
    let hwnd = SNAPSHOT.with_borrow(|s| s.hwnd);
    unsafe { PostMessageW(Some(hwnd), window::WM_ACTIONS, WPARAM(0), LPARAM(0)) }
}

fn visible(role: &Role) -> bool {
    !matches!(role, Role::Barrier | Role::Handle)
}

/// Takes note of what is on screen and tells about changes.
pub(super) fn update(hwnd: HWND, ui: &Ui) {
    if !IN_USE.get() {
        return;
    }
    let old = SNAPSHOT.with_borrow_mut(|s| {
        // A dialog hides the rest.
        let layer = ui.nodes.iter().map(|n| n.layer).max().unwrap_or(0);
        let nodes = ui.nodes.iter().filter(|n| n.layer == layer && visible(&n.role)).cloned().map(|n| Node { rect: if ui.rtl { n.rect.mirror(ui.size.0) } else { n.rect }, ..n }).collect();
        std::mem::replace(s, Snapshot { hwnd, scale: ui.scale, focus: ui.focus, nodes })
    });
    type Raise = unsafe extern "system" fn(*mut std::ffi::c_void, UIA_EVENT_ID) -> HRESULT;
    let raise = |id: Id, event: UIA_EVENT_ID| {
        if let Ok(f) = import::<Raise>(w!("uiautomationcore.dll"), s!("UiaRaiseAutomationEvent")) {
            let p: IRawElementProviderSimple = Provider { id }.into();
            let _ = unsafe { f(p.as_raw(), event) };
        }
    };
    let (changed, focused, state) = SNAPSHOT.with_borrow(|s| {
        let same = old.nodes.len() == s.nodes.len() && old.nodes.iter().zip(&s.nodes).all(|(a, b)| a.id == b.id);
        let role = |nodes: &[Node]| nodes.iter().find(|n| n.id == s.focus).map(|n| n.role.clone());
        (!same, s.focus != old.focus, role(&s.nodes) != role(&old.nodes))
    });
    if changed {
        raise(ROOT, UIA_LayoutInvalidatedEventId);
    }
    // Messages that just appeared are read out, but not everything on screen when a reader connects.
    if !old.nodes.is_empty() {
        let new: Vec<String> = SNAPSHOT.with_borrow(|s| s.nodes.iter().filter(|n| n.role == Role::Alert && !old.nodes.iter().any(|o| o.id == n.id)).map(|n| n.name.clone()).collect());
        type Notify = unsafe extern "system" fn(*mut std::ffi::c_void, NotificationKind, NotificationProcessing, *mut std::ffi::c_void, *mut std::ffi::c_void) -> HRESULT;
        if let (false, Ok(f)) = (new.is_empty(), import::<Notify>(w!("uiautomationcore.dll"), s!("UiaRaiseNotificationEvent"))) {
            let p: IRawElementProviderSimple = Provider { id: ROOT }.into();
            for text in new {
                let (text, activity) = (BSTR::from(text), BSTR::from("ToysRust"));
                let _ = unsafe { f(p.as_raw(), NotificationKind_ActionCompleted, NotificationProcessing_ImportantMostRecent, text.as_ptr() as *mut _, activity.as_ptr() as *mut _) };
            }
        }
    }
    if focused {
        raise(ui.focus, UIA_AutomationFocusChangedEventId);
    } else if state && ui.focus != 0 {
        raise_state(ui.focus);
    }
}

/// Has screen readers say something about a window that is not one of ours, drawn by hand.
pub fn say(hwnd: HWND, text: &str) {
    type Host = unsafe extern "system" fn(HWND, *mut *mut std::ffi::c_void) -> HRESULT;
    type Notify = unsafe extern "system" fn(*mut std::ffi::c_void, NotificationKind, NotificationProcessing, *mut std::ffi::c_void, *mut std::ffi::c_void) -> HRESULT;
    let dll = w!("uiautomationcore.dll");
    let (Ok(host), Ok(notify)) = (import::<Host>(dll, s!("UiaHostProviderFromHwnd")), import::<Notify>(dll, s!("UiaRaiseNotificationEvent"))) else { return };
    let mut raw = std::ptr::null_mut();
    if unsafe { host(hwnd, &mut raw) }.is_err() || raw.is_null() {
        return;
    }
    let provider = unsafe { IRawElementProviderSimple::from_raw(raw) };
    let (text, activity) = (BSTR::from(text), BSTR::from("ToysRust"));
    let _ = unsafe { notify(provider.as_raw(), NotificationKind_ActionCompleted, NotificationProcessing_ImportantMostRecent, text.as_ptr() as *mut _, activity.as_ptr() as *mut _) };
}

fn raise_state(id: Id) {
    type Raise = unsafe extern "system" fn(*mut std::ffi::c_void, UIA_PROPERTY_ID, VARIANT, VARIANT) -> HRESULT;
    let Some(n) = node(id) else { return };
    let (property, value) = match &n.role {
        Role::Toggle(on) => (UIA_ToggleToggleStatePropertyId, VARIANT::from(*on as i32)),
        Role::Slider { value, .. } => (UIA_RangeValueValuePropertyId, VARIANT::from(*value)),
        Role::Combo { value, .. } | Role::Edit(value) => (UIA_ValueValuePropertyId, VARIANT::from(value.as_str())),
        Role::Expander(open) => (UIA_ExpandCollapseExpandCollapseStatePropertyId, VARIANT::from(*open as i32)),
        _ => return,
    };
    if let Ok(f) = import::<Raise>(w!("uiautomationcore.dll"), s!("UiaRaiseAutomationPropertyChangedEvent")) {
        let p: IRawElementProviderSimple = Provider { id }.into();
        let _ = unsafe { f(p.as_raw(), property, VARIANT::default(), value) };
    }
}

/// Answer to WM_GETOBJECT, if it asks for this kind of object.
pub(super) fn answer(hwnd: HWND, wp: WPARAM, lp: LPARAM, ui: Option<&Ui>) -> Option<LRESULT> {
    type Return = unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut std::ffi::c_void) -> LRESULT;
    if lp.0 as i32 != UiaRootObjectId {
        return None;
    }
    let f = import::<Return>(w!("uiautomationcore.dll"), s!("UiaReturnRawElementProvider")).ok()?;
    if !IN_USE.replace(true)
        && let Some(ui) = ui
    {
        update(hwnd, ui);
    }
    let root: IRawElementProviderSimple = Provider { id: ROOT }.into();
    Some(unsafe { f(hwnd, wp, lp, root.as_raw()) })
}

fn node(id: Id) -> Option<Node> {
    SNAPSHOT.with_borrow(|s| s.nodes.iter().find(|n| n.id == id).cloned())
}

#[implement(
    IRawElementProviderSimple,
    IRawElementProviderFragment,
    IRawElementProviderFragmentRoot,
    IInvokeProvider,
    IToggleProvider,
    IValueProvider,
    IRangeValueProvider,
    ISelectionItemProvider,
    IExpandCollapseProvider
)]
struct Provider {
    id: Id,
}

impl Provider {
    fn node(&self) -> Result<Node> {
        node(self.id).ok_or_else(|| Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)))
    }
    /// Range of the control, for sliders.
    fn range(&self) -> Result<(f64, f64, f64, f64)> {
        match self.node()?.role {
            Role::Slider { value, min, max, step } => Ok((value, min, max, step)),
            _ => Err(E_NOTIMPL.into()),
        }
    }
}

impl IRawElementProviderSimple_Impl for Provider_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider | ProviderOptions_UseComThreading)
    }
    fn GetPatternProvider(&self, pattern: UIA_PATTERN_ID) -> Result<IUnknown> {
        if self.id == ROOT {
            return Err(Error::empty());
        }
        let fits = match self.node()?.role {
            Role::Button | Role::Link => pattern == UIA_InvokePatternId,
            Role::Nav(_) => pattern == UIA_InvokePatternId || pattern == UIA_SelectionItemPatternId,
            Role::Toggle(_) => pattern == UIA_TogglePatternId,
            Role::Choice(_) | Role::ListItem(_) => pattern == UIA_SelectionItemPatternId,
            Role::Combo { .. } => pattern == UIA_ExpandCollapsePatternId || pattern == UIA_ValuePatternId,
            Role::Expander(_) => pattern == UIA_ExpandCollapsePatternId,
            Role::Edit(_) => pattern == UIA_ValuePatternId,
            Role::Slider { .. } => pattern == UIA_RangeValuePatternId,
            _ => false,
        };
        if fits { Ok(self.to_interface()) } else { Err(Error::empty()) }
    }
    fn GetPropertyValue(&self, property: UIA_PROPERTY_ID) -> Result<VARIANT> {
        if self.id == ROOT {
            return Ok(VARIANT::default());
        }
        let n = self.node()?;
        Ok(match property {
            UIA_NamePropertyId => n.name.as_str().into(),
            UIA_HelpTextPropertyId | UIA_FullDescriptionPropertyId => n.help.as_str().into(),
            UIA_AutomationIdPropertyId => format!("{:x}", n.id).as_str().into(),
            UIA_ClassNamePropertyId => format!("{:?}", n.role).split(['(', ' ']).next().unwrap_or("").into(),
            UIA_ControlTypePropertyId => match n.role {
                Role::Button | Role::Toggle(_) => UIA_ButtonControlTypeId,
                Role::Link => UIA_HyperlinkControlTypeId,
                Role::Choice(_) => UIA_RadioButtonControlTypeId,
                Role::ListItem(_) | Role::Nav(_) => UIA_ListItemControlTypeId,
                Role::Combo { .. } => UIA_ComboBoxControlTypeId,
                Role::Expander(_) => UIA_GroupControlTypeId,
                Role::Edit(_) => UIA_EditControlTypeId,
                Role::Slider { .. } => UIA_SliderControlTypeId,
                _ => UIA_TextControlTypeId,
            }
            .0
            .into(),
            // Headings let a screen reader jump between sections.
            UIA_HeadingLevelPropertyId if n.role == Role::Heading => HeadingLevel2.0.into(),
            UIA_IsEnabledPropertyId => n.enabled.into(),
            UIA_IsKeyboardFocusablePropertyId => n.focusable.into(),
            UIA_HasKeyboardFocusPropertyId => (SNAPSHOT.with_borrow(|s| s.focus) == n.id).into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
            UIA_IsOffscreenPropertyId => n.rect.is_empty().into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        type Host = unsafe extern "system" fn(HWND, *mut Option<IRawElementProviderSimple>) -> HRESULT;
        if self.id != ROOT {
            return Err(Error::empty());
        }
        let mut host = None;
        unsafe { import::<Host>(w!("uiautomationcore.dll"), s!("UiaHostProviderFromHwnd"))?(SNAPSHOT.with_borrow(|s| s.hwnd), &mut host).ok()? };
        host.ok_or_else(Error::empty)
    }
}

impl IRawElementProviderFragment_Impl for Provider_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        let id = SNAPSHOT.with_borrow(|s| {
            let at = s.nodes.iter().position(|n| n.id == self.id);
            match to {
                NavigateDirection_Parent if self.id != ROOT => Some(ROOT),
                NavigateDirection_FirstChild if self.id == ROOT => s.nodes.first().map(|n| n.id),
                NavigateDirection_LastChild if self.id == ROOT => s.nodes.last().map(|n| n.id),
                NavigateDirection_NextSibling => s.nodes.get(at? + 1).map(|n| n.id),
                NavigateDirection_PreviousSibling => s.nodes.get(at?.checked_sub(1)?).map(|n| n.id),
                _ => None,
            }
        });
        id.map(|id| Provider { id }.into()).ok_or_else(Error::empty)
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        if self.id == ROOT {
            return Ok(std::ptr::null_mut());
        }
        unsafe {
            let array = SafeArrayCreateVector(VT_I4, 0, 3);
            for (i, v) in [UiaAppendRuntimeId as i32, self.id as i32, (self.id >> 32) as i32].iter().enumerate() {
                SafeArrayPutElement(array, &(i as i32), v as *const i32 as *const _)?;
            }
            Ok(array)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        if self.id == ROOT {
            return Ok(UiaRect::default());
        }
        let r = self.node()?.rect;
        let (hwnd, k) = SNAPSHOT.with_borrow(|s| (s.hwnd, s.scale));
        let mut at = POINT::default();
        let _ = unsafe { windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut at) };
        let px = |v: f32| (v * k) as f64;
        Ok(UiaRect { left: at.x as f64 + px(r.x), top: at.y as f64 + px(r.y), width: px(r.w), height: px(r.h) })
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        act(Ev::Press { id: self.id, at: (0., 0.), clicks: 0, shift: false })
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Provider { id: ROOT }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Provider_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let id = SNAPSHOT.with_borrow(|s| {
            let mut p = POINT { x: x as i32, y: y as i32 };
            let _ = unsafe { windows::Win32::Graphics::Gdi::ScreenToClient(s.hwnd, &mut p) };
            let at = (p.x as f32 / s.scale, p.y as f32 / s.scale);
            s.nodes.iter().rfind(|n| n.rect.has(at)).map_or(ROOT, |n| n.id)
        });
        Ok(Provider { id }.into())
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        let id = SNAPSHOT.with_borrow(|s| s.focus);
        node(id).map(|n| Provider { id: n.id }.into()).ok_or_else(Error::empty)
    }
}

impl IInvokeProvider_Impl for Provider_Impl {
    fn Invoke(&self) -> Result<()> {
        act(Ev::Click(self.id))
    }
}

impl IToggleProvider_Impl for Provider_Impl {
    fn Toggle(&self) -> Result<()> {
        act(Ev::Click(self.id))
    }
    fn ToggleState(&self) -> Result<ToggleState> {
        Ok(if self.node()?.role == Role::Toggle(true) { ToggleState_On } else { ToggleState_Off })
    }
}

impl IValueProvider_Impl for Provider_Impl {
    fn SetValue(&self, v: &PCWSTR) -> Result<()> {
        match self.node()?.role {
            Role::Edit(_) => act(Ev::SetText(self.id, unsafe { v.to_string() }.unwrap_or_default())),
            _ => Err(E_NOTIMPL.into()),
        }
    }
    fn Value(&self) -> Result<BSTR> {
        match self.node()?.role {
            Role::Edit(v) | Role::Combo { value: v, .. } => Ok(v.into()),
            _ => Err(E_NOTIMPL.into()),
        }
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        let n = self.node()?;
        Ok((!n.enabled || !matches!(n.role, Role::Edit(_))).into())
    }
}

impl IRangeValueProvider_Impl for Provider_Impl {
    fn SetValue(&self, v: f64) -> Result<()> {
        act(Ev::SetNumber(self.id, v))
    }
    fn Value(&self) -> Result<f64> {
        Ok(self.range()?.0)
    }
    fn IsReadOnly(&self) -> Result<BOOL> {
        Ok((!self.node()?.enabled).into())
    }
    fn Maximum(&self) -> Result<f64> {
        Ok(self.range()?.2)
    }
    fn Minimum(&self) -> Result<f64> {
        Ok(self.range()?.1)
    }
    fn LargeChange(&self) -> Result<f64> {
        Ok(self.range()?.3 * 10.)
    }
    fn SmallChange(&self) -> Result<f64> {
        Ok(self.range()?.3)
    }
}

impl ISelectionItemProvider_Impl for Provider_Impl {
    fn Select(&self) -> Result<()> {
        act(Ev::Click(self.id))
    }
    fn AddToSelection(&self) -> Result<()> {
        self.Select()
    }
    fn RemoveFromSelection(&self) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
    fn IsSelected(&self) -> Result<BOOL> {
        Ok(matches!(self.node()?.role, Role::Choice(true) | Role::ListItem(true) | Role::Nav(true)).into())
    }
    fn SelectionContainer(&self) -> Result<IRawElementProviderSimple> {
        Err(Error::empty())
    }
}

impl IExpandCollapseProvider_Impl for Provider_Impl {
    fn Expand(&self) -> Result<()> {
        if self.ExpandCollapseState()? == ExpandCollapseState_Collapsed { act(Ev::Click(self.id)) } else { Ok(()) }
    }
    fn Collapse(&self) -> Result<()> {
        if self.ExpandCollapseState()? == ExpandCollapseState_Expanded { act(Ev::Click(self.id)) } else { Ok(()) }
    }
    fn ExpandCollapseState(&self) -> Result<ExpandCollapseState> {
        Ok(match self.node()?.role {
            Role::Expander(true) | Role::Combo { open: true, .. } => ExpandCollapseState_Expanded,
            _ => ExpandCollapseState_Collapsed,
        })
    }
}
