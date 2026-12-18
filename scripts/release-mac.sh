#!/usr/bin/env bash
# 配る Mac 版を作る (docs/platform.md「Mac 版の配布」)。
#   mas [--no-upload]:            Mac App Store 向けに署名した .app を pkg にし、App Store Connect に上げる。--no-upload は pkg までにする。
#                                 pkg は target/release-mas/<版>/ に置く
#   developer-id [--no-notarize]: Developer ID で署名し、公証して綴じてから DMG にする。--no-notarize は公証を飛ばす (Gatekeeper は通らない)。
#                                 DMG は target/release-mac/<版>/ に置く
# 公証とアップロードの認証情報は、キーチェーンの項目 (just mac-credentials で入れる)
set -euo pipefail
cd "$(dirname "$0")/.."

# アプリ用パスワードはどのアプリでも使えるので、項目をアプリ間で共有する (ほかのアプリと共有する)
service=com.amiiby.apple-app-password
team=V6W6CVP93A

mode=${1:-}
shift || true
send=true
for arg in "$@"; do
    case "$mode:$arg" in
        mas:--no-upload | developer-id:--no-notarize) send=false ;;
        *) echo "不明な引数: $arg" >&2; exit 1 ;;
    esac
done
if [ "$mode" != mas ] && [ "$mode" != developer-id ] && [ "$mode" != store-credentials ]; then
    echo "使い方: bash scripts/release-mac.sh mas [--no-upload] | developer-id [--no-notarize]" >&2
    exit 1
fi

# 登録してある Apple Account (同じ service の汎用パスワードの項目のアカウント)。dump-keychain は値を出さず、属性だけを読む。
# 検索の対象のキーチェーンが複数あると同じ項目が重なって出るので、まとめる
apple_accounts() {
    security dump-keychain | awk -v svce="\"svce\"<blob>=\"$service\"" '
        function flush() { if (genp && match_svce && acct != "") print acct }
        function reset() { genp = 0; match_svce = 0; acct = "" }
        /^keychain: / { flush(); reset(); next }
        /^class: / { flush(); reset(); genp = ($0 ~ /^class: "genp"/); next }
        index($0, svce) { match_svce = 1 }
        /^ *"acct"<blob>="/ { acct = $0; sub(/^ *"acct"<blob>="/, "", acct); sub(/"$/, "", acct) }
        END { flush() }' | sort -u
}

