#!/usr/bin/env bash
# GPUI 版の紹介とストアの画面を、撮影用の状態の VM (2880x1800・2倍・日本語・ライト) の中で撮る (just capture-macos-vm)。
# VM は vm-checks の流し手 (vm.sh run --staging) が起こし、この同じスクリプトを --in-vm で呼ぶ。場面は scripts/capture/macos-scenes.mjs。
#
# 使い方: scripts/capture-macos-vm.sh <macos-27|macos-26> [--no-build] [intro|store ...]   (場面を省くと両方)
# 撮ったものは src-tauri/target/vm-captures/<VM>/<日時>-macos/shots/ に置く。紹介のサイトやストアへは写さない
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd)
source "$ROOT/scripts/macos-vm-prepare.sh"
if [[ "${1:-}" == --in-vm ]]; then
	# 送る tar は大きいので、途中で落ちても記録の置き場所に残さない
	trap 'rm -f "$VM_OUT_DIR"/mawok-{files,app}.tar' EXIT
	"$VM_SH" prepare "$VM_NAME" --node
	put_macos_vm "$2" "$3"
	shift 3
	"$VM_SH" exec "$VM_NAME" bash -c 'set -e; tar -xf ~/mawok-app.tar -C /Applications; codesign --verify --strict /Applications/Mawok.app'
	code=0
	"$VM_SH" exec "$VM_NAME" bash -c 'cd ~/mawok && MAWOK_E2E_GPUI=1 ~/bin/node scripts/capture/macos-scenes.mjs "$@"' bash "$@" || code=$?
	if [[ "$code" != 0 ]]; then "$VM_SH" screenshot "$VM_NAME" "$VM_OUT_DIR/failure.png" || true; fi
	fetch_records mawok/shots || { echo '撮ったものを持ち帰れませんでした' >&2; [[ "$code" != 0 ]] || code=1; }
	exit "$code"
fi
NAME=${1:-}; [[ -n "$NAME" ]] || { echo 'VM の名前が必要です' >&2; exit 2; }; shift
case "$NAME" in macos-27 | macos-26) ;; *) echo "知らない VM です: $NAME" >&2; exit 2;; esac
NO_BUILD=0
SCENES=()
for arg in "$@"; do case "$arg" in --no-build) NO_BUILD=1;; intro | store) SCENES+=("$arg");; *) echo "場面がありません: $arg (あるもの: intro・store)" >&2; exit 2;; esac; done
RUNNER=${VM_CHECKS_HOME:-$HOME/.claude/skills/vm-checks}/scripts/macos/vm.sh
[[ -f "$RUNNER" ]] || { echo "vm-checks の流し手がありません: $RUNNER" >&2; exit 1; }
OUT="$ROOT/src-tauri/target/vm-captures/$NAME/$(date +%Y%m%d-%H%M%S)-macos"
prepare_macos_vm
exec bash "$RUNNER" run "$NAME" --staging --minutes 30 --out "$OUT" -- bash "$ROOT/scripts/capture-macos-vm.sh" --in-vm "$ARCHIVE" "$APP_ARCHIVE" "${SCENES[@]}"
