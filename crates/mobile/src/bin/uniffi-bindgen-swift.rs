//! iPhone のアプリが呼ぶ Swift のコードを、ビルドしたライブラリから作る（mobile/ios/build-rust.sh が動かす）
fn main() {
    uniffi::uniffi_bindgen_swift()
}
