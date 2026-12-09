#Requires AutoHotkey v2.0
#SingleInstance Force
; Hyprdows: Win+1..9 animated virtual desktop switching, window moves, pinning, tray indicator.
; shortcut: undocumented shell COM (Win11 24H2+ layout); if a build changes the IIDs, update them below.
; Hotkeys are exact Win / Win+Shift combos, so Wispr Flow's Ctrl+Win and Alt+Win shortcuts are untouched.

global mgr := "", views := "", pinned := "", vdm := ""
global prev := 0, lastIdx := 0, lastErr := ""
global cfg := Map("desktops", 9, "backAndForth", 1, "smartFocus", 1)
global launch := Map()
global ini := A_ScriptDir "\hyprdows.ini"

IID_VD := Buffer(16)
DllCall("ole32\CLSIDFromString", "Str", "{3F07F4BE-B107-441A-AF0F-39D82529072C}", "Ptr", IID_VD)

; ---------- config ----------
LoadConfig() {
    if !FileExist(ini)
        FileAppend("[general]`n; highest desktop number bound to Win+N (1-9)`ndesktops=9`n; Win+N on the current desktop returns to the previous one (1/0)`nbackAndForth=1`n; focus a window on the new desktop after switching (1/0)`nsmartFocus=1`n`n[launch]`n; app to start when you switch to an empty desktop, e.g.`n; 2=msedge.exe`n; 3=code`n", ini)
    Num(v, d) => IsInteger(v) ? Integer(v) : d
    cfg["desktops"] := Min(9, Max(1, Num(IniRead(ini, "general", "desktops", 9), 9)))
    cfg["backAndForth"] := Num(IniRead(ini, "general", "backAndForth", 1), 1)
    cfg["smartFocus"] := Num(IniRead(ini, "general", "smartFocus", 1), 1)
    launch.Clear()
    try {
        Loop Parse, IniRead(ini, "launch"), "`n", "`r"
            if RegExMatch(A_LoopField, "^\s*([1-9])\s*=\s*(.+?)\s*$", &m)
                launch[Integer(m[1])] := m[2]
    }
}

; ---------- COM ----------
Acquire() {
    global mgr, views, pinned, vdm
    try {
        sp := ComObject("{C2F03A33-21F5-47FA-B4BB-156362A2F239}", "{6D5140C1-7436-11CE-8034-00AA006009FA}")
        m := ComObjQuery(sp, "{C5E0CDCA-7B6E-41B2-9FC4-D93975CC467B}", "{53F5CA0B-158F-4124-900C-057158060B27}")
        views := ComObjQuery(sp, "{1841C6D7-4F9D-42C0-AF41-8747538F10E5}", "{1841C6D7-4F9D-42C0-AF41-8747538F10E5}")
        pinned := ComObjQuery(sp, "{B5A399E7-1C87-46B8-88E9-FC5747B171BD}", "{4CE81583-1E4C-4632-A621-07A53543148F}")
        vdm := ComObject("{AA509086-5CA9-4C25-8F95-589D3C07B48A}", "{A5CD92FF-29BE-454C-8D04-D82879FB3F1B}")
        mgr := m
        return true
    } catch {
        mgr := ""
        return false
    }
}

; Runs fn, reacquiring the shell interfaces once if a call fails (e.g. explorer restarted).
Safe(fn) {
    global mgr, lastErr
    loop 2 {
        if !mgr && !Acquire()
            break
        try
            return fn()
        catch as e {
            lastErr := e.Message " @" e.Line " " e.What
            mgr := ""
        }
    }
    TrayTip("Hyprdows could not complete that (shell API unavailable or window not movable).", "Hyprdows")
    return false
}

; IVirtualDesktop pointers, caller must Release.
Desktops() {
    ComCall(7, mgr, "Ptr*", &arr := 0)             ; GetDesktops
    ComCall(3, arr, "UInt*", &n := 0)              ; IObjectArray::GetCount
    list := []
    Loop n {
        ComCall(4, arr, "UInt", A_Index - 1, "Ptr", IID_VD, "Ptr*", &d := 0)  ; GetAt
        list.Push(d)
    }
    ObjRelease(arr)
    return list
}

Release(list) {
    for d in list
        ObjRelease(d)
}

DesktopId(d) {
    ComCall(4, d, "Ptr", g := Buffer(16))          ; IVirtualDesktop::GetId
    return g
}

Same(a, b) => DllCall("ntdll\RtlCompareMemory", "Ptr", a, "Ptr", b, "UPtr", 16, "UPtr") = 16

EnsureCount(n) {
    list := Desktops()
    while list.Length < n {
        ComCall(11, mgr, "Ptr*", &nd := 0)         ; CreateDesktop
        ObjRelease(nd)
        Release(list)
        list := Desktops()
    }
    return list
}

