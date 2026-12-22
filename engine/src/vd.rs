//! Windows 11 (24H2+) virtual desktop COM layer. Undocumented interfaces, vtable slots verified against
//! MScholtes/VirtualDesktop `VirtualDesktop11-24H2.cs`. shortcut: raw vtable calls, if a build changes the layout update the slots here.
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::IVirtualDesktopManager;

type R<T> = std::result::Result<T, String>;

unsafe fn slot(obj: *mut c_void, n: usize) -> usize { *((*(obj as *const *const usize)).add(n)) }
fn guid(s: &str) -> GUID { GUID::try_from(s).unwrap() }
fn chk(hr: i32, what: &str) -> R<()> { if hr >= 0 { Ok(()) } else { Err(format!("{what} failed hr={hr:#x}")) } }

/// An owned COM pointer, released on drop.
pub struct Com(pub *mut c_void);
impl Drop for Com {
    fn drop(&mut self) {
        if !self.0.is_null() { unsafe { let f: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(slot(self.0, 2)); f(self.0); } }
    }
}
unsafe impl Send for Com {}

pub struct Vd {
    _shell: IUnknown,
    mgr: Com,
    views: Com,
    pinned: Com,
    vdm: IVirtualDesktopManager,
    iid_vd: GUID,
}

impl Vd {
    pub fn new() -> R<Vd> {
        unsafe {
            let shell: IUnknown = CoCreateInstance(&guid("C2F03A33-21F5-47FA-B4BB-156362A2F239"), None, CLSCTX_LOCAL_SERVER).map_err(|e| e.to_string())?;
            let mut sp: *mut c_void = std::ptr::null_mut();
            shell.query(&guid("6D5140C1-7436-11CE-8034-00AA006009FA"), &mut sp).ok().map_err(|e| e.to_string())?;
            let sp = Com(sp);
            let q = |svc: &str, iid: &str| -> R<Com> {
                let f: extern "system" fn(*mut c_void, *const GUID, *const GUID, *mut *mut c_void) -> i32 = std::mem::transmute(slot(sp.0, 3));
                let mut out = std::ptr::null_mut();
                chk(f(sp.0, &guid(svc), &guid(iid), &mut out), "QueryService")?;
                if out.is_null() { return Err("QueryService null".into()); }
                Ok(Com(out))
            };
            let mgr = q("C5E0CDCA-7B6E-41B2-9FC4-D93975CC467B", "53F5CA0B-158F-4124-900C-057158060B27")?;
            let views = q("1841C6D7-4F9D-42C0-AF41-8747538F10E5", "1841C6D7-4F9D-42C0-AF41-8747538F10E5")?;
            let pinned = q("B5A399E7-1C87-46B8-88E9-FC5747B171BD", "4CE81583-1E4C-4632-A621-07A53543148F")?;
            let vdm: IVirtualDesktopManager = CoCreateInstance(&guid("AA509086-5CA9-4C25-8F95-589D3C07B48A"), None, CLSCTX_ALL).map_err(|e| e.to_string())?;
            Ok(Vd { _shell: shell, mgr, views, pinned, vdm, iid_vd: guid("3F07F4BE-B107-441A-AF0F-39D82529072C") })
        }
    }

