#!/usr/bin/env bash
# macOS の確認 (e2e/macos/*.test.mjs) を、配る形 (Mawok.app) を入れた VM の中で流す (just macos-check-vm)。
# VM は vm-checks の流し手 (vm.sh run) が、VM の鍵を取り、きれいな状態の VM を複製して起こし、デスクトップのセッションが立ってから、
# この同じスクリプトを --in-vm で呼ぶ。終わったら複製を消す。キーとマウスと画面は VM の中のものを使うので、手元の作業とぶつからない。
#
# 使い方: scripts/macos-vm-check.sh <macos-27|macos-26> [--no-build] [テスト...]
# テストは macos-run.mjs の引数 (例: draft tray。省くと全部)。結果と失敗時の画面・アプリのログは target/vm-checks/ に残す
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
source "$ROOT/scripts/macos-vm-prepare.sh"
if [[ "${1:-}" == --in-vm ]]; then
	# 送る tar は大きいので、途中で落ちても記録の置き場所に残さない
	trap 'rm -f "$VM_OUT_DIR"/mawok-{files,app}.tar' EXIT
	# テストは、システム設定と Dock の日本語の文を読み、日本語入力で打つ。画面の右上に出る通知 (ログイン項目の追加など) は、クリックを受けてしまう
	"$VM_SH" prepare "$VM_NAME" --japanese --no-notifications --node
	put_macos_vm "$2" "$3"
	shift 3
	"$VM_SH" exec "$VM_NAME" -i bash -s <<'SH'
set -eu
bundle=~/mawok/target/bundle/local
mkdir -p "$bundle"
tar -xf ~/mawok-app.tar -C "$bundle"
codesign --verify --strict "$bundle/Mawok.app"
# テストは、Finder で選ばれているファイルを、リスト表示の行から読む (既定はアイコン表示)
defaults write com.apple.finder FXPreferredViewStyle Nlsv
defaults write -g AppleShowAllExtensions -bool true
killall Finder
# 落ちたときのダイアログが前面に残ると、続くテストの操作が届かない
defaults write com.apple.CrashReporter DialogType none
# ログイン項目のテストは、システム設定が開いていない所から始める
killall 'System Settings' 2>/dev/null || true
SH
	code=0
	"$VM_SH" exec "$VM_NAME" bash -c 'cd ~/mawok/e2e && MAWOK_E2E_DEPS_COPIED=1 ~/bin/node macos-run.mjs "$@"' bash "$@" || code=$?
	# 記録を持ち帰れなくても、テストの終了コードを残す
	fetch_records 'mawok/e2e/screenshots/macos-failures mawok/e2e/screenshots/macos-font-size mawok/e2e/screenshots/macos-transparent' || echo '記録を持ち帰れませんでした' >&2
	exit "$code"
fi
NAME=${1:-}; [[ -n "$NAME" ]] || { echo 'VM の名前が必要です' >&2; exit 2; }; shift
case "$NAME" in macos-27 | macos-26) ;; *) echo "知らない VM です: $NAME" >&2; exit 2;; esac
NO_BUILD=0
TESTS=()
for arg in "$@"; do case "$arg" in --no-build) NO_BUILD=1;; -*) echo "知らないオプションです: $arg" >&2; exit 2;; *) TESTS+=("$arg");; esac; done
RUNNER=${VM_CHECKS_HOME:-$HOME/.claude/skills/vm-checks}/scripts/macos/vm.sh
[[ -f "$RUNNER" ]] || { echo "vm-checks の流し手がありません: $RUNNER" >&2; exit 1; }
OUT="$ROOT/target/vm-checks/$NAME/$(date +%Y%m%d-%H%M%S)-macos"
prepare_macos_vm
exec bash "$RUNNER" run "$NAME" --minutes 60 --out "$OUT" -- bash "$ROOT/scripts/macos-vm-check.sh" --in-vm "$ARCHIVE" "$APP_ARCHIVE" "${TESTS[@]}"
