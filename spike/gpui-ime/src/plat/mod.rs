//! OS ごとの部分と、2つ目のプロセスからの指示（`--toggle` など）の受け口

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    time::Instant,
};

use gpui_kit::base::async_util::Sender;

use crate::{Msg, log::log};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// 試作だけの受け口。どの OS でも同じに動くよう、手元の TCP にする（mawok は Wayland で D-Bus を使う）
const ADDR: &str = "127.0.0.1:47391";

/// `--toggle`・`--stats`・`--quit` を、実行中の試作へ送って終わる。
/// `--toggle` は、デスクトップが渡す xdg-activation のトークン（`XDG_ACTIVATION_TOKEN`）を添える
pub fn send_command(args: &[String]) {
    let command = if args.iter().any(|a| a == "--stats") {
        "stats".to_string()
    } else if args.iter().any(|a| a == "--quit") {
        "quit".to_string()
    } else {
        let token = ["XDG_ACTIVATION_TOKEN", "DESKTOP_STARTUP_ID"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|v| !v.is_empty()))
            .unwrap_or_default();
        format!("toggle {token}")
    };
    match TcpStream::connect(ADDR) {
        Ok(mut stream) => {
            let _ = writeln!(stream, "{command}");
        }
        Err(error) => eprintln!("the spike is not running: {error}"),
    }
}

pub fn listen_commands(tx: Sender<Msg>) {
    let listener = match TcpListener::bind(ADDR) {
        Ok(listener) => listener,
        Err(error) => {
            log!("could not listen on {ADDR}: {error}");
            return;
        }
    };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let at = Instant::now();
            let mut line = String::new();
            if BufReader::new(stream).read_line(&mut line).is_err() {
                continue;
            }
            let mut words = line.trim().splitn(2, ' ');
            let msg = match words.next() {
                Some("toggle") => Msg::Toggle {
                    at,
                    source: "--toggle",
                    token: words.next().map(str::to_string).filter(|t| !t.is_empty()),
                },
                Some("stats") => Msg::Stats,
                Some("quit") => Msg::Quit,
                _ => continue,
            };
            let _ = tx.send_blocking(msg);
        }
    });
}
