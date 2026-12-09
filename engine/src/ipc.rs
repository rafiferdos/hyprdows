//! IPC with the settings app. Two pipes, on purpose:
//!   \\.\pipe\hyprdows         commands (app -> engine), newline-delimited JSON; replies to `status`/`debug` are written by the
//!                             same thread that read the command, never concurrently with a read.
//!   \\.\pipe\hyprdows-events  status events (engine -> app), written by one dedicated thread.
//! Why: a synchronous pipe handle serializes I/O, so a write from another thread blocks while a read is pending. The first version
//! shared one handle, which froze the worker (it emitted an event and waited for the app to next send something).
//! The worker only ever does a non-blocking `try_send` into a bounded channel.
use crate::worker::{self, Cmd};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::FromRawHandle;
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;

static EVT_TX: OnceLock<SyncSender<String>> = OnceLock::new();

pub fn start() {
    let (tx, rx) = sync_channel::<String>(64);
    let _ = EVT_TX.set(tx);
    worker::on_event(Box::new(|s| { if let Some(t) = EVT_TX.get() { let _ = t.try_send(s.to_string()); } })); // never blocks
    std::thread::Builder::new().name("ipc-events".into()).spawn(move || events_loop(rx)).expect("ipc events thread");
    std::thread::Builder::new().name("ipc-accept".into()).spawn(accept_loop).expect("ipc accept thread");
}

fn events_loop(rx: Receiver<String>) {
    loop {
        unsafe {
            let h = CreateNamedPipeW(w!("\\\\.\\pipe\\hyprdows-events"), PIPE_ACCESS_OUTBOUND, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, None);
            if h == INVALID_HANDLE_VALUE { std::thread::sleep(Duration::from_secs(1)); continue; }
            if ConnectNamedPipe(h, None).is_err() && GetLastError() != ERROR_PIPE_CONNECTED { let _ = CloseHandle(h); continue; }
            let mut f = File::from_raw_handle(h.0 as _);
            while rx.try_recv().is_ok() {} // drop events queued while nobody listened; the status below is current
            let st = worker::STATUS.lock().unwrap().clone();
            if !st.is_empty() && writeln!(f, "{st}").is_err() { continue; }
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(s) => if writeln!(f, "{s}").is_err() { break; },
                    Err(RecvTimeoutError::Timeout) => if writeln!(f, "{{\"ping\":1}}").is_err() { break; }, // detects a vanished client
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }
}

fn accept_loop() {
    loop {
        unsafe {
            let h = CreateNamedPipeW(w!("\\\\.\\pipe\\hyprdows"), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, None);
            if h == INVALID_HANDLE_VALUE { std::thread::sleep(Duration::from_secs(1)); continue; }
            if ConnectNamedPipe(h, None).is_err() && GetLastError() != ERROR_PIPE_CONNECTED { let _ = CloseHandle(h); continue; }
            let file = File::from_raw_handle(h.0 as _);
            std::thread::spawn(move || client(file));
        }
    }
}

fn client(file: File) {
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) { Ok(0) | Err(_) => break, Ok(_) => {} }
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line.trim()) else { continue };
        let n = v["n"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
        match v["cmd"].as_str().unwrap_or("") {
            "reload" => worker::send(Cmd::Reload),
            "goto" => worker::send(Cmd::Goto(n)),
            "move" => worker::send(Cmd::Move(n)),
            "preview" => worker::send(Cmd::Preview),
            "rename" => worker::send(Cmd::Rename(n, v["name"].as_str().unwrap_or("").to_string())),
            "play_sound" => worker::send(Cmd::PlaySound(v["pack"].as_str().unwrap_or("detent").to_string())),
            "pause" => { worker::PAUSED.store(v["on"].as_bool().unwrap_or(true), std::sync::atomic::Ordering::SeqCst); }
            "status" => { let s = worker::STATUS.lock().unwrap().clone(); let _ = writeln!(reader.get_mut(), "{s}"); }
            "debug" => { let r = crate::input::debug(v["what"].as_str().unwrap_or("")); let _ = writeln!(reader.get_mut(), "{}", serde_json::json!({"debug": r})); }
            "dump_frame" => worker::send(Cmd::DumpFrame(v["path"].as_str().unwrap_or("frame.bmp").to_string())),
            "quit" => std::process::exit(0),
            _ => {}
        }
    }
}
