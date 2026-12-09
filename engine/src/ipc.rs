//! Named pipe \\.\pipe\hyprdows : newline-delimited JSON. The settings app is the only expected client.
use crate::worker::{self, Cmd};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::io::FromRawHandle;
use std::sync::{Arc, Mutex};
use windows::core::w;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::*;

pub fn start() {
    let out: Arc<Mutex<Option<File>>> = Arc::new(Mutex::new(None));
    let o2 = out.clone();
    worker::on_event(Box::new(move |s| { if let Some(f) = o2.lock().unwrap().as_mut() { if writeln!(f, "{s}").is_err() { /* client gone */ } } }));
    std::thread::spawn(move || loop {
        unsafe {
            let h = CreateNamedPipeW(w!("\\\\.\\pipe\\hyprdows"), PIPE_ACCESS_DUPLEX, PIPE_TYPE_BYTE | PIPE_WAIT, 1, 65536, 65536, 0, None);
            if h == INVALID_HANDLE_VALUE { std::thread::sleep(std::time::Duration::from_secs(1)); continue; }
            if ConnectNamedPipe(h, None).is_err() && GetLastError() != ERROR_PIPE_CONNECTED { let _ = CloseHandle(h); continue; }
            let file = File::from_raw_handle(h.0 as _);
            *out.lock().unwrap() = file.try_clone().ok();
            let mut w = file.try_clone().unwrap();
            let _ = writeln!(w, "{}", worker::STATUS.lock().unwrap());
            for line in BufReader::new(file).lines() {
                let Ok(line) = line else { break };
                let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else { continue };
                let n = v["n"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
                match v["cmd"].as_str().unwrap_or("") {
                    "reload" => worker::send(Cmd::Reload),
                    "goto" => worker::send(Cmd::Goto(n)),
                    "move" => worker::send(Cmd::Move(n)),
                    "preview" => worker::send(Cmd::Preview),
                    "rename" => worker::send(Cmd::Rename(n, v["name"].as_str().unwrap_or("").to_string())),
                    "play_sound" => worker::send(Cmd::PlaySound(v["pack"].as_str().unwrap_or("detent").to_string())),
                    "pause" => { worker::PAUSED.store(v["on"].as_bool().unwrap_or(true), std::sync::atomic::Ordering::SeqCst); }
                    "status" => { let _ = writeln!(w, "{}", worker::STATUS.lock().unwrap()); }
                    "quit" => std::process::exit(0),
                    _ => {}
                }
            }
            *out.lock().unwrap() = None;
        }
    });
}
