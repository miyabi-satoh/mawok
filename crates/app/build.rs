// 第三者のソフトウェアの一覧（`target/third-party-licenses/app.json`）を OUT_DIR に写して、アプリに埋め込ませる。
// 無ければ空にする（窓は読み込めないと出す）。GPUI 版の依存の一覧を作るのはフェーズ 5（配布）の作業
fn main() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // ワークスペースの target-dir は src-tauri/target（.cargo/config.toml）
    let directory = manifest.join("../../src-tauri/target/third-party-licenses");
    // 無いファイルを見張ると、cargo は毎回この script を流し直す。フォルダーを作って、それを見張る
    if std::fs::create_dir_all(&directory).is_ok() {
        println!("cargo:rerun-if-changed={}", directory.display());
    }
    let source = directory.join("app.json");
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
        .join("third-party-licenses.json");
    let data = match std::fs::read(source) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => panic!("read license data: {error}"),
    };
    if std::fs::read(&output).ok().as_deref() != Some(data.as_slice()) {
        std::fs::write(output, data).expect("write license data");
    }
}
