//! Windows のテキストウィンドウの位置と大きさを、デバイスの手元に保存する。
use gpui_kit::{Bounds, Pixels, point, px, size};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct Record {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

pub fn save(path: &Path, bounds: Bounds<Pixels>) {
    let record = Record {
        x: bounds.origin.x.into(),
        y: bounds.origin.y.into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    };
    match serde_json::to_vec(&record) {
        Ok(data) => {
            if let Err(error) = mawok_core::atomic_file::write(path, &data) {
                log::warn!("couldn't save window state: {error}");
            }
        }
        Err(error) => log::warn!("couldn't encode window state: {error}"),
    }
}

pub fn load(path: &Path) -> Option<Bounds<Pixels>> {
    let record: Record = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if ![record.x, record.y, record.width, record.height]
        .iter()
        .all(|v| v.is_finite())
        || record.width < 480.
        || record.height < 300.
    {
        return None;
    }
    Some(Bounds {
        origin: point(px(record.x), px(record.y)),
        size: size(px(record.width), px(record.height)),
    })
}
