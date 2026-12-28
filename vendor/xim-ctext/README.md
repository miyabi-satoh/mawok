# xim-ctext（Mawok の差し替え）

[xim-ctext](https://crates.io/crates/xim-ctext) 0.3.0（Riey/xim-rs。MIT）の、COMPOUND_TEXT を UTF-8 に戻す `compound_text_to_utf8` だけを書き直した版。ほかは 0.3.0 のまま。gpui-fast-linux が使う zed-xim は、これを写した zed-xim-ctext 0.3.0 を引くので、クレートの名前は `zed-xim-ctext` にして差し替える。

Xorg のセッションでは、GPUI（gpui-fast-linux）が XIM（zed-xim 0.3.0）で日本語入力とつなぎ、変換中の文字と確定した文字を COMPOUND_TEXT で受け取る。xim-ctext 0.3.0 の復号は、文字列の頭にある符号の指定を1つ（UTF-8 か JIS X 0208）しか読めず、ほかは誤りを返す。zed-xim はその誤りを `expect` で受けるので、Mawok が落ちる。IBus（ibus-x11）は Xlib で符号を選ぶので、半角カタカナ（`ESC ) I`）・ギリシャ文字（`ESC - F`）・Latin-1 の文字（é などをそのまま 0x80 以上で送る）で落ち、英数字で始まる文字列（「2本」）は制御文字が混ざって化けていた。

書き直した復号は、ISO 2022 の G0（GL）・G1（GR）の指定を追い、途中の指定の切り替えも読み、読めない符号は U+FFFD にして、誤りを返さない。英語などの UTF-8 のロケールの Xlib が “ ” や € に使う ISO 8859-13・15 などの集合（libX11 の `nls/en_US.UTF-8/XLC_LOCALE` が並べるもの）と、名前を付けた拡張の区間（`ESC % /`。名前が encoding_rs の知る符号のとき）も読む。JIS X 0208 の6字（〜・‖・−・¢・£・¬）は、encoding_rs の表が Xlib の表と違うので、Xlib（libX11 の `jisx0208.h`）に合わせる。

haruka の `vendor/xim-ctext` と同じ内容で、直すときは両方を揃える。

公開されている版では直らない（2026-12-23 に確認）。zed-xim-ctext 0.3.0 と xim-ctext 0.5.1 は、半角カタカナで落ちないが、読めない指定を Latin-1 として読むので文字が化ける。上流の復号が直ったら、この差し替えを消す。gpui-fast が引くクレートの名前が変わると、差し替えは黙って効かなくなるので、gpui-fast を上げたら `cargo tree -i zed-xim-ctext --target all` で、この差し替えが使われているかを見る。
