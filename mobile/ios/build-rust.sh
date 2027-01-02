#!/bin/bash
# crates/mobile を iPhone のライブラリにし、それを呼ぶ Swift のコードを Generated/ に作る。Xcode のビルドが呼ぶ
set -euo pipefail

cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"

case "$PLATFORM_NAME" in
iphoneos) target=aarch64-apple-ios ;;
iphonesimulator) target=aarch64-apple-ios-sim ;;
*)
	echo "error: unsupported platform: $PLATFORM_NAME" >&2
	exit 1
	;;
esac
if [ "$CONFIGURATION" = Debug ]; then profile=dev dir=debug; else profile=release dir=release; fi

# Xcode が渡す SDKROOT は iPhone のもの。Mac で動くもの（build.rs と uniffi-bindgen-swift）のリンクが失敗するので外す
unset SDKROOT
cargo build --locked -p mawok-mobile --lib --target "$target" --profile "$profile"
cargo build --locked -p mawok-mobile --features bindgen --bin uniffi-bindgen-swift

library="target/$target/$dir/libmawok_mobile.a"
generated=mobile/ios/Generated
mkdir -p "$generated/$PLATFORM_NAME"

# 中身が同じなら触らない。時刻だけ変わると、Xcode が Swift を毎回コンパイルし直す
install_if_changed() {
	cmp -s "$1" "$2" || cp "$1" "$2"
}
install_if_changed "$library" "$generated/$PLATFORM_NAME/libmawok_mobile.a"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# --module-name は、作られた Swift の import と同じ名前にする
target/debug/uniffi-bindgen-swift --swift-sources --headers --modulemap \
	--module-name mawok_mobileFFI --modulemap-filename module.modulemap "$library" "$work"
for file in mawok_mobile.swift mawok_mobileFFI.h module.modulemap; do
	install_if_changed "$work/$file" "$generated/$file"
done
