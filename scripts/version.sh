# shellcheck shell=bash
# アプリのバージョン (crates/app/Cargo.toml) を出す。bash のスクリプトと just のレシピが読み込み、リポジトリの根で呼ぶ
app_version() {
	sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | sed -n '1p'
}
