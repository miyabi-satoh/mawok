//! D-Bus の名前を所有し、2つ目の起動を実行中のアプリへ渡す。
use crate::Command;
use gpui_kit::base::async_util::Sender;

struct Receiver(Sender<Command>);

#[zbus::interface(name = "org.SingleInstance.DBus")]
impl Receiver {
    #[zbus(name = "ExecuteCallback")]
    fn execute_callback(&self, args: Vec<String>, _cwd: String) {
        if mawok_core::toggle::activation_token(&args).is_some() {
            log::info!("received an activation token");
        }
        let command = if mawok_core::toggle::requested(&args) {
            Command::Toggle
        } else {
            Command::Show
        };
        let _ = self.0.send_blocking(command);
    }
}

pub enum Claim {
    First(zbus::blocking::Connection),
    Second,
}

pub fn claim(identifier: &str, commands: Sender<Command>) -> Result<Claim, String> {
    let name = format!("{identifier}.SingleInstance");
    let path = format!("/{}", name.replace('.', "/").replace('-', "_"));
    let builder = zbus::blocking::connection::Builder::session()
        .map_err(|e| e.to_string())?
        .serve_at(path.as_str(), Receiver(commands))
        .map_err(|e| e.to_string())?
        .name(name.as_str())
        .map_err(|e| e.to_string())?
        .allow_name_replacements(false)
        .replace_existing_names(false);
    match builder.build() {
        Ok(connection) => Ok(Claim::First(connection)),
        Err(zbus::Error::NameTaken) => {
            let connection = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
            let args: Vec<String> = std::env::args().collect();
            let cwd = std::env::current_dir().unwrap_or_default();
            connection
                .call_method(
                    Some(name.as_str()),
                    path.as_str(),
                    Some("org.SingleInstance.DBus"),
                    "ExecuteCallback",
                    &(args, cwd.to_string_lossy().as_ref()),
                )
                .map_err(|e| e.to_string())?;
            Ok(Claim::Second)
        }
        Err(error) => Err(error.to_string()),
    }
}
