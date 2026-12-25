//! 名前付きソケットで二重起動を防ぎ、先のプロセスへ表示を頼む。
use crate::Command;
use gpui_kit::base::async_util::Sender;
use interprocess::local_socket::{
    GenericNamespaced, Listener, ListenerOptions, Stream, ToNsName, prelude::*,
};
use std::io::{Read, Write};

pub enum Claim {
    First(Listener),
    Second,
}
pub fn claim(identifier: &str) -> Result<Claim, String> {
    let user = std::env::var("USERNAME").unwrap_or_default();
    let hash = user
        .bytes()
        .chain([0])
        .chain(identifier.bytes())
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        });
    let name = format!("mawok-{hash:016x}.sock");
    let name = name
        .as_str()
        .to_ns_name::<GenericNamespaced>()
        .map_err(|e| e.to_string())?;
    for _ in 0..5 {
        if let Ok(mut stream) = Stream::connect(name.clone()) {
            let command =
                if mawok_core::launch::toggle_requested(&std::env::args().collect::<Vec<_>>()) {
                    &b"toggle\n"[..]
                } else {
                    &b"show\n"[..]
                };
            // FIX: 前面を替える許しは、起動した側（エクスプローラーなどから起動された2つ目）にしか無い。
            // 先のプロセスが既にある窓を前に出せるよう、知らせる前に許しを渡す
            let _ = unsafe {
                ::windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(
                    ::windows::Win32::UI::WindowsAndMessaging::ASFW_ANY,
                )
            };
            stream.write_all(command).map_err(|e| e.to_string())?;
            return Ok(Claim::Second);
        }
        match ListenerOptions::new().name(name.clone()).create_sync() {
            Ok(listener) => return Ok(Claim::First(listener)),
            Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                std::thread::sleep(std::time::Duration::from_millis(100))
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("instance socket is in use but not responding".into())
}
pub fn listen(listener: Listener, commands: Sender<Command>) {
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(mut stream) => {
                    let mut bytes = [0; 16];
                    if let Ok(count) = stream.read(&mut bytes)
                        && count > 0
                    {
                        let command = if bytes[..count].starts_with(b"toggle") {
                            Command::Toggle
                        } else {
                            Command::Show
                        };
                        let _ = commands.send_blocking(command);
                    }
                }
                Err(error) => log::warn!("instance socket failed: {error}"),
            }
        }
    });
}
