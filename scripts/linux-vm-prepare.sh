# shellcheck shell=bash
# Linux の VM で流すスクリプト (linux-vm-check.sh・capture-linux-vm.sh) が読み込む、共通の手順

# --- VM の中で流す側 (流し手が --in-vm で呼ぶ) ---

# VM につなぐ ssh (SSH) と、ファイルを送る scp_to を用意する。つなぐ先 (VM_SSH_*) は流し手が渡す
connect_linux_vm() {
	read -ra SSH_OPTS <<<"$VM_SSH_OPTS"
	SSH=(ssh "${SSH_OPTS[@]}" -p "$VM_SSH_PORT" "$VM_SSH_USER@$VM_SSH_HOST")
	scp_to() { scp -q "${SSH_OPTS[@]}" -P "$VM_SSH_PORT" "$1" "$VM_SSH_USER@$VM_SSH_HOST:$2"; }
}

# ssh にはデスクトップのセッションの環境が無いので、systemd に渡っているものを足すコマンドを SESSION_ENV に入れる。
# $1 は、ほかにも足す環境変数の名前
set_session_env() {
	SESSION_ENV='eval "$(systemctl --user show-environment | grep -E "^(WAYLAND_DISPLAY|DISPLAY|DBUS_SESSION_BUS_ADDRESS|XDG_RUNTIME_DIR|XDG_SESSION_TYPE|XDG_CURRENT_DESKTOP|XAUTHORITY'"${1:+|$1}"')=" | sed "s/^/export /")"; [[ -n "${XAUTHORITY:-}" ]] || export XAUTHORITY=$(ls /run/user/$(id -u)/.mutter-Xwaylandauth.* 2>/dev/null | head -1)'
}

# --- VM を起こす前に呼ぶ側 ---

# vm-checks の流し手の場所を RUNNER に入れる
find_linux_runner() {
	RUNNER=${VM_CHECKS_HOME:-$HOME/.claude/skills/vm-checks}/scripts/linux/vm.sh
	if [[ ! -f "$RUNNER" ]]; then
		echo "vm-checks の流し手がありません: $RUNNER (VM_CHECKS_HOME で場所を変えられます)" >&2
		exit 1
	fi
}

# リポジトリの根に移り、入れる .deb の場所を DEB に入れる
find_deb() {
	cd "$ROOT"
	source scripts/version.sh
	VERSION=$(app_version)
	DEB="$ROOT/target/deb/Mawok_${VERSION}_amd64.deb"
	if [[ ! -f "$DEB" ]]; then
		echo "$DEB がありません。just deb で作ってください" >&2
		exit 1
	fi
	node scripts/check-build-current.mjs linux "$DEB"
}

# e2e と $2 から後のもの (tar の引数) を、$OUT の $1 に固めて、その場所を ARCHIVE に入れる
pack_for_linux_vm() {
	# VM の中には pnpm が無いので、手元で入れた e2e/node_modules を写す
	pnpm -C e2e install --frozen-lockfile --silent
	mkdir -p "$OUT"
	ARCHIVE="$OUT/$1"
	shift
	tar -c -f "$ARCHIVE" --exclude=e2e/screenshots --exclude='e2e/.*backup*' e2e "$@"
}
