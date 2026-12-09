#Requires AutoHotkey v2.0
#SingleInstance Force
; Win+1..5 -> animated jump to virtual desktop N (IVirtualDesktopManagerInternal::SwitchDesktopWithAnimation).
; shortcut: undocumented shell COM (Win11 24H2+ layout); if a build changes the IIDs, update them below.
; Hotkeys are exactly Win+digit, so Wispr Flow's Ctrl+Win / Alt+Win+1/2 shortcuts are untouched.

global mgr := ""
IID_VD := Buffer(16)
DllCall("ole32\CLSIDFromString", "Str", "{3F07F4BE-B107-441A-AF0F-39D82529072C}", "Ptr", IID_VD)

Acquire() {
    global mgr
    try {
        sp := ComObject("{C2F03A33-21F5-47FA-B4BB-156362A2F239}", "{6D5140C1-7436-11CE-8034-00AA006009FA}")
        mgr := ComObjQuery(sp, "{C5E0CDCA-7B6E-41B2-9FC4-D93975CC467B}", "{53F5CA0B-158F-4124-900C-057158060B27}")
        return true
    } catch {
        mgr := ""
        return false
    }
}

; Returns array of IVirtualDesktop pointers (caller must Release).
Desktops() {
    ComCall(7, mgr, "Ptr*", &arr := 0)            ; GetDesktops
    ComCall(3, arr, "UInt*", &n := 0)             ; IObjectArray::GetCount
    list := []
    Loop n {
        ComCall(4, arr, "UInt", A_Index - 1, "Ptr", IID_VD, "Ptr*", &d := 0)  ; GetAt
        list.Push(d)
    }
    ObjRelease(arr)
    return list
}

DesktopId(d) {
    ComCall(4, d, "Ptr", g := Buffer(16))         ; IVirtualDesktop::GetId
    return g
}

Same(a, b) => DllCall("ntdll\RtlCompareMemory", "Ptr", a, "Ptr", b, "UPtr", 16, "UPtr") = 16

; Returns the 1-based index of the current desktop.
CurrentIndex() {
    ComCall(6, mgr, "Ptr*", &c := 0)              ; GetCurrentDesktop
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

Go(n) {
    global mgr
    loop 2 {
        if !mgr && !Acquire()
            break
        try {
            ComCall(24, mgr)                       ; WaitForAnimationToComplete
            list := Desktops()
            while list.Length < n {                ; create missing desktops on demand
                ComCall(11, mgr, "Ptr*", &nd := 0)
                ObjRelease(nd)
                for d in list
                    ObjRelease(d)
                list := Desktops()
            }
            if n != CurrentIndex()
                ComCall(22, mgr, "Ptr", list[n])   ; SwitchDesktopWithAnimation
            for d in list
                ObjRelease(d)
            return true
        } catch {
            mgr := ""                              ; stale (e.g. explorer restarted): reacquire once
        }
    }
    TrayTip("Could not reach the virtual desktop API.", "hyprdows")
    return false
}

if A_Args.Length && A_Args[1] = "--selftest" {
    logFile := A_ScriptDir "\selftest.log"
    FileOpen(logFile, "w").Close()
    Say(s) => FileAppend(s "`n", logFile)
    if !Acquire() {
        Say("FAIL: interface not acquired"), ExitApp(1)
    }
    start := CurrentIndex()
    target := start = 1 ? 2 : 1
    t0 := A_TickCount
    Go(target)
    ComCall(24, mgr)
    ms := A_TickCount - t0
    got := CurrentIndex()
    Go(start), ComCall(24, mgr)
    ok := got = target && ms > 150
    Say((ok ? "PASS" : "FAIL") " start=" start " target=" target " got=" got " switch_ms=" ms)
    ExitApp(ok ? 0 : 1)
}

Acquire()
#1::Go(1)
#2::Go(2)
#3::Go(3)
#4::Go(4)
#5::Go(5)
