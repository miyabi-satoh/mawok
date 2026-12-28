//! COMPOUND_TEXT の符号化 (UTF-8 の区間だけを書く) と復号。
//! Mawok の差し替え: 復号 (`compound_text_to_utf8`) だけを書き直してある (README.md)

#![no_std]

extern crate alloc;

#[cfg(feature = "std")]
extern crate std;

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt;

#[cfg(feature = "std")]
use std::io::{self, Write};

const UTF8_START: &[u8] = &[0x1B, 0x25, 0x47];
const UTF8_END: &[u8] = &[0x1B, 0x25, 0x40];

/// Wrapper for reduce allocation
#[derive(Clone, Copy)]
#[repr(transparent)]
pub struct CText<'s> {
    utf8: &'s str,
}

impl<'s> fmt::Debug for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> fmt::Display for CText<'s> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.utf8)
    }
}

impl<'s> CText<'s> {
    pub const fn new(utf8: &'s str) -> Self {
        Self { utf8 }
    }

    // 0.3.0 のままの公開の形 (is_empty を足さない)
    #[allow(clippy::len_without_is_empty)]
    pub const fn len(self) -> usize {
        self.utf8.len() + UTF8_START.len() + UTF8_END.len()
    }

    #[cfg(feature = "std")]
    pub fn write(self, mut out: impl Write) -> io::Result<usize> {
        let mut writed = 0;
        writed += out.write(UTF8_START)?;
        writed += out.write(self.utf8.as_bytes())?;
        writed += out.write(UTF8_END)?;
        Ok(writed)
    }
}

/// Encoding utf8 to COMPOUND_TEXT with utf8 escape
pub fn utf8_to_compound_text(text: &str) -> Vec<u8> {
    let mut ret = Vec::with_capacity(text.len() + 6);
    ret.extend_from_slice(UTF8_START);
    ret.extend_from_slice(text.as_bytes());
    ret.extend_from_slice(UTF8_END);
    ret
}

#[derive(Debug, Clone)]
pub enum DecodeError {
    InvalidEncoding,
    UnsupportedEncoding,
    Utf8Error(alloc::string::FromUtf8Error),
}

impl From<alloc::string::FromUtf8Error> for DecodeError {
    fn from(err: alloc::string::FromUtf8Error) -> Self {
        DecodeError::Utf8Error(err)
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidEncoding => write!(f, "Invalid compound text"),
            Self::UnsupportedEncoding => write!(f, "This encoding is not supported yet"),
            Self::Utf8Error(e) => write!(f, "Not a valid utf8 {}", e),
        }
    }
}

