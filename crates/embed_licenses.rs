// crates/app と crates/mobile の build.rs が読む、第三者のソフトウェアの一覧を埋め込む処理（docs/third-party-licenses.md）

/// 一覧（`target/third-party-licenses/<file>`）を OUT_DIR に写して、アプリに埋め込ませる。無ければ空にする（画面は読み込めないと出す）
pub fn embed(file: &str) {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    // ワークスペースの target-dir は target（.cargo/config.toml）
    let directory = manifest.join("../../target/third-party-licenses");
    // 無いファイルを見張ると、cargo は毎回 build.rs を流し直す。フォルダーを作って、それを見張る
    if std::fs::create_dir_all(&directory).is_ok() {
        println!("cargo:rerun-if-changed={}", directory.display());
    }
    let data = match std::fs::read(directory.join(file)) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => panic!("read license data: {error}"),
    };
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
        .join("third-party-licenses.json");
    if std::fs::read(&output).ok().as_deref() != Some(data.as_slice()) {
        std::fs::write(output, data).expect("write license data");
    }
}