CurrentIndex() {
    ComCall(6, mgr, "Ptr*", &c := 0)               ; GetCurrentDesktop
    cid := DesktopId(c), idx := 0
    list := Desktops()
    for d in list {
        if !idx && Same(DesktopId(d), cid)
            idx := A_Index
        ObjRelease(d)
    }
    ObjRelease(c)
    return idx
}

; ---------- window helpers ----------
IsAppWindow(h) {
    try {
        if !DllCall("IsWindowVisible", "Ptr", h) || WinGetExStyle("ahk_id " h) & 0x80 || WinGetTitle("ahk_id " h) = ""
            return false
        return !(WinGetClass("ahk_id " h) ~= "^(Shell_TrayWnd|Shell_SecondaryTrayWnd|Progman|WorkerW|Windows\.UI\.Core\.CoreWindow|XamlExplorerHostIslandWindow)$")
    }
    return false
}

OnCurrent(h) {
    ComCall(3, vdm, "Ptr", h, "Int*", &b := 0)     ; IsWindowOnCurrentVirtualDesktop
    return b
}

IsPinned(h) {
    try {
        ComCall(6, views, "Ptr", h, "Ptr*", &v := 0)   ; GetViewForHwnd
        ComCall(6, pinned, "Ptr", v, "Int*", &p := 0)  ; IsViewPinned
        ObjRelease(v)
        return p
    }
    return false
}

FocusTop() {
    h := WinExist("A")
    if h && IsAppWindow(h) && OnCurrent(h)
        return
    for h in WinGetList()
        if IsAppWindow(h) && OnCurrent(h) {
            try WinActivate("ahk_id " h)
            return
        }
}

LaunchIfEmpty(n) {
    if !launch.Has(n)
        return
    for h in WinGetList()
        if IsAppWindow(h) && OnCurrent(h) && !IsPinned(h)
            return
    try Run(launch[n])
}

; ---------- actions ----------
Sync() {
    global prev, lastIdx
    idx := CurrentIndex()
    if idx && idx != lastIdx {
        if lastIdx
            prev := lastIdx
        lastIdx := idx
        SetTrayNum(idx)
    }
}

DoGo(n) {
    ComCall(24, mgr)                               ; WaitForAnimationToComplete
    Sync()
    cur := CurrentIndex()
    if n = cur {
        if !(cfg["backAndForth"] && prev && prev != cur)
            return true
        n := prev
    }
    list := EnsureCount(n)
    ComCall(22, mgr, "Ptr", list[n])               ; SwitchDesktopWithAnimation
    Release(list)
    ComCall(24, mgr)
    Sync()
    if cfg["smartFocus"]
        FocusTop()
    LaunchIfEmpty(n)
    return true
}

DoMove(n, h := 0) {
    h := h || WinExist("A")
    if !h || !IsAppWindow(h) || n = CurrentIndex()
        return true
    ComCall(6, views, "Ptr", h, "Ptr*", &v := 0)   ; GetViewForHwnd
    list := EnsureCount(n)
    ComCall(4, mgr, "Ptr", v, "Ptr", list[n])      ; MoveViewToDesktop
    ObjRelease(v)
    Release(list)
    DoGo(n)
    try WinActivate("ahk_id " h)
    return true
}

DoPin(h := 0) {
    h := h || WinExist("A")
    if !h || !IsAppWindow(h)
        return true
    ComCall(6, views, "Ptr", h, "Ptr*", &v := 0)
    ComCall(6, pinned, "Ptr", v, "Int*", &p := 0)
    ComCall(p ? 8 : 7, pinned, "Ptr", v)           ; UnpinView / PinView
    ObjRelease(v)
    ToolTip(p ? "Unpinned" : "Pinned to all desktops")
    SetTimer(ToolTip, -1200)
    return true
}

Go(n, *) => Safe(DoGo.Bind(n))
MoveTo(n, *) => Safe(DoMove.Bind(n))
TogglePin(*) => Safe(DoPin)
Last(*) => Safe(() => DoGo(prev || CurrentIndex()))

