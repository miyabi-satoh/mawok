#!/bin/bash
# iPhone のアイコンを mobile/ios/app-icon.svg から作る。just icons が呼ぶ。
# 角は OS が丸める。アルファのある PNG は App Store が受け付けないので、色だけの PNG に書き直す
set -euo pipefail
cd "$(dirname "$0")/../mobile/ios"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sips -s format png -z 1024 1024 app-icon.svg --out "$work/rgba.png" >/dev/null
sips -s format bmp "$work/rgba.png" --out "$work/icon.bmp" >/dev/null
python3 - "$work/icon.bmp" Mawok/Assets.xcassets/AppIcon.appiconset/icon.png <<'PY'
import struct, sys, zlib

source, output = sys.argv[1:]
data = open(source, "rb").read()
offset = struct.unpack_from("<I", data, 10)[0]
width, height, _, bits = struct.unpack_from("<iiHH", data, 18)
step, stride = bits // 8, (width * bits + 31) // 32 * 4
rows = []
for y in range(abs(height)):
    line = y if height < 0 else height - 1 - y
    row = data[offset + line * stride :][: width * step]
    pixels = bytearray(width * 3)
    pixels[0::3], pixels[1::3], pixels[2::3] = row[2::step], row[1::step], row[0::step]
    rows.append(b"\0" + bytes(pixels))

def chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

header = struct.pack(">IIBBBBB", width, abs(height), 8, 2, 0, 0, 0)
with open(output, "wb") as file:
    file.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header))
    file.write(chunk(b"sRGB", b"\0") + chunk(b"IDAT", zlib.compress(b"".join(rows), 9)) + chunk(b"IEND", b""))
PY
