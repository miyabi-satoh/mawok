# xim-ctext（Mawok の差し替え）

[xim-ctext](https://crates.io/crates/xim-ctext) 0.3.0（Riey/xim-rs。MIT）の、COMPOUND_TEXT を UTF-8 に戻す `compound_text_to_utf8` だけを書き直した版。ほかは 0.3.0 のまま。

Xorg のセッションでは、GPUI（gpui-fast-linux）が XIM（zed-xim 0.4.0-zed）で日本語入力とつなぎ、変換中の文字と確定した文字を COMPOUND_TEXT で受け取る。0.3.0 の復号は、文字列の頭にある符号の指定を1つ（UTF-8 か JIS X 0208）しか読めず、ほかは誤りを返す。zed-xim はその誤りを `expect` で受けるので、Mawok が落ちる。IBus（ibus-x11）は Xlib で符号を選ぶので、半角カタカナ（`ESC ) I`）・ギリシャ文字（`ESC - F`）・Latin-1 の文字（é などをそのまま 0x80 以上で送る）で落ち、英数字で始まる文字列（「2本」）は制御文字が混ざって化けていた。

書き直した復号は、ISO 2022 の G0（GL）・G1（GR）の指定を追い、途中の指定の切り替えも読み、読めない符号は U+FFFD にして、誤りを返さない。英語などの UTF-8 のロケールの Xlib が “ ” や € に使う ISO 8859-13・15 などの集合（libX11 の `nls/en_US.UTF-8/XLC_LOCALE` が並べるもの）と、名前を付けた拡張の区間（`ESC % /`。名前が encoding_rs の知る符号のとき）も読む。

zed-xim が 0.3 系を引いている間は、新しい版（0.5 系）に上げて直すこともできない（0.5.1 も半角カタカナを読めない）。上流が直したら、この差し替えを消す。
