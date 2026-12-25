# shellcheck shell=bash
# macOS の VM で流すスクリプト (macos-vm-check.sh・capture-macos-vm.sh) が読み込む、共通の手順。
# VM には Node も依存も無いので、ビルドと必要なファイルを手元で用意して送る

# VM の名前 (NAME) が、流せる macOS の VM か
check_macos_vm() {
	[[ -n "$NAME" ]] || { echo 'VM の名前が必要です' >&2; exit 2; }
	case "$NAME" in macos-27 | macos-26) ;; *) echo "知らない VM です: $NAME" >&2; exit 2;; esac
}

# vm-checks の流し手の場所を RUNNER に入れる
find_macos_runner() {
	RUNNER=${VM_CHECKS_HOME:-$HOME/.claude/skills/vm-checks}/scripts/macos/vm.sh
	[[ -f "$RUNNER" ]] || { echo "vm-checks の流し手がありません: $RUNNER" >&2; exit 1; }
}

# VM を起こす前に呼ぶ。ビルドと、ビルドがソースより新しいことの確かめ (git を使う) を、手元で済ませる (VM とビルドを同時に動かさない)
prepare_macos_vm() {
	cd "$ROOT"
	pnpm -C e2e install --frozen-lockfile --silent
	if [[ "$NO_BUILD" != 1 ]]; then bash scripts/bundle-macos.sh local; fi
	node --input-type=module -e "import { assertBuildIsCurrent } from './e2e/lib/macos-install.mjs'; try { await assertBuildIsCurrent(); } catch (e) { console.error(e.message); process.exit(1); }"
	mkdir -p "$OUT"
	ARCHIVE="$OUT/mawok-files.tar"
	APP_ARCHIVE="$OUT/mawok-app.tar"
	COPYFILE_DISABLE=1 tar -cf "$ARCHIVE" --exclude=e2e/screenshots --exclude='e2e/.macos*' e2e scripts/capture/macos-scenes.mjs scripts/capture/scene-data.mjs scripts/capture/scene-settings.mjs
	COPYFILE_DISABLE=1 tar -cf "$APP_ARCHIVE" -C target/bundle/local Mawok.app
}

# 送る tar は大きいので、途中で落ちても記録の置き場所に残さない。VM の用意の前に呼ぶ
drop_archives_on_exit() {
	trap 'rm -f "$VM_OUT_DIR"/mawok-{files,app}.tar' EXIT
}

# 用意したものを VM に送って展開する
put_macos_vm() {
	"$VM_SH" put "$VM_NAME" "$1" /Users/admin/mawok-files.tar
	"$VM_SH" put "$VM_NAME" "$2" /Users/admin/mawok-app.tar
	"$VM_SH" exec "$VM_NAME" bash -c 'set -e; mkdir -p ~/mawok; tar -xf ~/mawok-files.tar -C ~/mawok'
}

# VM の中の記録 (ホームからの相対パスを空白で区切って並べる。無いものは飛ばす) とアプリのログを、VM_OUT_DIR に持ち帰る
fetch_records() {
	"$VM_SH" exec "$VM_NAME" -i bash -s -- $1 <<'SH' || return 1
set -eu
mkdir -p ~/records
cd ~
for path in "$@"; do if [[ -e "$path" ]]; then cp -R "$path" ~/records/; fi; done
log=~/Library/Containers/com.amiiby.mawok/Data/Library/Logs/com.amiiby.mawok.e2e/Mawok.log
if [[ -e "$log" ]]; then cp "$log" ~/records/; fi
tar -cf ~/records.tar -C ~/records .
SH
	"$VM_SH" get "$VM_NAME" /Users/admin/records.tar "$VM_OUT_DIR/records.tar" || return 1
	tar -xf "$VM_OUT_DIR/records.tar" -C "$VM_OUT_DIR" || return 1
	rm -f "$VM_OUT_DIR/records.tar"
}
