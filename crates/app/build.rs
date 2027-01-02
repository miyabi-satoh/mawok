#[path = "../embed_licenses.rs"]
mod embed_licenses;

// 第三者のソフトウェアの一覧は `just licenses` が作り、配る形を作るレシピが先に流す。
// Windows の実行ファイルには、MSVC のランタイムを静的にリンクし、アプリのアイコンをアイコンのリソース 1 として埋め込む。
// エクスプローラーとタスクバーが出し、GPUI もウィンドウのアイコンとして読む（gpui-fast-windows の `load_icon`。haruka の build.rs と同じ）
fn main() {
    embed_licenses::embed("app.json");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        // FIX: 既定の動的リンクでは vcruntime140.dll が要り、Visual C++ の再頒布可能パッケージが無い Windows では
        // 「VCRUNTIME140.dll が見つからない」で起動しない (素の Windows 10 の VM で起きた)。MSIX にも VCLibs への依存を書いていない。
        // VC ランタイムだけを静的にリンクし、OS に含まれる Universal CRT は動的のままにする
        static_vcruntime::metabuild();
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("LegalCopyright", "Copyright © 2026 amiiby");
        resource.set("ProductName", "Mawok");
        resource.set("FileDescription", "Mawok");
        resource.compile().expect("embed the app icon");
    }
}
