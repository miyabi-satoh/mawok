// 第三者のソフトウェアの一覧（`target/third-party-licenses/app.json`）を OUT_DIR に写して、アプリに埋め込ませる。
// 無ければ空にする（窓は読み込めないと出す）。一覧は `just gpui-licenses` が作り、配る形を作るレシピが先に流す。
// Windows の実行ファイルには、MSVC のランタイムを静的にリンクし、アプリのアイコンをアイコンのリソース 1 として埋め込む。
// エクスプローラーとタスクバーが出し、GPUI もウィンドウのアイコンとして読む（gpui-fast-windows の `load_icon`。haruka の build.rs と同じ）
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
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        // FIX: 既定の動的リンクでは vcruntime140.dll が要り、Visual C++ の再頒布可能パッケージが無い Windows では
        // 「VCRUNTIME140.dll が見つからない」で起動しない (素の Windows 10 の VM で起きた)。MSIX にも VCLibs への依存を書いていない。
        // VC ランタイムだけを静的にリンクし、OS に含まれる Universal CRT は動的のままにする (Tauri 版の tauri-build と同じ)
        static_vcruntime::metabuild();
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("LegalCopyright", "Copyright © 2026 amiiby");
        resource.set("ProductName", "Mawok");
        resource.set("FileDescription", "Mawok");
        resource.compile().expect("embed the app icon");
    }
}
