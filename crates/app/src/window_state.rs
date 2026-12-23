//! Windows のウィンドウ（テキスト・設定・使い方・第三者のソフトウェア）の位置と大きさを、デバイスの手元に保存する。
use gpui_kit::{App, Bounds, Pixels, Window, point, px, size};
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

/// 保存した位置と大きさ（画面の座標）。読めない・最小より小さい記録は使わない
pub fn restore(path: &Path, min: (f32, f32)) -> Option<Bounds<Pixels>> {
    let record: Record = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if ![record.x, record.y, record.width, record.height]
        .iter()
        .all(|v| v.is_finite())
        || record.width < min.0
        || record.height < min.1
    {
        return None;
    }
    Some(Bounds {
        origin: point(px(record.x), px(record.y)),
        size: size(px(record.width), px(record.height)),
    })
}

/// 窓の位置と大きさを、画面の座標で返す（窓を作るときに渡す座標）。
// FIX: GPUI は位置を GetWindowPlacement から読み、ツールウィンドウでない窓には、Windows が作業領域（タスクバーを除いた所）の
// 座標を返す。そのまま渡すと、タスクバーが上か左にあるときに、出すたびにその幅だけずれる
pub fn screen_bounds(window: &Window, cx: &App) -> Bounds<Pixels> {
    let bounds = window.window_bounds().get_bounds();
    let Some(display) = window.display(cx) else {
        return bounds;
    };
    let offset = display.visible_bounds().origin - display.bounds().origin;
    Bounds {
        origin: bounds.origin + offset,
        size: bounds.size,
    }
}
