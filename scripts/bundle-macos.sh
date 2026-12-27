#!/usr/bin/env bash
# Mawok.app を作って署名する (docs/platform.md「macOS」)。haruka の bundle-macos.sh を写したもの。
# 配る版はユニバーサル (arm64 と x86_64 を lipo で束ねる) にする。どの版にも、サンドボックスの権限 (packaging/macos/Mawok.entitlements) と
# hardened runtime を付ける。出力は target/bundle/<版の種類>/Mawok.app。
#   local:        手元で動かす版 (just bundle・just macos-check-vm)。Apple Development の証明書で署名する (無ければ ad-hoc)。
#                 署名が同じなら、入れ直してもコンテナとフォルダーの許可 (ブックマーク) が続くため。
#                 ADR: この Mac の CPU の分だけを作る。両方を作るとビルドが倍かかり、もう片方はこの Mac でも VM でも動かないため。
#                 --universal を付けると両方を作る (Intel の runner が、配る形の x86_64 の側を動かすとき)
#   mas:          Mac App Store に出す版 (just release-mas)。Apple Distribution で署名し、プロファイルを埋め込む
#   developer-id: Store の外で配る版 (just release-mac)。Developer ID Application で署名する
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/version.sh

mode=${1:-local}
targets=(aarch64-apple-darwin x86_64-apple-darwin)
if [ "$mode" = local ]; then
    if [ "$#" -eq 2 ] && [ "$2" = --universal ]; then
        set -- local
    else
        # Rosetta のシェルでも、この Mac の CPU を答える
        if [ "$(/usr/sbin/sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then targets=(aarch64-apple-darwin); else targets=(x86_64-apple-darwin); fi
    fi
fi
if [ "$#" -gt 1 ] || { [ "$mode" != local ] && [ "$mode" != mas ] && [ "$mode" != developer-id ]; }; then
    echo "使い方: bash scripts/bundle-macos.sh [local [--universal]|mas|developer-id]" >&2
    exit 1
fi
# CFBundleIdentifier は旧版との互換のため維持する (ログイン項目・コンテナ・AppKit の窓の記録が結び付く)
bundle_id=com.amiiby.mawok
# 証明書とプロファイルの Team ID 
team=V6W6CVP93A
out=target/bundle/$mode
app=$out/Mawok.app
entitlements=packaging/macos/Mawok.entitlements
work=$(mktemp -d "${TMPDIR:-/tmp}/mawok-bundle.XXXXXX")
trap 'rm -rf "$work"' EXIT

# アプリのバージョン
version=$(app_version)
# 配る版のビルド番号は、作った時刻 (UTC) の <年月日>.<時分> (docs/platform.md「Mac 版の配布」)。
# 手元の版は版と同じ値
build_number=$version
if [ "$mode" != local ]; then
    build_number=$(date -u +%Y%m%d).$((10#$(date -u +%H%M)))
fi

find_identity() {
    security find-identity -v -p codesigning | sed -n "s/.*\"\($1: [^\"]*($team)\)\".*/\1/p" | sed -n '1p'
}
case "$mode" in
    local)
        identity=$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | sed -n '1p')
        identity=${identity:--}
        ;;
    mas)
        identity=$(find_identity 'Apple Distribution')
        if [ -z "$identity" ]; then echo "Team ID $team の Apple Distribution の証明書がありません (docs/platform.md「Mac 版の配布」)" >&2; exit 1; fi
        profile=${APPLE_PROVISIONING_PROFILE:-}
        if [ -z "$profile" ] || [ ! -f "$profile" ]; then echo 'APPLE_PROVISIONING_PROFILE に、Mac App Store Connect のプロビジョニングプロファイルのパスを入れてください' >&2; exit 1; fi
        # 別の App ID やチームのプロファイルだと、上げた後に断られて版番号を1つ無駄にするので、ビルドの前に確かめる
        security cms -D -i "$profile" > "$work/profile.plist"
        profile_id=$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$work/profile.plist")
        if [ "$profile_id" != "$team.$bundle_id" ]; then echo "プロファイルの App ID が $profile_id です ($team.$bundle_id のものが要ります)" >&2; exit 1; fi
        # プロファイルと結ぶ権限は、プロファイルを埋め込まない版に付けると起動できないので、Store の版のときだけ足す
        cp "$entitlements" "$work/entitlements.plist"
        entitlements=$work/entitlements.plist
        /usr/libexec/PlistBuddy -c "Add :com.apple.application-identifier string $team.$bundle_id" -c "Add :com.apple.developer.team-identifier string $team" "$entitlements"
        ;;
    developer-id)
        identity=$(find_identity 'Developer ID Application')
        if [ -z "$identity" ]; then echo "Team ID $team の Developer ID Application の証明書がありません (docs/platform.md「Mac 版の配布」)" >&2; exit 1; fi
        ;;