/// G0 (GL) と G1 (GR) に指定できる文字の集合
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Charset {
    Ascii,
    /// JIS X 0201 のローマ字 (0x5C が円記号、0x7E が上線)
    JisRoman,
    /// JIS X 0201 の片仮名 (半角カタカナ)
    JisKatakana,
    /// 96 文字の集合 (ISO 8859 の右半分)。Latin-1 は encoding_rs に無いので、符号の値をそのまま文字にする
    Latin1,
    Iso8859(&'static encoding_rs::Encoding),
    /// 2 バイトの集合。どちらの半分にあっても、上の位を立てた EUC の形で読む
    Double(&'static encoding_rs::Encoding),
    /// 読めない 1 バイト・2 バイトの集合
    Unknown,
    UnknownDouble,
}

impl Charset {
    fn single94(final_byte: u8) -> Self {
        match final_byte {
            b'B' => Self::Ascii,
            b'J' => Self::JisRoman,
            b'I' => Self::JisKatakana,
            _ => Self::Unknown,
        }
    }

    fn single96(final_byte: u8) -> Self {
        match final_byte {
            b'A' => Self::Latin1,
            b'B' => Self::Iso8859(encoding_rs::ISO_8859_2),
            b'C' => Self::Iso8859(encoding_rs::ISO_8859_3),
            b'D' => Self::Iso8859(encoding_rs::ISO_8859_4),
            b'F' => Self::Iso8859(encoding_rs::ISO_8859_7),
            b'G' => Self::Iso8859(encoding_rs::ISO_8859_6),
            b'H' => Self::Iso8859(encoding_rs::ISO_8859_8),
            b'L' => Self::Iso8859(encoding_rs::ISO_8859_5),
            // ISO 8859-9 は encoding_rs に無い。windows-1254 は 0xA0 から上が同じ
            b'M' => Self::Iso8859(encoding_rs::WINDOWS_1254),
            b'V' => Self::Iso8859(encoding_rs::ISO_8859_10),
            // ISO 8859-11 (タイ文字) は encoding_rs に無い。windows-874 は 0xA0 から上が同じ
            b'T' => Self::Iso8859(encoding_rs::WINDOWS_874),
            // 英語などの UTF-8 のロケールの Xlib は、“ ” を ISO 8859-13、€ を ISO 8859-15 で書く
            // (libX11 の nls/en_US.UTF-8/XLC_LOCALE が並べる順に、文字のある集合を選ぶ)
            b'Y' => Self::Iso8859(encoding_rs::ISO_8859_13),
            b'_' => Self::Iso8859(encoding_rs::ISO_8859_14),
            b'b' => Self::Iso8859(encoding_rs::ISO_8859_15),
            b'f' => Self::Iso8859(encoding_rs::ISO_8859_16),
            _ => Self::Unknown,
        }
    }

    fn double94(final_byte: u8) -> Self {
        match final_byte {
            b'A' => Self::Double(encoding_rs::GBK),
            b'B' | b'@' => Self::Double(encoding_rs::EUC_JP),
            b'C' => Self::Double(encoding_rs::EUC_KR),
            _ => Self::UnknownDouble,
        }
    }
}

/// `bytes[at..]` の先頭から、ISO 2022 のエスケープ列の中間のバイト (0x20〜0x2F) と終わりのバイトを読む
fn escape_sequence(bytes: &[u8], at: usize) -> (&[u8], Option<u8>, usize) {
    let mut end = at;
    while end < bytes.len() && (0x20..=0x2F).contains(&bytes[end]) {
        end += 1;
    }
    match bytes.get(end) {
        Some(&final_byte) if (0x30..=0x7E).contains(&final_byte) => {
            (&bytes[at..end], Some(final_byte), end + 1)
        }
        _ => (&bytes[at..end], None, end),
    }
}

/// 拡張の区間の、名前から後 (名前 STX 中身)。名前で符号を選んで中身を読む
fn push_extended(out: &mut String, segment: &[u8]) {
    let decoded = segment.iter().position(|&b| b == 0x02).and_then(|stx| {
        let encoding = encoding_rs::Encoding::for_label_no_replacement(&segment[..stx])?;
        Some((encoding, &segment[stx + 1..]))
    });
    match decoded {
        Some((encoding, text)) => push_decoded(out, encoding, text),
        None => out.push(char::REPLACEMENT_CHARACTER),
    }
}

/// encoding_rs (WHATWG の表) が、Xlib の表 (libX11 の `jisx0208.h`) と違う字にする JIS X 0208 の6字。
/// 送る側は Xlib の表で符号にするので、その表で戻す。戻さないと、打った「〜」が「～」になる
fn xlib_symbol(encoding: &'static encoding_rs::Encoding, pair: [u8; 2]) -> Option<char> {
    if encoding != encoding_rs::EUC_JP {
        return None;
    }
    Some(match pair {
        [0xA1, 0xC1] => '\u{301C}',
        [0xA1, 0xC2] => '\u{2016}',
        [0xA1, 0xDD] => '\u{2212}',
        [0xA1, 0xF1] => '\u{00A2}',
        [0xA1, 0xF2] => '\u{00A3}',
        [0xA2, 0xCC] => '\u{00AC}',
        _ => return None,
    })
}

fn push_decoded(out: &mut String, encoding: &'static encoding_rs::Encoding, bytes: &[u8]) {
    let (text, _) = encoding.decode_without_bom_handling(bytes);
    out.push_str(&text);
}

/// COMPOUND_TEXT を UTF-8 にする。
///
/// 0.3.0 は文字列の頭の指定を 1 つしか読めず、ほかは誤りを返していた (zed-xim がそれで panic する)。
/// G0 (GL) と G1 (GR) の指定を追って読み、読めない符号は U+FFFD にして、誤りは返さない
pub fn compound_text_to_utf8(bytes: &[u8]) -> Result<String, DecodeError> {
    let mut out = String::with_capacity(bytes.len());
    // COMPOUND_TEXT の初めの指定は、GL が ASCII、GR が ISO 8859-1 の右半分
    let mut gl = Charset::Ascii;
    let mut gr = Charset::Latin1;
    let mut i = 0;
    while i < bytes.len() {
        let byte = bytes[i];
        match byte {
            0x1B => {
                let (intermediates, final_byte, next) = escape_sequence(bytes, i + 1);
                i = next;
                let Some(final_byte) = final_byte else {
                    continue;
                };
                match (intermediates, final_byte) {
                    // UTF-8 の区間は、終わりの ESC % @ まで (無ければ最後まで)
                    (b"%", b'G') => {
                        let end = bytes[i..]
                            .windows(UTF8_END.len())
                            .position(|w| w == UTF8_END)
                            .map_or(bytes.len(), |p| i + p);
                        out.push_str(&String::from_utf8_lossy(&bytes[i..end]));
                        i = (end + UTF8_END.len()).min(bytes.len());
                    }
                    // 名前を付けた拡張の区間 (ESC % / F M L 名前 STX 中身)。M・L が表す、名前から後の長さを読む。
                    // 名前が encoding_rs の知る符号 (iso8859-15・koi8-r・big5 など。libX11 の lcCT.c が書きうるもの) なら中身を読み、
                    // 知らなければ飛ばして U+FFFD にする。
                    // M・L は上位のビットが立つ決まり。立っていなければ区間が壊れているので、続きをふつうの文字として読む
                    (b"%/", _) => match bytes.get(i..i + 2) {
                        Some(&[m @ 0x80..=0xFF, l @ 0x80..=0xFF]) => {
                            let length = usize::from(m & 0x7F) * 128 + usize::from(l & 0x7F);
                            let end = (i + 2 + length).min(bytes.len());
                            push_extended(&mut out, &bytes[i + 2..end]);
                            i = end;
                        }
                        _ => out.push(char::REPLACEMENT_CHARACTER),
                    },
                    (b"(", f) => gl = Charset::single94(f),
                    (b")", f) => gr = Charset::single94(f),
                    (b"-", f) => gr = Charset::single96(f),
                    (b"$(", f) | (b"$", f) => gl = Charset::double94(f),
                    (b"$)", f) => gr = Charset::double94(f),
                    // 読めない指定は飛ばす
                    _ => {}
                }
            }
            // 書く向きの指定 (CSI ... ]) などの制御の列は飛ばす
            0x9B => {
                i += 1;
                while i < bytes.len() && !(0x40..=0x7E).contains(&bytes[i]) {
                    i += 1;
                }
                i += 1;
            }
            // 改行とタブだけ残し、ほかの制御の文字は落とす
            b'\t' | b'\n' => {
                out.push(char::from(byte));
                i += 1;
            }
            0x00..=0x1F | 0x7F..=0x9F => i += 1,
            _ => {
                let (charset, high) = if byte >= 0xA0 {
                    (gr, true)
                } else {
                    (gl, false)
                };
                let in_half = |b: u8| {
                    if high {
                        b >= 0xA0
                    } else {
                        (0x20..0x7F).contains(&b)
                    }
                };
                match charset {
                    // 空白 (0x20・0xA0) は、2 バイトの集合を指定していても 1 バイトの空白にする
                    Charset::Double(_) | Charset::UnknownDouble if byte & 0x7F == 0x20 => {
                        out.push(' ');
                        i += 1;
                    }
                    Charset::Double(_) | Charset::UnknownDouble => {
                        let second = bytes.get(i + 1).copied().filter(|&b| in_half(b));
                        match (charset, second) {
                            (Charset::Double(encoding), Some(second)) => {
                                let pair = [byte | 0x80, second | 0x80];
                                match xlib_symbol(encoding, pair) {
                                    Some(symbol) => out.push(symbol),
                                    None => push_decoded(&mut out, encoding, &pair),
                                }
                                i += 2;
                            }
                            (_, Some(_)) => {
                                out.push(char::REPLACEMENT_CHARACTER);
                                i += 2;
                            }
                            (_, None) => {
                                out.push(char::REPLACEMENT_CHARACTER);
                                i += 1;
                            }
                        }
                    }
                    _ => {
                        out.push(single_byte_char(charset, byte));
                        i += 1;
                    }
                }
            }
        }
    }
    Ok(out)
}

/// 1 バイトの集合の文字。`byte` は GL (0x20〜0x7E) か GR (0xA0〜0xFF) の値
fn single_byte_char(charset: Charset, byte: u8) -> char {
    let low = byte & 0x7F;
    match charset {
        // 空白 (0x20・0xA0) は、94 文字の集合でも空白にする
        _ if low == 0x20 && !matches!(charset, Charset::Latin1 | Charset::Iso8859(_)) => ' ',
        Charset::Ascii => char::from(low),
        Charset::JisRoman => match low {
            0x5C => '\u{A5}',
            0x7E => '\u{203E}',
            _ => char::from(low),
        },
        Charset::JisKatakana if (0x21..=0x5F).contains(&low) => {
            char::from_u32(0xFF61 + u32::from(low - 0x21)).unwrap_or(char::REPLACEMENT_CHARACTER)
        }
        Charset::Latin1 => char::from(low | 0x80),
        Charset::Iso8859(encoding) => {
            let mut text = String::new();
            push_decoded(&mut text, encoding, &[low | 0x80]);
            text.chars().next().unwrap_or(char::REPLACEMENT_CHARACTER)
        }
        _ => char::REPLACEMENT_CHARACTER,
    }
}

#[cfg(test)]
mod tests {
    use crate::compound_text_to_utf8 as decode;

    #[test]
    fn korean() {
        const UTF8: &str = "가나다";
        const COMP: &[u8] = &[
            27, 37, 71, 234, 176, 128, 235, 130, 152, 235, 139, 164, 27, 37, 64,
        ];
        assert_eq!(crate::utf8_to_compound_text(UTF8), COMP);
        assert_eq!(decode(COMP).unwrap(), UTF8);
    }

    #[test]
    fn iso_2011_jp() {
        const UTF8: &str = "東京";
        const COMP: &[u8] = &[27, 36, 40, 66, 69, 108, 53, 126];
        assert_eq!(decode(COMP).unwrap(), UTF8);
    }

    // 以下のバイト列は、Ubuntu 24.04 の Xorg で、ibus-x11 と同じ Xutf8TextListToTextProperty
    // (XCompoundTextStyle・C.UTF-8) が作ったもの

    #[test]
    fn half_width_katakana() {
        assert_eq!(decode(&[27, 41, 73, 198, 206, 221]).unwrap(), "ﾆﾎﾝ");
    }

    #[test]
    fn ascii_then_jis_x0208() {
        assert_eq!(decode(&[50, 27, 36, 40, 66, 75, 92]).unwrap(), "2本");
    }

    #[test]
    fn mixed_designations() {
        assert_eq!(
            decode(&[97, 27, 41, 73, 198, 27, 36, 40, 66, 75, 92]).unwrap(),
            "aﾆ本"
        );
    }

    #[test]
    fn latin1_without_designation() {
        assert_eq!(decode(&[99, 97, 102, 233]).unwrap(), "café");
    }

    #[test]
    fn greek() {
        assert_eq!(decode(&[27, 45, 70, 217]).unwrap(), "Ω");
    }

    #[test]
    fn jis_symbols_follow_the_xlib_table() {
        let bytes = [
            27, 36, 40, 66, 0x21, 0x41, 0x21, 0x42, 0x21, 0x5D, 0x21, 0x71, 0x21, 0x72, 0x22, 0x4C,
            0x21, 0x40,
        ];
        assert_eq!(
            decode(&bytes).unwrap(),
            "\u{301C}\u{2016}\u{2212}\u{A2}\u{A3}\u{AC}\u{FF3C}"
        );
    }

    #[test]
    fn utf8_segment_between_others() {
        assert_eq!(
            decode(&[120, 27, 37, 71, 240, 159, 142, 140, 27, 37, 64, 27, 36, 40, 66, 70, 124])
                .unwrap(),
            "x🎌日"
        );
    }

    // 英語の UTF-8 のロケールの Xlib (libX11 の lcCT.c と nls/en_US.UTF-8/XLC_LOCALE) が書く形

    #[test]
    fn quotes_and_euro_in_iso_8859_13_and_15() {
        // “ ” は ISO 8859-13 の 0xB4・0xA1、€ は ISO 8859-15 の 0xA4
        assert_eq!(decode(&[27, 45, 89, 0xB4, b'a', 0xA1]).unwrap(), "“a”");
        assert_eq!(decode(&[27, 45, 98, 0xA4, b'5']).unwrap(), "€5");
    }

    #[test]
    fn named_extended_segment_is_decoded() {
        // XFree86 3.x と互換の、名前を付けた ISO 8859-15 (名前 10 バイト・STX・中身 1 バイトで、長さは 12)
        let mut bytes = alloc::vec![27, 37, 47, 49, 0x80, 0x8C];
        bytes.extend_from_slice(b"iso8859-15\x02");
        bytes.extend_from_slice(&[0xA4, b'a']);
        assert_eq!(decode(&bytes).unwrap(), "€a");
    }

    #[test]
    fn extended_segment_is_skipped_by_its_length() {
        // 名前 "x"・STX・中身 2 バイトで、長さは 4
        assert_eq!(
            decode(&[27, 37, 47, 49, 0x80, 0x84, b'x', 2, 200, 201, b'a']).unwrap(),
            "\u{FFFD}a"
        );
        // 長さが続きより大きければ、最後まで飛ばす
        assert_eq!(
            decode(&[27, 37, 47, 49, 0xFF, 0xFF, b'x']).unwrap(),
            "\u{FFFD}"
        );
        // 長さの形が違えば、続きを捨てない
        assert_eq!(decode(&[27, 37, 47, 49, b'a', b'b']).unwrap(), "\u{FFFD}ab");
        assert_eq!(decode(&[27, 37, 47, 49]).unwrap(), "\u{FFFD}");
    }

    #[test]
    fn broken_input_is_replaced_not_rejected() {
        assert_eq!(decode(&[27, 36, 40, 90, 33, 33]).unwrap(), "\u{FFFD}");
        assert_eq!(decode(&[27, 36, 40, 66, 70]).unwrap(), "\u{FFFD}");
        assert_eq!(decode(&[27]).unwrap(), "");
        assert_eq!(decode(&[27, 37, 71, 0xFF]).unwrap(), "\u{FFFD}");
    }
}
