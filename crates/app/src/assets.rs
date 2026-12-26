//! 画面のアイコン。gpui-kit の既定のアイコンに、テキストウィンドウと設定で使う Lucide のアイコンを足す。
//! 足すのは使う分だけにする。全部を埋め込むと実行ファイルが 1 MiB ほど増えるため（gpui-kit-assets の README）
use std::borrow::Cow;

use gpui_kit::{AssetSource, Result, SharedString, assets::Assets};

gpui_kit::assets::icon_assets!(
    ExtraIcons,
    [
        Trash,
        Pin,
        TextQuote,
        SquarePen,
        Save,
        BookmarkPlus,
        AArrowDown,
        AArrowUp,
        ALargeSmall,
        Keyboard,
        Type,
        WandSparkles,
        RotateCcw,
        Eraser,
        GripVertical,
        ArrowRight,
        ArrowUp,
        ArrowDown,
        ArrowUpToLine,
        ArrowDownToLine,
        CircleQuestionMark,
        Power
    ]
);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = ExtraIcons.load(path)? {
            return Ok(Some(bytes));
        }
        Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(ExtraIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
