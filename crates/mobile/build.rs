// 第三者のソフトウェアの一覧（`target/third-party-licenses/mobile.json`）を OUT_DIR に写して、アプリに埋め込ませる。
// 無ければ空にする（画面は読み込めないと出す）。一覧は `just licenses-mobile` が作る（docs/third-party-licenses.md）
fn main() {
    let manifest = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let directory = manifest.join("../../target/third-party-licenses");
    // 無いファイルを見張ると、cargo は毎回この script を流し直す。フォルダーを作って、それを見張る
    if std::fs::create_dir_all(&directory).is_ok() {
        println!("cargo:rerun-if-changed={}", directory.display());
    }
    let data = match std::fs::read(directory.join("mobile.json")) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => panic!("read license data: {error}"),
    };
    let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap())
        .join("third-party-licenses.json");
    std::fs::write(output, data).expect("write license data");
}
