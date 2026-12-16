# 確かめに使ったスクリプト（scenario.sh）

```bash
#!/bin/bash
# 1つの組（kind・hide・early）で、項目 1〜5・7 を流す。ログと画像は $OUT/<名前>/ に。
#   scenario.sh <名前> [試作のオプション...]
D=<scratch>/drv
BIN=${BIN:-~/Projects/mawok/.claude/worktrees/gpui-ime-mac/spike/gpui-ime/target/release/mawok-gpui-spike}
name=$1; shift
OUT=${OUT:-<scratch>/out}/$name
rm -rf "$OUT"; mkdir -p "$OUT"
LOG=$OUT/spike.log
drv() { "$D/drv" "$@"; }
mark() { echo "### $*" >> "$LOG"; echo "### $*"; }
hotkey() { drv key 49 cmd,shift; }
spid=
shot() { # 窓のまわりを撮る（候補の窓も入るよう下へ広げる）
  local f
  f=$(drv frame "$spid" | head -1)
  if [ -z "$f" ]; then mark "shot $1: no window"; return; fi
  set -- "$1" $f
  /usr/sbin/screencapture -x -R "$2,$3,$(($4+260)),$(($5+260))" "$OUT/$1.png"
}
frontis() { mark "front=$(drv front) source=$(drv source)"; }

pkill -f mawok-gpui-spike; sleep 0.5
"$BIN" "$@" --log "$LOG" 2>/dev/null &
spid=$!
sleep 1.5
open -a TextEdit; sleep 1.5
osascript -e 'tell application "TextEdit" to if (count of documents) = 0 then make new document' >/dev/null; sleep 0.5
drv activate com.apple.TextEdit; sleep 0.5
# TextEdit で英数にしてから、かなにする（入力ソースは前面のアプリが替える）
drv key 102; sleep 0.3; drv key 104; sleep 0.5
frontis

mark "1a hotkey from TextEdit, type ka without click"
hotkey; sleep 1.0
frontis
drv type ka; sleep 0.6
shot 1a-ka
mark "2 type kanji, space, space (candidates)"
drv type nji; sleep 0.4
shot 2a-marked
drv key 49; sleep 0.5
drv key 49; sleep 0.7
shot 2b-candidates
drv key 49; sleep 0.5
shot 2c-candidates-next
mark "3a Esc during composition"
drv key 53; sleep 0.5
mark "3a after Esc"
shot 3a-after-esc
drv key 53; sleep 0.5
mark "3a after 2nd Esc"
mark "3b Enter during composition"
drv type kana; sleep 0.3
drv key 36; sleep 0.5
mark "3c Cmd+Enter during composition"
drv type kana; sleep 0.3
drv key 36 cmd; sleep 0.6
shot 3c-after-cmd-enter
drv key 36; sleep 0.4
mark "4 hotkey during composition"
drv type mikakutei; sleep 0.4
pbcopy < /dev/null
hotkey; sleep 0.8
mark "clipboard=$(pbpaste)"
frontis
mark "4b show again"
hotkey; sleep 1.0
shot 4b-next-show
frontis
drv type a; sleep 0.4
drv key 36; sleep 0.3
mark "5a Esc hide (not composing)"
drv key 53; sleep 0.8
frontis
mark "1b show, click status line, type ka"
hotkey; sleep 1.0
f=$(drv frame "$spid" | head -1); set -- $f
drv click $(($1+40)) $(($2+$4-10)); sleep 0.4
drv type ka; sleep 0.4
shot 1b-after-click
drv key 36; sleep 0.3
mark "5b blur: click TextEdit"
tf=$(drv frame "$(pgrep -x TextEdit)" | head -1); set -- $tf
drv click $(($1+$3-30)) $(($2+$4-30)); sleep 0.8
frontis
mark "5c close button"
hotkey; sleep 1.0
f=$(drv frame "$spid" | head -1); set -- $f
drv click $(($1+18)) $(($2+16)); sleep 0.8
frontis
mark "6 latency x5 (Esc hide)"
for i in 1 2 3 4 5; do
  hotkey; sleep 0.9
  drv key 53; sleep 0.9
done
mark "7 keys (eisu)"
hotkey; sleep 1.0
drv key 102; sleep 0.3
# ANSI の物理キーで: ` 1 2 - = [ ] \ ; ' , . / と、JIS だけのキー ¥(0x5d) ろ(0x5e)、shift つき 2 6 - ;
for k in 50 18 19 27 24 33 30 42 41 39 43 47 44 93 94 0 11; do drv key $k; sleep 0.1; done
for k in 19 22 27 41 39 94; do drv key $k shift; sleep 0.1; done
sleep 0.3
shot 7-keys
drv key 104; sleep 0.3
drv key 53; sleep 0.5
drv key 53; sleep 0.5
"$BIN" --stats; sleep 0.3
"$BIN" --quit; sleep 0.5
kill "$spid" 2>/dev/null
mark done
```

# キーとクリックを送る道具（drv.swift）

```swift
// 試作の確認の道具。bash から1つずつ呼ぶ。Terminal.app の下で動かす（アクセシビリティの許可）。
//   drv key <keyCode> [cmd,shift,ctrl,alt]   HID の入口からキーを送る
//   drv type <romaji>                        ABC の配列の英字キーとして打つ
//   drv click <x> <y>                        HID の入口から左クリック
//   drv activate <bundle id>                 アプリを前面に
//   drv frame <pid>                          画面に出ている窓の枠（x y w h）と番号、階層
//   drv order <pid> <pid2>                   画面の前から順に、2つのアプリの窓のどちらが前か
//   drv front                                前面のアプリ
//   drv source                               今の入力ソース
import Carbon
import Cocoa