if [ "$mode" = store-credentials ]; then
    if [ ! -t 0 ]; then echo '認証情報の登録は端末から実行してください' >&2; exit 1; fi
    read -r -p 'Apple Account のメールアドレス: ' apple_id
    apple_id=$(printf '%s' "$apple_id" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    if [ -z "$apple_id" ]; then echo 'Apple Account のメールアドレスを入力してください' >&2; exit 1; fi
    security add-generic-password -U -s "$service" -a "$apple_id" -w
    accounts=$(apple_accounts)
    while IFS= read -r account; do
        if [ -n "$account" ] && [ "$account" != "$apple_id" ]; then
            security delete-generic-password -s "$service" -a "$account"
        fi
    done <<< "$accounts"
    exit 0
fi

# 上げる・公証するときだけ、ビルドの前に読む (無いと分かるのが、数分のビルドの後にならないため)
if "$send"; then
    accounts=$(apple_accounts)
    count=$(printf '%s' "$accounts" | grep -c . || true)
    if [ "$count" -eq 0 ]; then echo 'Apple Account の認証情報がキーチェーンにありません。just mac-credentials を実行してください' >&2; exit 1; fi
    if [ "$count" -gt 1 ]; then echo 'Apple Account の認証情報がキーチェーンに複数あります。just mac-credentials で登録し直してください' >&2; exit 1; fi
    apple_id=$accounts
    # ADR: altool・notarytool に @keychain: で直に読ませると、項目を作った security にだけ読む許可があるので許可のダイアログが出る。
    # security で読んで、環境変数で渡す
    if ! app_password=$(security find-generic-password -s "$service" -a "$apple_id" -w); then
        echo 'アプリ用パスワードをキーチェーンから読めません' >&2; exit 1
    fi
    if [ -z "$app_password" ]; then echo 'キーチェーンのアプリ用パスワードが空です。just mac-credentials で登録し直してください' >&2; exit 1; fi
fi

version=$(sed -n 's/^version = "\(.*\)"/\1/p' crates/app/Cargo.toml | sed -n '1p')
if [ "$mode" = mas ]; then
    # Mac Installer Distribution は、キーチェーンでは古い名前で出ることがある。インストーラーの証明書はコード署名の用途に出ないので、policy を付けずに探す
    installer=$(security find-identity -v | sed -n "s/.*\"\(Mac Installer Distribution: [^\"]*($team)\)\".*/\1/p; s/.*\"\(3rd Party Mac Developer Installer: [^\"]*($team)\)\".*/\1/p" | sed -n '1p')
    if [ -z "$installer" ]; then echo "Team ID $team の Mac Installer Distribution の証明書がありません (docs/platform.md「Mac 版の配布」)" >&2; exit 1; fi
    bash scripts/bundle-macos.sh mas
    app=target/bundle/mas/Mawok.app
    # 同じ版でも、前に作った pkg は確かめが通ってから置き換える (作業用のフォルダーで作り、署名を確かめてから移す)
    out=target/release-mas/$version
    pkg=$out/Mawok_${version}_universal.pkg
    codesign --verify --strict --deep "$app"
    work=$(mktemp -d "${TMPDIR:-/tmp}/mawok-release.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    xcrun productbuild --sign "$installer" --component "$app" /Applications "$work/Mawok.pkg"
    # FIX: /usr/sbin が PATH に無い端末 (hc の端末など) でも実行できるようにする
    /usr/sbin/pkgutil --check-signature "$work/Mawok.pkg"
    mkdir -p "$out"
    mv -f "$work/Mawok.pkg" "$pkg"
    if "$send"; then
        # ビルドの間はパスワードを環境に置かず (呼んだシェルが APPLE_PASSWORD を export していても)、altool にだけ渡す
        APPLE_PASSWORD=$app_password xcrun altool --upload-app -f "$pkg" -t macos -u "$apple_id" -p @env:APPLE_PASSWORD
        echo "$pkg を App Store Connect に上げました。処理が済むと TestFlight に出ます。"
    else
        echo "$pkg に置きました (上げていません)。"
    fi
    exit 0
fi

bash scripts/bundle-macos.sh developer-id
app=target/bundle/developer-id/Mawok.app
codesign --verify --strict --deep "$app"
work=$(mktemp -d "${TMPDIR:-/tmp}/mawok-release.XXXXXX")
trap 'rm -rf "$work"' EXIT
if "$send"; then
    # 公証は .app を zip にして出し、結果を .app に綴じる (DMG の中の .app がオフラインでも通るように)
    ditto -c -k --keepParent "$app" "$work/Mawok.zip"
    # notarytool はパスワードを環境変数で受けないので引数で渡す (公証を待つ間は同じ Mac のほかのプロセスから見える)
    xcrun notarytool submit "$work/Mawok.zip" --apple-id "$apple_id" --team-id "$team" --password "$app_password" --wait
    xcrun stapler staple "$app"
    xcrun stapler validate "$app"
    /usr/sbin/spctl --assess --type execute --verbose=2 "$app"
fi
out=target/release-mac/$version
dmg=$out/Mawok_${version}_universal.dmg
mkdir -p "$work/dmg"
ditto "$app" "$work/dmg/Mawok.app"
ln -s /Applications "$work/dmg/Applications"
# 作業用のフォルダーで作り、署名を確かめてから移す (確かめが通らなかった DMG を、配る名前で残さない)
hdiutil create -volname Mawok -srcfolder "$work/dmg" -fs HFS+ -format UDZO -ov "$work/Mawok.dmg" >/dev/null
codesign --force --timestamp -s "$(codesign -dvv "$app" 2>&1 | sed -n 's/^Authority=\(Developer ID Application: .*\)$/\1/p')" "$work/Mawok.dmg"
codesign --verify --strict "$work/Mawok.dmg"
mkdir -p "$out"
mv -f "$work/Mawok.dmg" "$dmg"
if "$send"; then
    echo "$dmg に置きました。"
else
    echo "$dmg に置きました (公証していないので、Gatekeeper は開くのを止めます)。"
fi
