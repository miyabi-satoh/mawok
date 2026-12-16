//! Linux の StatusNotifierItem と、そのメニュー。
use crate::{Command, tray::Model, tray_model::Entry};
use gpui_kit::base::async_util::Sender;
use ksni::{blocking::TrayMethods, menu::StandardItem};

struct Item {
    model: Model,
    commands: Sender<Command>,
    identifier: String,
    icon: ksni::Icon,
}
impl ksni::Tray for Item {
    fn id(&self) -> String {
        self.identifier.clone()
    }
    fn title(&self) -> String {
        "Mawok".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: self.model.tooltip.clone(),
            ..Default::default()
        }
    }
    fn activate(&mut self, _: i32, _: i32) {
        let _ = self.commands.send_blocking(Command::Tray("show".into()));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        self.model
            .entries
            .iter()
            .map(|entry| match entry {
                Entry::Separator => ksni::MenuItem::Separator,
                Entry::Item(item) => {
                    let id = item.id;
                    StandardItem {
                        label: item.label.clone(),
                        enabled: item.enabled,
                        activate: Box::new(move |this: &mut Self| {
                            let _ = this.commands.send_blocking(Command::Tray(id.into()));
                        }),
                        ..Default::default()
                    }
                    .into()
                }
            })
            .collect()
    }
}

pub fn start(
    identifier: String,
    model: Model,
    commands: Sender<Command>,
    icon: (Vec<u8>, u32, u32),
) -> std::sync::mpsc::Sender<Model> {
    let (updates, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut pixels, width, height) = icon;
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.rotate_right(1);
        }
        let icon = ksni::Icon {
            width: width as i32,
            height: height as i32,
            data: pixels,
        };
        let handle = match (Item {
            model,
            commands,
            identifier,
            icon,
        })
        .assume_sni_available(true)
        .spawn()
        {
            Ok(handle) => handle,
            Err(error) => {
                log::warn!("couldn't create tray: {error}");
                return;
            }
        };
        while let Ok(model) = receiver.recv() {
            if handle.update(|tray| tray.model = model).is_none() {
                break;
            }
        }
        handle.shutdown().wait();
    });
    updates
}