    pub fn desktops(&self) -> R<Vec<Com>> {
        unsafe {
            let get: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 7));
            let mut arr = std::ptr::null_mut(); chk(get(self.mgr.0, &mut arr), "GetDesktops")?; let arr = Com(arr);
            let count: extern "system" fn(*mut c_void, *mut u32) -> i32 = std::mem::transmute(slot(arr.0, 3));
            let at: extern "system" fn(*mut c_void, u32, *const GUID, *mut *mut c_void) -> i32 = std::mem::transmute(slot(arr.0, 4));
            let mut n = 0u32; chk(count(arr.0, &mut n), "GetCount")?;
            let mut v = vec![];
            for i in 0..n { let mut d = std::ptr::null_mut(); chk(at(arr.0, i, &self.iid_vd, &mut d), "GetAt")?; v.push(Com(d)); }
            Ok(v)
        }
    }

    pub fn id(&self, d: &Com) -> GUID {
        unsafe { let f: extern "system" fn(*mut c_void, *mut GUID) -> i32 = std::mem::transmute(slot(d.0, 4)); let mut g = GUID::zeroed(); f(d.0, &mut g); g }
    }

    /// Cheap "which desktop am I on" (one COM object, no enumeration): safe to poll.
    pub fn current_id(&self) -> R<GUID> {
        unsafe {
            let f: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 6));
            let mut c = std::ptr::null_mut(); chk(f(self.mgr.0, &mut c), "GetCurrentDesktop")?;
            Ok(self.id(&Com(c)))
        }
    }

    pub fn ids(&self) -> R<Vec<GUID>> { Ok(self.desktops()?.iter().map(|d| self.id(d)).collect()) }

    pub fn name(&self, d: &Com) -> String {
        unsafe {
            let f: extern "system" fn(*mut c_void, *mut HSTRING) -> i32 = std::mem::transmute(slot(d.0, 5));
            let mut h = HSTRING::new(); if f(d.0, &mut h) >= 0 { String::from_utf16_lossy(&h) } else { String::new() }
        }
    }

    pub fn set_name(&self, idx: usize, name: &str) -> R<()> {
        let ds = self.desktops()?; let d = ds.get(idx).ok_or("no such desktop")?;
        unsafe {
            let f: extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 16));
            let h = HSTRING::from(name);
            chk(f(self.mgr.0, d.0, std::mem::transmute_copy(&h)), "SetName")
        }
    }

    /// 0-based index of the current desktop.
    pub fn current(&self) -> R<usize> {
        unsafe {
            let f: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 6));
            let mut c = std::ptr::null_mut(); chk(f(self.mgr.0, &mut c), "GetCurrentDesktop")?; let c = Com(c);
            let cid = self.id(&c);
            self.ids()?.iter().position(|g| *g == cid).ok_or_else(|| "current desktop not in list".into())
        }
    }

    pub fn count(&self) -> R<usize> { Ok(self.desktops()?.len()) }

    pub fn ensure_count(&self, n: usize) -> R<()> {
        while self.count()? < n {
            unsafe {
                let f: extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 11));
                let mut d = std::ptr::null_mut(); chk(f(self.mgr.0, &mut d), "CreateDesktop")?; drop(Com(d));
            }
        }
        Ok(())
    }

    fn switch_slot(&self, slot_n: usize, idx: usize) -> R<()> {
        let ds = self.desktops()?; let d = ds.get(idx).ok_or("no such desktop")?;
        unsafe { let f: extern "system" fn(*mut c_void, *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, slot_n)); chk(f(self.mgr.0, d.0), "Switch") }
    }
    /// Instant switch, no shell animation (the custom animator draws its own).
    pub fn switch_instant(&self, idx: usize) -> R<()> { self.switch_slot(9, idx) }
    /// Windows' own animated switch.
    pub fn switch_native(&self, idx: usize) -> R<()> { self.switch_slot(22, idx) }
    pub fn wait_native(&self) { unsafe { let f: extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 24)); f(self.mgr.0); } }

    fn view(&self, h: HWND) -> R<Com> {
        unsafe {
            let f: extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> i32 = std::mem::transmute(slot(self.views.0, 6));
            let mut v = std::ptr::null_mut(); chk(f(self.views.0, h, &mut v), "GetViewForHwnd")?; Ok(Com(v))
        }
    }

    pub fn move_window(&self, h: HWND, idx: usize) -> R<()> {
        let v = self.view(h)?; let ds = self.desktops()?; let d = ds.get(idx).ok_or("no such desktop")?;
        unsafe { let f: extern "system" fn(*mut c_void, *mut c_void, *mut c_void) -> i32 = std::mem::transmute(slot(self.mgr.0, 4)); chk(f(self.mgr.0, v.0, d.0), "MoveViewToDesktop") }
    }

    pub fn is_pinned(&self, h: HWND) -> bool {
        self.view(h).ok().map_or(false, |v| unsafe {
            let f: extern "system" fn(*mut c_void, *mut c_void, *mut i32) -> i32 = std::mem::transmute(slot(self.pinned.0, 6));
            let mut p = 0; f(self.pinned.0, v.0, &mut p); p != 0
        })
    }

    /// Returns the new pinned state.
    pub fn toggle_pin(&self, h: HWND) -> R<bool> {
        let was = self.is_pinned(h); let v = self.view(h)?;
        unsafe { let f: extern "system" fn(*mut c_void, *mut c_void) -> i32 = std::mem::transmute(slot(self.pinned.0, if was { 8 } else { 7 })); chk(f(self.pinned.0, v.0), "Pin")?; }
        Ok(!was)
    }

    /// False for windows that Alt+Tab and Task View leave out, such as the empty frame of a closed Store app.
    pub fn in_switchers(&self, h: HWND) -> bool {
        self.view(h).is_ok_and(|v| unsafe { let f: extern "system" fn(*mut c_void, *mut i32) -> i32 = std::mem::transmute(slot(v.0, 27)); let mut s = 0; f(v.0, &mut s) >= 0 && s != 0 })
    }

    /// The app a window belongs to, as the taskbar sees it (Store apps: "Family!App").
    pub fn app_id(&self, h: HWND) -> Option<String> {
        let v = self.view(h).ok()?;
        unsafe {
            let f: extern "system" fn(*mut c_void, *mut PWSTR) -> i32 = std::mem::transmute(slot(v.0, 17));
            let mut p = PWSTR::null(); if f(v.0, &mut p) < 0 || p.is_null() { return None; }
            let s = p.to_string().ok(); CoTaskMemFree(Some(p.0 as *const _)); s
        }
    }

    pub fn on_current(&self, h: HWND) -> bool { unsafe { self.vdm.IsWindowOnCurrentVirtualDesktop(h).map_or(false, |b| b.as_bool()) } }
    pub fn window_desktop(&self, h: HWND) -> Option<GUID> { unsafe { self.vdm.GetWindowDesktopId(h).ok() } }
}
