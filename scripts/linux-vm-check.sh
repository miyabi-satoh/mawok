#!/usr/bin/env bash
# Linux の確認 (e2e/linux/*.test.mjs) を、配る形 (.deb) を入れた VM の中で流す (just linux-check-vm)。
# VM は vm-checks の流し手 (vm.sh run) が、VM の鍵を取り、共通のイメージ (ユーザー e2e。デスクトップに自動でログインし、
# ydotool・wl-clipboard・Node が入っている。アプリの依存は入っていない) をディスクに書かずに起こし、デスクトップのセッションが
# 立ってから、この同じスクリプトを --in-vm で呼ぶ。終わったら VM を止める。
#   scripts/linux-vm-check.sh arch-hyprland [テスト...]   Hyprland (Wayland)。.deb を展開し、依存は pacman で入れる (AUR と同じ依存)
#   scripts/linux-vm-check.sh ubuntu-2604 [テスト...]     GNOME 50 の Wayland。.deb を apt で入れる
#   scripts/linux-vm-check.sh ubuntu-2404 [テスト...]     GNOME 46 の Wayland と、Xorg のセッション (X11 の「常に最前面に表示」)
# 記録 (テストの出力・落ちた時点の画面・Mawok のログ・テキストウィンドウと設定の画面) は target/vm-checks/<VM>/<日時>/ に置く
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)

