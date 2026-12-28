//! Windows のウィンドウ（テキスト・設定・使い方・第三者のソフトウェア）の位置と大きさを、デバイスの手元に保存する。
use gpui_kit::{App, Bounds, DisplayId, Pixels, PlatformDisplay, Window, point, px, size};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize)]
struct Record {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    /// 出していたディスプレイ（GPUI の UUID）
    #[serde(default)]
    display: Option<String>,
}

fn display_id(display: &dyn PlatformDisplay) -> Option<String> {
    display.uuid().ok().map(|id| id.to_string())
}

/// `bounds` は、`window` の画面の座標での位置と大きさ
pub fn save(path: &Path, window: &Window, bounds: Bounds<Pixels>, cx: &App) {
    let record = Record {
        x: bounds.origin.x.into(),
        y: bounds.origin.y.into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
        display: crate::platform::display_of(window, cx)
            .and_then(|display| display_id(display.as_ref())),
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

/// 保存した位置と大きさと、それを出すディスプレイ。ディスプレイを渡さないと、GPUI は主ディスプレイに無い位置を捨て、
/// 大きさも自分の既定にする。保存したディスプレイが今は無ければ、大きさを保って主ディスプレイの中央に出す
pub fn restore(
    path: &Path,
    min: (f32, f32),
    cx: &App,
) -> Option<(Bounds<Pixels>, Option<DisplayId>)> {
    let (saved, shown_on) = read(path, min)?;
    let center = saved.center();
    // 拡大率の違うディスプレイが並ぶと、GPUI の座標が重なり、1つの位置が2つのディスプレイに入ることがある。
    // そのときは、出していたディスプレイを選ぶ
    let display = cx
        .displays()
        .into_iter()
        .filter(|display| display.bounds().contains(&center))
        .min_by_key(|display| display_id(display.as_ref()) != shown_on);
    Some(match display {
        Some(display) => (saved, Some(display.id())),
        None => (Bounds::centered(None, saved.size, cx), None),
    })
}

/// 保存した位置と大きさ（画面の座標）と、出していたディスプレイ。読めない・最小より小さい記録は使わない
fn read(path: &Path, min: (f32, f32)) -> Option<(Bounds<Pixels>, Option<String>)> {
    let record: Record = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    if ![record.x, record.y, record.width, record.height]
        .iter()
        .all(|v| v.is_finite())
        || record.width < min.0
        || record.height < min.1
    {
        return None;
    }
    let bounds = Bounds {
        origin: point(px(record.x), px(record.y)),
        size: size(px(record.width), px(record.height)),
    };
    Some((bounds, record.display))
}

/// 窓の位置と大きさを、画面の座標で返す（窓を作るときに渡す座標）。
// FIX: GPUI は位置を GetWindowPlacement から読み、ツールウィンドウでない窓には、Windows が作業領域（タスクバーを除いた所）の
// 座標を返す。そのまま渡すと、タスクバーが上か左にあるときに、出すたびにその幅だけずれる
pub fn screen_bounds(window: &Window, cx: &App) -> Bounds<Pixels> {
    let bounds = window.window_bounds().get_bounds();
    let Some(display) = crate::platform::display_of(window, cx) else {
        return bounds;
    };
    let offset = display.visible_bounds().origin - display.bounds().origin;
    Bounds {
        origin: bounds.origin + offset,
        size: bounds.size,
    }
}
