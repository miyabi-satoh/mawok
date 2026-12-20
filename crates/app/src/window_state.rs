//! Windows のウィンドウ（テキスト・設定・使い方・第三者のソフトウェア）の位置と大きさを、デバイスの手元に保存する。
use gpui_kit::{App, Bounds, Pixels, point, px, size};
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

/// 保存した位置と大きさを、窓を作るときに渡す形にする
pub fn restore(path: &Path, min: (f32, f32), cx: &App) -> Option<Bounds<Pixels>> {
    load(path, size(px(min.0), px(min.1))).map(|bounds| to_workspace(bounds, cx))
}

/// 読めない・最小より小さい記録は使わない
fn load(path: &Path, min: gpui_kit::Size<Pixels>) -> Option<Bounds<Pixels>> {
    let record: Record = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if ![record.x, record.y, record.width, record.height]
        .iter()
        .all(|v| v.is_finite())
        || record.width < f32::from(min.width)
        || record.height < f32::from(min.height)
    {
        return None;
    }
    Some(Bounds {
        origin: point(px(record.x), px(record.y)),
        size: size(px(record.width), px(record.height)),
    })
}

/// 保存した位置（画面の座標）を、gpui-fast が窓を作るときに読む作業領域の座標に直す。
// FIX: gpui-fast は作った窓に SetWindowPlacement で位置を渡す。ツールウィンドウにする前なので、Windows はその値を
// 作業領域（タスクバーを除いた所）の座標として読む。保存するときはツールウィンドウになっていて、GetWindowPlacement は
// 画面の座標を返すので、そのまま渡すと、タスクバーが上か左にあるときに、出すたびにその幅だけずれる
fn to_workspace(bounds: Bounds<Pixels>, cx: &App) -> Bounds<Pixels> {
    let Some(display) = cx
        .displays()
        .into_iter()
        .find(|display| display.bounds().contains(&bounds.origin))
    else {
        return bounds;
    };
    let offset = display.visible_bounds().origin - display.bounds().origin;
    Bounds {
        origin: bounds.origin - offset,
        size: bounds.size,
    }
}