; ---------- tray ----------
SetTrayNum(n) {
    sdc := DllCall("GetDC", "Ptr", 0, "Ptr")
    mdc := DllCall("CreateCompatibleDC", "Ptr", sdc, "Ptr")
    bmp := DllCall("CreateCompatibleBitmap", "Ptr", sdc, "Int", 32, "Int", 32, "Ptr")
    mask := DllCall("CreateBitmap", "Int", 32, "Int", 32, "UInt", 1, "UInt", 1, "Ptr", 0, "Ptr")
    obm := DllCall("SelectObject", "Ptr", mdc, "Ptr", bmp, "Ptr")
    br := DllCall("CreateSolidBrush", "UInt", 0xB06020, "Ptr")
    rc := Buffer(16, 0), NumPut("Int", 32, "Int", 32, rc, 8)
    DllCall("FillRect", "Ptr", mdc, "Ptr", rc, "Ptr", br)
    font := DllCall("CreateFont", "Int", -28, "Int", 0, "Int", 0, "Int", 0, "Int", 700, "UInt", 0, "UInt", 0, "UInt", 0, "UInt", 1, "UInt", 0, "UInt", 0, "UInt", 4, "UInt", 0, "Str", "Segoe UI", "Ptr")
    of := DllCall("SelectObject", "Ptr", mdc, "Ptr", font, "Ptr")
    DllCall("SetBkMode", "Ptr", mdc, "Int", 1)
    DllCall("SetTextColor", "Ptr", mdc, "UInt", 0xFFFFFF)
    DllCall("DrawText", "Ptr", mdc, "Str", String(n), "Int", -1, "Ptr", rc, "UInt", 0x25)
    DllCall("SelectObject", "Ptr", mdc, "Ptr", of)
    DllCall("SelectObject", "Ptr", mdc, "Ptr", obm)
    ii := Buffer(32, 0)
    NumPut("Int", 1, ii, 0), NumPut("Ptr", mask, ii, 16), NumPut("Ptr", bmp, ii, 24)
    hIcon := DllCall("CreateIconIndirect", "Ptr", ii, "Ptr")
    TraySetIcon("HICON:*" hIcon)
    for o in [hIcon]
        DllCall("DestroyIcon", "Ptr", o)
    for o in [bmp, mask, font, br]
        DllCall("DeleteObject", "Ptr", o)
    DllCall("DeleteDC", "Ptr", mdc)
    DllCall("ReleaseDC", "Ptr", 0, "Ptr", sdc)
    A_IconTip := "Hyprdows - Desktop " n
}

; ---------- self-test ----------
SelfTest() {
    DetectHiddenWindows(true)                      ; the test Gui can count as hidden if the session is locked/idle
    logFile := A_ScriptDir "\selftest.log"
    FileOpen(logFile, "w").Close()
    fails := 0
    Check(name, cond, extra := "") {
        if !cond
            fails++
        FileAppend((cond ? "PASS " : "FAIL ") name (extra ? " (" extra ")" : "") "`n", logFile)
    }
    Check("interfaces", Acquire() && views && pinned && vdm)
    if !mgr
        ExitApp(1)
    start := CurrentIndex()
    other := start = 1 ? 2 : 1
    Check("have 2 desktops", Desktops().Length >= 2)

    t0 := A_TickCount
    Safe(DoGo.Bind(other))
    ms := A_TickCount - t0
    Check("animated switch", CurrentIndex() = other && ms > 150, "ms=" ms)
    Safe(DoGo.Bind(other))
    Check("back-and-forth", CurrentIndex() = start)

    g := Gui("+AlwaysOnTop", "hyprdows-selftest")
    g.Show("w200 h100")
    Sleep(300)
    Safe(DoMove.Bind(other, g.Hwnd))
    list := Desktops()
    ComCall(4, vdm, "Ptr", g.Hwnd, "Ptr", gid := Buffer(16))
    Check("move window", Same(gid, DesktopId(list[other])), lastErr)
    Release(list)
    Safe(DoGo.Bind(start))
    Sleep(200)

    Safe(() => DoPin(g.Hwnd))
    p1 := IsPinned(g.Hwnd)
    Safe(() => DoPin(g.Hwnd))
    Check("pin toggle", p1 && !IsPinned(g.Hwnd))
    ToolTip()
    g.Destroy()
    Safe(DoGo.Bind(start))
    FileAppend(fails ? "FAILED`n" : "ALL PASS`n", logFile)
    ExitApp(fails ? 1 : 0)
}

; ---------- startup ----------
LoadConfig()
if A_Args.Length && A_Args[1] = "--selftest"
    SelfTest()

Acquire()
Safe(Sync)
loop cfg["desktops"] {
    Hotkey("#" A_Index, Go.Bind(A_Index))
    Hotkey("#+" A_Index, MoveTo.Bind(A_Index))
}
Hotkey("#vkC0", Last)                              ; Win+` (layout-independent OEM_3)
Hotkey("#+p", TogglePin)

A_TrayMenu.Delete()
A_TrayMenu.Add("Open config", (*) => Run('notepad "' ini '"'))
A_TrayMenu.Add("Pause hotkeys", (n, *) => (Suspend(-1), A_TrayMenu.ToggleCheck(n)))
A_TrayMenu.Add("Reload", (*) => Reload())
A_TrayMenu.Add("Exit", (*) => ExitApp())

cfgTime := FileGetTime(ini)
SetTimer(() => Safe(Sync), 300)                    ; shortcut: polling, not IVirtualDesktopNotification
SetTimer(() => FileGetTime(ini) != cfgTime && Reload(), 1000)
