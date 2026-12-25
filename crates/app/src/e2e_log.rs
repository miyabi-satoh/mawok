//! macOS の確認（e2e/）のときだけ働かせる記録（key_log.rs・view_log.rs）で、同じようにすること。
use objc2::runtime::AnyObject;

/// 環境変数 `env` に `1` を入れて起動したか
pub fn requested(env: &str) -> bool {
    std::env::var_os(env).is_some_and(|value| value == "1")
}

/// ブロックを、アプリの終了まで持ち続ける
pub fn leak<F: ?Sized>(block: block2::RcBlock<F>) -> *mut AnyObject {
    block2::RcBlock::into_raw(block).cast()
}
