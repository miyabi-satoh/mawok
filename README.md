# Mawok

ターミナルなどに文字を送る前に、いったん書いておく場所になる常駐アプリです。
ホットキーでテキストウィンドウを出して文章を書き、コピーして閉じると内容がクリップボードに入り、直前のアプリにフォーカスが戻ります。
ペーストは自分で行います。

次のような場面を想定しています。

- 音声入力ツールによっては、ターミナル（またはその中で動くアプリ）に直接入力できない。
- ターミナルに直接日本語を打つと、IME がオフになっていることに気づかず、Enter で意図しない内容を送ってしまう。

対応 OS は macOS・Windows・Linux です。Linux のデスクトップは、Ubuntu 24.04 以上の GNOME と、Hyprland に対応します。

## 入れ方

- Mac 版: [Mac App Store](https://apps.apple.com/app/id6834759338) からインストールします。
- Windows 版: [Microsoft Store](https://apps.microsoft.com/detail/9P2K2K3XK74H) からインストールします。
- Linux 版（Ubuntu）: 次のコマンドで Mawok の apt リポジトリを追加してインストールします。更新は、ほかのアプリと一緒に「ソフトウェアの更新」か `sudo apt upgrade` で届きます。

  ```sh
  sudo install -d -m 0755 /etc/apt/keyrings
  wget -qO- https://miyabi-satoh.github.io/mawok/mawok.gpg | sudo tee /etc/apt/keyrings/mawok.gpg > /dev/null
  printf 'Types: deb\nURIs: https://miyabi-satoh.github.io/mawok\nSuites: stable\nComponents: main\nArchitectures: amd64\nSigned-By: /etc/apt/keyrings/mawok.gpg\n' | sudo tee /etc/apt/sources.list.d/mawok.sources > /dev/null
  sudo apt update
  sudo apt install mawok
  ```

## 送らないもの

Mawok は、使われ方の統計やエラーの報告を送りません。テキストと設定も外へ送りません。保存先をクラウドストレージのフォルダーにすると、設定と履歴はそのクラウドストレージが送ります。

## 使い方

使い方は、アプリのメニューバー（Windows と Linux はシステムトレイ）のメニューの「使い方」で読めます。原典は [docs/manual/ja.md](docs/manual/ja.md)（英語は [docs/manual/en.md](docs/manual/en.md)）です。OS で違う所は `{macos:…}{windows:…}{linux:…}` や `::: macos` の印で書き分けてあり、アプリでは開いた OS の分だけを出します。

## ライセンス

ソースコードは [PolyForm Strict License 1.0.0](LICENSE) で公開しています。非営利の目的と、個人の学習・研究での利用だけを許し、配布と改変は許しません。
配布しているアプリは、このライセンスではなく [利用規約](https://amiiby.com/apps/mawok/terms/) で扱います。
「Mawok」の名前とアイコンは、このライセンスでは使えません。

開発の手順は [DEVELOPMENT.md](DEVELOPMENT.md)、脆弱性の知らせ方は [SECURITY.md](SECURITY.md) にあります。
