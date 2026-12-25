#!/usr/bin/env bash
# 紹介のページの画像とストア風の画面写真を、vm-checks の撮影の VM (vm.sh run --staging。Ubuntu の GNOME の Wayland) で撮る
# (DEVELOPMENT.md「紹介とストアの画面を撮る」)。scripts/linux-vm-check.sh と同じく、配る形 (.deb) を VM に入れ、
# 流し手が VM の鍵を取り、撮影の状態からディスクに書かずに起こして、この同じスクリプトを --in-vm で呼ぶ。手元の画面と入力は使わない。
#   scripts/capture-linux-vm.sh <VM> [場面...]   VM は ubuntu-2404・ubuntu-2604、場面は intro・store (省くと両方)
# 先に just deb で .deb を作る。撮ったものは target/vm-captures/<VM>/<日時>-linux/shots/ に置く。
# 場面 (scripts/capture/linux-scenes.mjs) は VM の中で動き、撮るところで `shot <名前> <窓の題>` の行を出すので、
# ここで vm.sh screenshot --window で窓だけを撮り、撮れたら `ok` を返す
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
source "$ROOT/scripts/linux-vm-prepare.sh"

if [[ "${1:-}" == --in-vm ]]; then
	DEB=${2:?".deb"}
	ARCHIVE=${3:?"場面のアーカイブ"}
	shift 3
	connect_linux_vm

	scp_to "$DEB" mawok.deb
	scp_to "$ARCHIVE" mawok-capture.tar
	echo "== 配る形を入れる ($VM_NAME)"
	# xclip は、テキストウィンドウを開いたままクリップボードに日本語の文字を置くのに使う (linux-scenes.mjs の setClipboard)
	"${SSH[@]}" 'set -e
		sudo apt-get update -qq
		sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq ./mawok.deb xclip >/dev/null
		rm -rf ~/mawok && mkdir -p ~/mawok && tar -xf ~/mawok-capture.tar -C ~/mawok' </dev/null

	set_session_env
	# 撮影の VM には、窓を読む拡張が入っている。D-Bus に出るまで待つ
	for _ in $(seq 1 60); do
		"${SSH[@]}" 'busctl --user status org.yorozuya.VmChecks >/dev/null 2>&1' </dev/null && break
		sleep 2
	done

	SHOTS="$VM_OUT_DIR/shots"
	mkdir -p "$SHOTS"
	echo "== 場面を流す ($*)"
	coproc SCENES { "${SSH[@]}" "$SESSION_ENV; cd ~/mawok && node scripts/capture/linux-scenes.mjs $*" 2>&1; }
	# FIX: bash は coproc が終わると SCENES と SCENES_PID を消すので、始めた直後に控える (残りの出力と終了コードを読むため)
	scenes_pid=$SCENES_PID
	exec {scenes_out}<&"${SCENES[0]}" {scenes_in}>&"${SCENES[1]}"
	# 返事はサブシェルで書く。場面が先に終わっていたときの SIGPIPE を、このスクリプトが受けないようにするため
	reply() { (echo "$1" >&"$scenes_in") 2>/dev/null || true; }
	while IFS= read -r line <&"$scenes_out" || [[ -n "$line" ]]; do
		if [[ "$line" == "shot "* ]]; then
			read -r _ name title <<<"$line"
			if "$VM_SH" screenshot "$VM_NAME" "$SHOTS/$name.png" --window "$title"; then
				echo "shot $name"
				reply ok
			else
				reply fail
			fi
		else
			echo "$line"
		fi
	done
	code=0
	exec {scenes_in}>&-
	wait "$scenes_pid" || code=$?
	if [[ "$code" != 0 ]]; then "$VM_SH" screenshot "$VM_NAME" "$VM_OUT_DIR/failure.png" || true; fi
	"${SSH[@]}" 'cat ~/.local/share/com.amiiby.mawok.e2e/logs/Mawok.log 2>/dev/null' </dev/null >"$VM_OUT_DIR/Mawok.log" || true
	exit "$code"
fi

NAME=${1:?"VM の名前 (ubuntu-2404・ubuntu-2604)"}
shift
case "$NAME" in
ubuntu-2404 | ubuntu-2604) ;;
*)
	echo "撮影の VM は Ubuntu だけです: $NAME" >&2
	exit 2
	;;
esac
for scene in "$@"; do
	case "$scene" in
	intro | store) ;;
	*)
		echo "場面がありません: $scene (あるもの: intro・store)" >&2
		exit 2
		;;
	esac
done
find_linux_runner
find_deb

OUT="$ROOT/target/vm-captures/$NAME/$(date +%Y%m%d-%H%M%S)-linux"
pack_for_linux_vm mawok-capture.tar scripts/capture/linux-scenes.mjs scripts/capture/scene-data.mjs \
	scripts/capture/scene-settings.mjs packaging/linux/com.amiiby.mawok.desktop
echo "== $NAME の撮影の状態で撮ります (記録: $OUT)"
exec bash "$RUNNER" run "$NAME" --staging --minutes 30 --out "$OUT" -- bash "$ROOT/scripts/capture-linux-vm.sh" --in-vm "$DEB" "$ARCHIVE" "$@"
