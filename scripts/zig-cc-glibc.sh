#!/usr/bin/env bash
# 古い glibc (Ubuntu 24.04 の 2.39) で動く GPUI 版の実行ファイルを、新しい glibc の機 (Arch) で組むためのリンカー (haruka の同名のスクリプトを写したもの)。
# zig cc は、決めた版の glibc の記号に向けてリンクする。rustc が渡す引数のうち、zig cc が知らないものは落とす。just gpui-deb が使う
args=()
for arg in "$@"; do
	case "$arg" in
	--target=* | -Wl,--no-undefined-version | -fuse-ld=lld) ;;
	*) args+=("$arg") ;;
	esac
done
# mise で入れた zig は、版を決めていないと shim が動かないので、入っている最新を使う
if zig version >/dev/null 2>&1; then
	zig=(zig)
else
	zig=(mise x zig@latest -- zig)
fi
exec "${zig[@]}" cc -target "x86_64-linux-gnu.${MAWOK_GLIBC:-2.39}" "${args[@]}"