if [[ "${1:-}" == --in-vm ]]; then
	DEB=${2:?".deb"}
	ARCHIVE=${3:?"確かめの仕組みのアーカイブ"}
	shift 3
	TESTS=("$@")
	read -ra SSH_OPTS <<<"$VM_SSH_OPTS"
	SSH=(ssh "${SSH_OPTS[@]}" -p "$VM_SSH_PORT" "$VM_SSH_USER@$VM_SSH_HOST")
	scp_to() { scp -q "${SSH_OPTS[@]}" -P "$VM_SSH_PORT" "$1" "$VM_SSH_USER@$VM_SSH_HOST:$2"; }

	scp_to "$DEB" mawok.deb
	scp_to "$ARCHIVE" mawok-checks.tar
	# 日本語入力の確認 (ime) を流すときだけ、日本語入力を入れる。共通のイメージには入れず、ほかの確認の環境を変えない
	IME_PACKAGES=()
	if [[ ${#TESTS[@]} -eq 0 || " ${TESTS[*]} " == *" ime "* ]]; then
		case "$VM_NAME" in
		arch-hyprland) IME_PACKAGES=(fcitx5 fcitx5-mozc) ;;
		*) IME_PACKAGES=(ibus-mozc) ;;
		esac
	fi
	echo "== 配る形を入れる ($VM_NAME)"
	case "$VM_NAME" in
	arch-hyprland)
		# AUR の PKGBUILD.in と同じ依存。vulkan-driver は仮の名前なので、ソフトウェアで描く lavapipe を選ぶ
		"${SSH[@]}" 'set -e
			mkdir -p ~/mawok-src && tar -xf ~/mawok-checks.tar -C ~/mawok-src packaging/aur/PKGBUILD.in
			deps=$(sed -n "s/^depends=(\(.*\))/\1/p" ~/mawok-src/packaging/aur/PKGBUILD.in | tr -d "'\''" | sed "s/vulkan-driver/vulkan-swrast/")
			sudo pacman -Sy --needed --noconfirm $deps '"${IME_PACKAGES[*]}"' >/dev/null
			rm -rf /tmp/mawok-deb && mkdir /tmp/mawok-deb && cd /tmp/mawok-deb && bsdtar -xf ~/mawok.deb
			sudo tar -xf data.tar.* -C /' </dev/null
		;;
	*)
		# Xorg のセッションで窓の状態を読む xprop (x11-utils) と、クリップボードを読む xclip も入れる
		"${SSH[@]}" 'set -e
			sudo apt-get update -qq
			sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq ./mawok.deb x11-utils xclip '"${IME_PACKAGES[*]}"' >/dev/null' </dev/null
		;;
	esac
	"${SSH[@]}" 'test -x /usr/bin/mawok && ldd /usr/bin/mawok | (! grep "not found")' </dev/null
	"${SSH[@]}" 'rm -rf ~/mawok && mkdir -p ~/mawok && tar -xf ~/mawok-checks.tar -C ~/mawok' </dev/null

	# ssh からはデスクトップのセッションの環境が無いので、systemd に渡っているものを足してから動かす。
	# systemd のユーザーの環境は、ログインし直しても前のセッションの値が残るので、Xorg のセッションでは Wayland の値を外す
	SESSION_ENV='eval "$(systemctl --user show-environment | grep -E "^(WAYLAND_DISPLAY|DISPLAY|DBUS_SESSION_BUS_ADDRESS|XDG_RUNTIME_DIR|XDG_SESSION_TYPE|XDG_CURRENT_DESKTOP|XAUTHORITY|HYPRLAND_INSTANCE_SIGNATURE)=" | sed "s/^/export /")"; [[ -n "${XAUTHORITY:-}" ]] || export XAUTHORITY=$(ls /run/user/$(id -u)/.mutter-Xwaylandauth.* 2>/dev/null | head -1); [[ "${XDG_SESSION_TYPE:-}" != x11 ]] || unset WAYLAND_DISPLAY'

	# GNOME のセッションが立ち上がり、窓を読む拡張が D-Bus に出るまで待つ。$1 はセッションの種類 (wayland・x11)
	wait_gnome() {
		for _ in $(seq 1 100); do
			if "${SSH[@]}" "systemctl --user is-active -q graphical-session.target && systemctl --user show-environment | grep -q '^XDG_SESSION_TYPE=$1' && busctl --user status org.yorozuya.VmChecks >/dev/null 2>&1" </dev/null 2>/dev/null; then
				sleep 5
				return 0
			fi
			sleep 3
		done
		echo "GNOME の $1 のセッションと窓を読む拡張を待ちきれませんでした" >&2
		return 1
	}

	# テストを流し、落ちた時点の記録と Mawok のログを持ち帰り、テキストウィンドウと設定の画面を撮る
	run_checks() {
		local label=$1 code=0 test
		echo "== $VM_NAME ($label) で確認を流す"
		# ログインし直した直後の Xorg は、ydotool の仮想のキーボードから届く最初のキーを落とす (GNOME 46 で、1つ目のテストの
		# ホットキーが届かなかった)。害のない Shift を1回打っておく
		# ログインの後に開いたままのアクティビティの画面は、e2e/lib/linux-gnome.mjs の preflight が D-Bus で閉じる
		"${SSH[@]}" 'export YDOTOOL_SOCKET=/run/user/$(id -u)/.ydotool_socket; ydotool key 42:1 42:0; sleep 1' </dev/null || true
		# transparent は VM の外から見るので (下の check_transparent)、中で流すテストには渡さない
		local inside=()
		for test in "${TESTS[@]}"; do [[ "$test" == transparent ]] || inside+=("$test"); done
		if [[ ${#TESTS[@]} -eq 0 || ${#inside[@]} -gt 0 ]]; then
			"${SSH[@]}" "$SESSION_ENV; cd ~/mawok/e2e && MAWOK_E2E_DEPS_COPIED=1 node linux-run.mjs ${inside[*]:-}" </dev/null || code=$?
		fi
		mkdir -p "$VM_OUT_DIR/$label"
		"${SSH[@]}" 'cd ~/mawok/e2e/screenshots/linux-failures 2>/dev/null && tar -c . || tar -c -T /dev/null' </dev/null | tar -x -C "$VM_OUT_DIR/$label"
		"${SSH[@]}" 'cat ~/.local/share/com.amiiby.mawok.e2e/logs/Mawok.log 2>/dev/null' </dev/null >"$VM_OUT_DIR/$label/Mawok.log" || true
		# 撮影は、設定を残したまま (日本語) 起動し直して、テキストウィンドウと設定の窓を出す
		"${SSH[@]}" "$SESSION_ENV; pkill -x mawok; sleep 1; MAWOK_PROFILE=e2e setsid /usr/bin/mawok --toggle >/dev/null 2>&1 </dev/null & sleep 6" </dev/null || true
		"$VM_SH" screenshot "$VM_NAME" "$VM_OUT_DIR/$label/text-window.png" || true
		"${SSH[@]}" "$SESSION_ENV; cd ~/mawok/e2e && node --input-type=module -e \"const m = await import('./lib/linux.mjs'); await m.ensureSessionEnv(); await m.pressTrayItem('設定…')\"; sleep 4" </dev/null || true
		"$VM_SH" screenshot "$VM_NAME" "$VM_OUT_DIR/$label/settings.png" || true
		"${SSH[@]}" 'pkill -x mawok' </dev/null || true
		if [[ ${#TESTS[@]} -eq 0 || " ${TESTS[*]} " == *" transparent "* ]]; then
			check_transparent "$VM_OUT_DIR/$label" || code=1
		fi
		return "$code"
	}

	# テキストウィンドウの背景が背後と混ざって描かれるかを、画素で見る (e2e/lib/transparency.mjs)。GNOME の Wayland では
	# VM の中から画面を撮れないので、画面を VM の外から撮る。不透明で出す→キーで透かす→隠す、の順に3枚撮る
	check_transparent() {
		local out=$1 step code=0
		echo '== テキストウィンドウの背景の透過を見る'
		in_vm() {
			"${SSH[@]}" "$SESSION_ENV; cd ~/mawok/e2e && node --input-type=module -e \"const m = await import('./lib/linux.mjs'); await m.ensureSessionEnv(); $1\" && sleep 2" </dev/null
		}
		shots() {
			for step in opaque transparent hidden; do
				case "$step" in
				opaque) in_vm "await m.launchApp({ theme: 'light', textWindowOpacity: 40 }); m.launchDirect(['--toggle']); await m.waitDraftVisible(true)" || return 1 ;;
				transparent) in_vm "await m.pressKeys(m.KEY.ctrl, m.KEY.shift, m.KEY.o)" || return 1 ;;
				hidden) in_vm "await m.pressKeys(m.KEY.esc); await m.waitDraftVisible(false)" || return 1 ;;
				esac
				"$VM_SH" screenshot "$VM_NAME" "$out/transparent-$step.png" || return 1
			done
		}
		# Hyprland は透ける窓の後ろをぼかす (decoration:blur)。ぼかすと背後の模様の所が隠したときの画面と合わず、
		# 混ざり方を画素で比べられないので、撮る間だけ切り、設定を読み直して戻す。設定は Lua なので、hyprctl keyword は
		# 効かず、hyprctl eval で変える (e2e/lib/linux-hyprland.mjs の setKeyboardLayout と同じ)
		local hyprland=0
		if [[ "$VM_NAME" == arch-hyprland ]]; then
			hyprland=1
			"${SSH[@]}" "$SESSION_ENV; [[ \$(hyprctl eval 'hl.config({ decoration = { blur = { enabled = false } } })') == ok ]]" </dev/null || code=1
		fi
		[[ "$code" != 0 ]] || shots || code=1
		if [[ "$hyprland" == 1 ]]; then
			"${SSH[@]}" "$SESSION_ENV; hyprctl reload >/dev/null" </dev/null || code=1
		fi
		in_vm "await m.quitMawok(); await m.writeTestSettings()" || code=1
		[[ "$code" == 0 ]] || return 1
		node "$ROOT/e2e/lib/transparency.mjs" "$out"/transparent-{opaque,transparent,hidden}.png 40 || code=1
		return "$code"
	}

	if [[ "$VM_NAME" == ubuntu-* ]]; then
		# 窓はアクセシビリティ (AT-SPI) に出ないので、窓とフォーカスは vm-checks の GNOME の拡張で読む
		# (e2e/lib/linux-gnome.mjs)。拡張はログインし直すと読み込まれるので、GDM を起こし直す
		"${SSH[@]}" 'set -e
			ext=~/.local/share/gnome-shell/extensions/vm-checks@yorozuya
			rm -rf "$ext" && mkdir -p "$(dirname "$ext")" && cp -r ~/mawok/gnome-extension/vm-checks@yorozuya "$ext"
			export XDG_RUNTIME_DIR=/run/user/$(id -u) DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/$(id -u)/bus
			gsettings set org.gnome.shell enabled-extensions "[\"vm-checks@yorozuya\"]"
			gsettings set org.gnome.shell disable-user-extensions false
			sudo systemctl restart gdm3' </dev/null
		sleep 10
		wait_gnome wayland
	fi

	code=0
	run_checks wayland || code=$?

	if [[ "$VM_NAME" == ubuntu-2404 ]]; then
		# ログインのセッションを Xorg に替え、GDM を起こし直して、もう一度流す (Xorg のセッションは GNOME 49 まで)
		"${SSH[@]}" 'sudo sed -i "s/^\[daemon\]$/[daemon]\nDefaultSession=ubuntu-xorg.desktop/" /etc/gdm3/custom.conf &&
			sudo busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User$(id -u) org.freedesktop.Accounts.User SetXSession s ubuntu-xorg &&
			{ sudo busctl call org.freedesktop.Accounts /org/freedesktop/Accounts/User$(id -u) org.freedesktop.Accounts.User SetSession s ubuntu-xorg || true; } &&
			sudo systemctl restart gdm3' </dev/null
		sleep 10
		if wait_gnome x11; then run_checks x11 || code=$?; else code=1; fi
	fi
	exit "$code"
fi

NAME=${1:?"VM の名前 (arch-hyprland・ubuntu-2404・ubuntu-2604)"}
shift
case "$NAME" in
arch-hyprland | ubuntu-2404 | ubuntu-2604) ;;
*)
	echo "知らない VM です: $NAME" >&2
	exit 2
	;;
esac
RUNNER=${VM_CHECKS_HOME:-$HOME/.claude/skills/vm-checks}/scripts/linux/vm.sh
if [[ ! -f "$RUNNER" ]]; then
	echo "vm-checks の流し手がありません: $RUNNER (VM_CHECKS_HOME で場所を変えられます)" >&2
	exit 1
fi

cd "$ROOT"
VERSION=$(cargo metadata --no-deps --format-version 1 | python3 -c 'import json, sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "mawok-app"))')
DEB="$ROOT/target/deb/Mawok_${VERSION}_amd64.deb"
if [[ ! -f "$DEB" ]]; then
	echo "$DEB がありません。just deb で作ってください" >&2
	exit 1
fi
# VM の中には pnpm が無いので、手元で入れた e2e/node_modules を写す
pnpm -C e2e install --frozen-lockfile --silent

OUT="$ROOT/target/vm-checks/$NAME/$(date +%Y%m%d-%H%M%S)-linux"
mkdir -p "$OUT"
ARCHIVE="$OUT/mawok-checks.tar"
tar -c -f "$ARCHIVE" --exclude=e2e/screenshots --exclude='e2e/.*backup*' \
	e2e packaging/linux/com.amiiby.mawok.desktop packaging/aur/PKGBUILD.in \
	-C "$(dirname "$RUNNER")" gnome-extension
echo "== $DEB を $NAME で確かめます (記録: $OUT)"
exec bash "$RUNNER" run "$NAME" --minutes 45 --out "$OUT" -- bash "$ROOT/scripts/linux-vm-check.sh" --in-vm "$DEB" "$ARCHIVE" "$@"