esac

node scripts/generate-rust-licenses.mjs
# 1回の cargo で全部を作る。仕上げの最適化 (lto・codegen-units = 1) は1つずつしか進まないので、分けて呼ぶとその分だけ長くかかる
cargo build --release --locked -p mawok-app "${targets[@]/#/--target=}"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
binaries=()
for target in "${targets[@]}"; do binaries+=("target/$target/release/mawok"); done
lipo -create "${binaries[@]}" -output "$app/Contents/MacOS/mawok"
archs=" $(lipo -archs "$app/Contents/MacOS/mawok") "
for target in "${targets[@]}"; do
    arch=${target%%-*}
    arch=${arch/aarch64/arm64}
    case "$archs" in *" $arch "*) ;; *) echo "$arch がありません" >&2; exit 1 ;; esac
done
cp crates/app/assets/icon.icns "$app/Contents/Resources/icon.icns"
category=
if [ "$mode" = mas ]; then
    cp "$profile" "$app/Contents/embedded.provisionprofile"
    # Mac App Store が求める (無いと上げるときに断られる)
    category='<key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>'
fi
# Info.plist の主な項目。
#   LSUIElement: メニューバーにだけ常駐し、Dock に出さない (設定などを開いている間は、アプリが Dock に出す。crates/app/src/windows.rs)
#   ITSAppUsesNonExemptEncryption: 外へつながず暗号を使わないので、App Store Connect で版を上げるたびに出る輸出規制の問いを省く
#   CFBundleLocalizations: アプリの日本語と英語を OS に伝え、OS が出す部品 (ファイルやフォルダーを選ぶ窓など) を同じ言語にする。訳す文字列が無いので lproj は置かない
#   LSMinimumSystemVersion: ログイン項目の SMAppService が要る macOS 13
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDevelopmentRegion</key><string>English</string>
  <key>CFBundleDisplayName</key><string>Mawok</string>
  <key>CFBundleExecutable</key><string>mawok</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleName</key><string>Mawok</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$build_number</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>ja</string></array>
  <key>NSHumanReadableCopyright</key><string>Copyright © 2026 amiiby</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSUIElement</key><true/>
  <key>ITSAppUsesNonExemptEncryption</key><false/>
  <key>NSHighResolutionCapable</key><true/>
  $category
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null
xattr -cr "$app"
# hardened runtime はどの版にも付ける (公証に要り、手元の版も配る版と同じ条件で動かす)。
# 時刻の印は、公証に出す Developer ID の版だけ Apple のサーバーから取る
timestamp=--timestamp=none
if [ "$mode" = developer-id ]; then timestamp=--timestamp; fi
codesign --force --options runtime "$timestamp" -s "$identity" --entitlements "$entitlements" "$app"
codesign --verify --strict "$app"
codesign -d --entitlements - --xml "$app" > "$work/signed-entitlements.plist"
for key in com.apple.security.app-sandbox com.apple.security.files.user-selected.read-write com.apple.security.files.bookmarks.app-scope; do
    [ "$(/usr/libexec/PlistBuddy -c "Print :$key" "$work/signed-entitlements.plist")" = true ] || { echo "署名に $key がありません" >&2; exit 1; }
done
if [ "$mode" = mas ]; then
    [ -f "$app/Contents/embedded.provisionprofile" ] || { echo 'プロファイルが埋め込まれていません' >&2; exit 1; }
    [ "$(/usr/libexec/PlistBuddy -c 'Print :com.apple.application-identifier' "$work/signed-entitlements.plist")" = "$team.$bundle_id" ] || { echo '署名の App ID が違います' >&2; exit 1; }
    [ "$(/usr/libexec/PlistBuddy -c 'Print :com.apple.developer.team-identifier' "$work/signed-entitlements.plist")" = "$team" ] || { echo '署名の Team ID が違います' >&2; exit 1; }
fi
echo "$identity で署名しました ($version ($build_number)・$(lipo -archs "$app/Contents/MacOS/mawok"))"
echo "$app"
