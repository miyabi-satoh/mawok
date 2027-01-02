#[path = "../embed_licenses.rs"]
mod embed_licenses;

// 第三者のソフトウェアの一覧は `just licenses-mobile` が作る
fn main() {
    embed_licenses::embed("mobile.json");
}