func sleep(_ s: Double) { RunLoop.current.run(until: Date().addingTimeInterval(s)) }

func press(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
  for down in [true, false] {
    let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
    e.flags = flags
    e.post(tap: .cghidEventTap)
    sleep(0.03)
  }
  sleep(0.05)
}

func mouse(_ type: CGEventType, _ p: CGPoint) {
  let e = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)!
  e.setIntegerValueField(.mouseEventClickState, value: 1)
  e.post(tap: .cghidEventTap)
}

func windows(_ pid: Int32) -> [[String: Any]] {
  let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return list.filter { ($0[kCGWindowOwnerPID as String] as? Int32) == pid }
}

let a = CommandLine.arguments
switch a[1] {
case "key":
  var f: CGEventFlags = []
  if a.count > 3 {
    for m in a[3].split(separator: ",") {
      switch m {
      case "cmd": f.insert(.maskCommand)
      case "shift": f.insert(.maskShift)
      case "ctrl": f.insert(.maskControl)
      case "alt": f.insert(.maskAlternate)
      default: break
      }
    }
  }
  press(CGKeyCode(a[2])!, f)
case "type":
  let codes: [Character: CGKeyCode] = [
    "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12,
    "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37, "j": 38,
    "k": 40, "n": 45, "m": 46, "1": 18, "2": 19, "3": 20, "-": 27,
  ]
  for c in a[2] { press(codes[c]!) }
case "click":
  let p = CGPoint(x: Double(a[2])!, y: Double(a[3])!)
  mouse(.mouseMoved, p); sleep(0.08)
  mouse(.leftMouseDown, p); sleep(0.06)
  mouse(.leftMouseUp, p); sleep(0.2)
case "activate":
  let apps = NSRunningApplication.runningApplications(withBundleIdentifier: a[2])
  _ = apps.first?.activate()
  sleep(0.3)
case "frame":
  for w in windows(Int32(a[2])!) {
    let b = w[kCGWindowBounds as String] as! [String: Any]
    print(
      Int(b["X"] as! Double), Int(b["Y"] as! Double), Int(b["Width"] as! Double), Int(b["Height"] as! Double),
      w[kCGWindowNumber as String] as! Int, "layer=\(w[kCGWindowLayer as String] as! Int)")
  }
case "order":
  let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  let p1 = Int32(a[2])!, p2 = Int32(a[3])!
  for w in list {
    let p = w[kCGWindowOwnerPID as String] as! Int32
    if p == p1 || p == p2 {
      print("front=\(p) layer=\(w[kCGWindowLayer as String] as! Int)")
      break
    }
  }
case "front":
  print(NSWorkspace.shared.frontmostApplication?.localizedName ?? "")
case "source":
  let s = TISCopyCurrentKeyboardInputSource().takeRetainedValue()
  print(Unmanaged<CFString>.fromOpaque(TISGetInputSourceProperty(s, kTISPropertyInputSourceID)).takeUnretainedValue())
case "trusted":
  print(AXIsProcessTrusted())
default:
  print("unknown")
}
```
