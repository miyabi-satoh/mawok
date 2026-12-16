# macOS の試作のログ（2026-12-16）

各組の `spike.log` に、試した手順の印（`###`）を挟んである。手順は README.md の「確かめた手順」。

## normal-close

```
[       0.4] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("<scratch>/out/normal-close/spike.log") } pid=98412
[     279.5] hotkey "CmdOrCtrl+Shift+Space" registered
[    4547.3] toggle reached GPUI thread 0.1 ms after it was received
[    4547.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[    5093.6] show: first render 546.3 ms after toggle
[    5107.5] show: open_window returned 560.2 ms after toggle
[    5107.7] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    5126.0] show: first frame 578.7 ms after toggle (active=false)
[    5184.5] window active=true frontmost=mawok-gpui-spike
[    5185.9] input focus
[   13232.0] input change: value="かな" composing=false
[   15859.9] input change: value="かなかな" composing=false
[   18104.9] toggle reached GPUI thread 0.1 ms after it was received
[   18105.1] toggle from hotkey (frontmost=mawok-gpui-spike, token=false)
[   18105.1] action: copy and hide (hotkey)
[   18105.5] hide: copy=true value="かなかなみかくてい" composing=true
[   18329.8] hide: frontmost 200 ms later = テキストエディット
[   19225.6] toggle reached GPUI thread 0.1 ms after it was received
[   19225.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   19237.4] show: first render 11.8 ms after toggle
[   19238.4] show: open_window returned 12.9 ms after toggle
[   19238.6] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   19248.7] show: first frame 23.1 ms after toggle (active=false)
[   19260.8] window active=true frontmost=mawok-gpui-spike
[   19274.2] input focus
[   21277.4] input change: value="あ" composing=false
[   21761.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   21761.8] action: hide (Esc)
[   21761.8] hide: copy=false value="あ" composing=false
[   21976.1] hide: frontmost 200 ms later = テキストエディット
[   22799.6] toggle reached GPUI thread 3.2 ms after it was received
[   22799.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   22813.6] show: first render 17.2 ms after toggle
[   22814.8] show: open_window returned 18.3 ms after toggle
[   22814.9] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   22826.4] show: first frame 30.0 ms after toggle (active=false)
[   22839.4] window active=true frontmost=mawok-gpui-spike
[   22848.8] input focus
[   25912.4] input change: value="かあ" composing=false
[   26600.0] window active=false frontmost=テキストエディット
[   26605.2] input blur
[   26761.6] action: hide (blur)
[   26761.6] hide: copy=false value="かあ" composing=false
[   26974.0] hide: frontmost 200 ms later = テキストエディット
[   27804.6] toggle reached GPUI thread 4.4 ms after it was received
[   27804.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   27817.7] show: first render 17.5 ms after toggle
[   27818.9] show: open_window returned 18.7 ms after toggle
[   27819.0] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   27834.4] show: first frame 34.3 ms after toggle (active=false)
[   27850.7] window active=true frontmost=mawok-gpui-spike
[   27856.2] input focus
[   29237.3] action: hide (close button)
[   29237.5] hide: copy=false value="かあ" composing=false
[   29459.5] hide: frontmost 200 ms later = テキストエディット
[   30284.9] stats: renders since last=81 total=81 window=false hidden=false rss=n/a (measure with footprint/ps)
[   30404.4] toggle reached GPUI thread 0.1 ms after it was received
[   30404.7] toggle from hotkey (frontmost=テキストエディット, token=false)
[   30425.8] show: first render 21.5 ms after toggle
[   30427.6] show: open_window returned 23.3 ms after toggle
[   30427.7] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   30437.5] show: first frame 33.2 ms after toggle (active=false)
[   30468.3] window active=true frontmost=mawok-gpui-spike
[   30469.9] input focus
[   31496.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   31496.6] action: hide (Esc)
[   31496.6] hide: copy=false value="かあ" composing=false
[   31711.9] hide: frontmost 200 ms later = テキストエディット
[   32604.5] toggle reached GPUI thread 0.1 ms after it was received
[   32604.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   32621.7] show: first render 17.2 ms after toggle
[   32622.8] show: open_window returned 18.4 ms after toggle
[   32622.9] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   32633.6] show: first frame 29.1 ms after toggle (active=false)
[   32646.6] window active=true frontmost=mawok-gpui-spike
[   32654.1] input focus
[   33707.1] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   33707.1] action: hide (Esc)
[   33707.2] hide: copy=false value="かあ" composing=false
[   33922.9] hide: frontmost 200 ms later = テキストエディット
[   34801.1] toggle reached GPUI thread 0.1 ms after it was received
[   34801.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[   34815.8] show: first render 14.7 ms after toggle
[   34816.9] show: open_window returned 15.9 ms after toggle
[   34817.1] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   34825.3] show: first frame 24.2 ms after toggle (active=false)
[   34845.4] window active=true frontmost=mawok-gpui-spike
[   34848.9] input focus
[   35893.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   35893.7] action: hide (Esc)
[   35893.7] hide: copy=false value="かあ" composing=false
[   36108.8] hide: frontmost 200 ms later = テキストエディット
[   36982.8] toggle reached GPUI thread 0.1 ms after it was received
[   36983.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   36994.6] show: first render 11.9 ms after toggle
[   36995.9] show: open_window returned 13.2 ms after toggle
[   36996.2] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   37005.8] show: first frame 23.1 ms after toggle (active=false)
[   37022.1] window active=true frontmost=mawok-gpui-spike
[   37029.8] input focus
[   38082.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   38082.3] action: hide (Esc)
[   38082.3] hide: copy=false value="かあ" composing=false
[   38298.9] hide: frontmost 200 ms later = テキストエディット
[   39197.1] toggle reached GPUI thread 0.2 ms after it was received
[   39197.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   39214.1] show: first render 17.2 ms after toggle
[   39215.4] show: open_window returned 18.4 ms after toggle
[   39215.5] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   39232.8] show: first frame 35.9 ms after toggle (active=false)
[   39247.7] window active=true frontmost=mawok-gpui-spike
[   39251.8] input focus
[   40296.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   40297.2] action: hide (Esc)
[   40297.2] hide: copy=false value="かあ" composing=false
[   40510.5] hide: frontmost 200 ms later = テキストエディット
[   41397.8] toggle reached GPUI thread 0.1 ms after it was received
[   41398.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   41410.3] show: first render 12.5 ms after toggle
[   41411.5] show: open_window returned 13.8 ms after toggle
[   41411.7] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   41427.9] show: first frame 30.1 ms after toggle (active=false)
[   41449.0] window active=true frontmost=mawok-gpui-spike
[   41453.9] input focus
[   43085.0] key down: key="`" key_char=Some("`") mods= composing=false held=false native=keyCode=0x32 Backquote
[   43085.3] input change: value="`かあ" composing=false
[   43363.3] key down: key="1" key_char=Some("1") mods= composing=false held=false native=keyCode=0x12 Digit1
[   43363.7] input change: value="`1かあ" composing=false
[   43646.4] key down: key="2" key_char=Some("2") mods= composing=false held=false native=keyCode=0x13 Digit2
[   43646.7] input change: value="`12かあ" composing=false
[   43928.4] key down: key="-" key_char=Some("-") mods= composing=false held=false native=keyCode=0x1b Minus
[   43928.7] input change: value="`12-かあ" composing=false
[   44215.6] key down: key="=" key_char=Some("=") mods= composing=false held=false native=keyCode=0x18 Equal
[   44215.9] input change: value="`12-=かあ" composing=false
[   44501.7] key down: key="[" key_char=Some("[") mods= composing=false held=false native=keyCode=0x21 BracketLeft
[   44502.0] input change: value="`12-=[かあ" composing=false
[   44788.5] key down: key="]" key_char=Some("]") mods= composing=false held=false native=keyCode=0x1e BracketRight
[   44788.9] input change: value="`12-=[]かあ" composing=false
[   45076.7] key down: key="\\" key_char=Some("\\") mods= composing=false held=false native=keyCode=0x2a Backslash
[   45077.1] input change: value="`12-=[]\\かあ" composing=false
[   45368.5] key down: key=";" key_char=Some(";") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   45369.3] input change: value="`12-=[]\\;かあ" composing=false
[   45660.8] key down: key="'" key_char=Some("'") mods= composing=false held=false native=keyCode=0x27 Quote
[   45661.2] input change: value="`12-=[]\\;'かあ" composing=false
[   45949.1] key down: key="," key_char=Some(",") mods= composing=false held=false native=keyCode=0x2b Comma
[   45950.2] input change: value="`12-=[]\\;',かあ" composing=false
[   46236.7] key down: key="." key_char=Some(".") mods= composing=false held=false native=keyCode=0x2f Period
[   46237.0] input change: value="`12-=[]\\;',.かあ" composing=false
[   46535.2] key down: key="/" key_char=Some("/") mods= composing=false held=false native=keyCode=0x2c Slash
[   46535.5] input change: value="`12-=[]\\;',./かあ" composing=false
[   46822.3] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5d IntlYen
[   47113.4] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5e IntlRo
[   47410.1] key down: key="a" key_char=Some("a") mods= composing=false held=false native=keyCode=0x00 KeyA
[   47410.5] input change: value="`12-=[]\\;',./aかあ" composing=false
[   47697.8] key down: key="b" key_char=Some("b") mods= composing=false held=false native=keyCode=0x0b KeyB
[   47698.2] input change: value="`12-=[]\\;',./abかあ" composing=false
[   47984.3] key down: key="@" key_char=Some("@") mods= composing=false held=false native=keyCode=0x13 Digit2
[   47984.7] input change: value="`12-=[]\\;',./ab@かあ" composing=false
[   48267.1] key down: key="^" key_char=Some("^") mods= composing=false held=false native=keyCode=0x16 Digit6
[   48267.5] input change: value="`12-=[]\\;',./ab@^かあ" composing=false
[   48549.4] key down: key="_" key_char=Some("_") mods= composing=false held=false native=keyCode=0x1b Minus
[   48549.8] input change: value="`12-=[]\\;',./ab@^_かあ" composing=false
[   48838.3] key down: key=":" key_char=Some(":") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   48842.1] input change: value="`12-=[]\\;',./ab@^_:かあ" composing=false
[   49119.1] key down: key="\"" key_char=Some("\"") mods= composing=false held=false native=keyCode=0x27 Quote
[   49119.5] input change: value="`12-=[]\\;',./ab@^_:\"かあ" composing=false
[   49404.4] key down: key="" key_char=Some("") mods=shift composing=false held=false native=keyCode=0x5e IntlRo
[   50777.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   50777.4] action: hide (Esc)
[   50777.4] hide: copy=false value="`12-=[]\\;',./ab@^_:\"かあ" composing=false
[   51007.3] hide: frontmost 200 ms later = テキストエディット
[   52137.1] stats: renders since last=52 total=133 window=false hidden=false rss=n/a (measure with footprint/ps)
### done
```

## normal-os

```
[       0.3] start: Opts { kind: Normal, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("<scratch>/out/normal-os/spike.log") } pid=6147
[     250.8] hotkey "CmdOrCtrl+Shift+Space" registered
[    5313.0] toggle reached GPUI thread 0.1 ms after it was received
[    5313.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[    5478.9] show: first render 166.0 ms after toggle
[    5496.1] show: open_window returned 183.2 ms after toggle
[    5496.4] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    5525.2] show: first frame 212.3 ms after toggle (active=false)
[    5618.4] window active=true frontmost=mawok-gpui-spike
[    5621.1] input focus
[   13825.7] input change: value="かな" composing=false
[   16347.9] input change: value="かなかな" composing=false
[   18549.5] toggle reached GPUI thread 0.1 ms after it was received
[   18549.7] toggle from hotkey (frontmost=mawok-gpui-spike, token=false)
[   18549.7] action: copy and hide (hotkey)
[   18549.7] hide: copy=true value="かなかなみかくてい" composing=true
[   18578.7] window active=false frontmost=テキストエディット
[   18782.4] hide: frontmost 200 ms later = テキストエディット
[   19657.1] toggle reached GPUI thread 0.1 ms after it was received
[   19657.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   19660.8] show: OS show done 3.8 ms after toggle (active=false)
[   19664.2] show: first render 7.2 ms after toggle
[   19665.1] input blur
[   19678.7] window active=true frontmost=mawok-gpui-spike
[   19684.9] show: first frame 27.8 ms after toggle (active=true)
[   19685.6] input focus
[   21704.8] input change: value="みかくていあ" composing=false
[   22181.0] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   22181.0] action: hide (Esc)
[   22181.0] hide: copy=false value="みかくていあ" composing=false
[   22188.0] window active=false frontmost=テキストエディット
[   22397.2] hide: frontmost 200 ms later = テキストエディット
[   23254.3] toggle reached GPUI thread 0.1 ms after it was received
[   23254.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   23260.7] show: OS show done 6.4 ms after toggle (active=false)
[   23261.4] show: first render 7.2 ms after toggle
[   23262.2] input blur
[   23271.6] window active=true frontmost=mawok-gpui-spike
[   23275.3] show: first frame 21.0 ms after toggle (active=true)
[   23275.8] input focus
[   26243.3] input change: value="みかくていあか" composing=false
[   26888.8] window active=false frontmost=テキストエディット
[   26893.7] input blur
[   27049.1] action: hide (blur)
[   27049.3] hide: copy=false value="みかくていあか" composing=false
[   27265.5] hide: frontmost 200 ms later = テキストエディット
[   28080.7] toggle reached GPUI thread 0.1 ms after it was received
[   28080.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   28085.9] show: OS show done 5.3 ms after toggle (active=false)
[   28087.8] show: first render 7.2 ms after toggle
[   28096.5] window active=true frontmost=mawok-gpui-spike
[   28108.4] show: first frame 27.7 ms after toggle (active=true)
[   28108.9] input focus
[   29516.3] action: hide (close button)
[   29516.4] hide: copy=false value="みかくていあか" composing=false
[   29537.7] window active=false frontmost=テキストエディット
[   29748.0] hide: frontmost 200 ms later = テキストエディット
[   30256.5] stats: renders since last=83 total=83 window=true hidden=true rss=n/a (measure with footprint/ps)
[   30691.8] toggle reached GPUI thread 0.1 ms after it was received
[   30692.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   30697.2] show: OS show done 5.5 ms after toggle (active=false)
[   30698.9] show: first render 7.2 ms after toggle
[   30699.8] input blur
[   30709.2] window active=true frontmost=mawok-gpui-spike
[   30719.5] show: first frame 27.7 ms after toggle (active=true)
[   30720.0] input focus
[   31777.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   31777.9] action: hide (Esc)
[   31777.9] hide: copy=false value="みかくていあか" composing=false
[   31787.4] window active=false frontmost=テキストエディット
[   31994.3] hide: frontmost 200 ms later = テキストエディット
[   32896.3] toggle reached GPUI thread 0.1 ms after it was received
[   32896.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   32899.7] show: OS show done 3.4 ms after toggle (active=false)
[   32900.2] show: first render 4.0 ms after toggle
[   32900.8] input blur
[   32910.3] window active=true frontmost=mawok-gpui-spike
[   32920.9] show: first frame 24.6 ms after toggle (active=true)
[   32921.5] input focus
[   34026.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   34026.5] action: hide (Esc)
[   34026.6] hide: copy=false value="みかくていあか" composing=false
[   34031.4] window active=false frontmost=テキストエディット
[   34241.7] hide: frontmost 200 ms later = テキストエディット
[   35143.4] toggle reached GPUI thread 0.1 ms after it was received
[   35143.7] toggle from hotkey (frontmost=テキストエディット, token=false)
[   35146.7] show: OS show done 3.4 ms after toggle (active=false)
[   35150.2] show: first render 6.9 ms after toggle
[   35151.1] input blur
[   35160.5] window active=true frontmost=mawok-gpui-spike
[   35170.9] show: first frame 27.6 ms after toggle (active=true)
[   35171.4] input focus
[   36262.7] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   36262.7] action: hide (Esc)
[   36262.7] hide: copy=false value="みかくていあか" composing=false
[   36273.9] window active=false frontmost=テキストエディット
[   36477.8] hide: frontmost 200 ms later = テキストエディット
[   37344.6] toggle reached GPUI thread 0.1 ms after it was received
[   37344.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   37348.0] show: OS show done 3.5 ms after toggle (active=false)
[   37351.6] show: first render 7.1 ms after toggle
[   37352.6] input blur
[   37360.8] window active=true frontmost=mawok-gpui-spike
[   37372.4] show: first frame 27.9 ms after toggle (active=true)
[   37372.9] input focus
[   38480.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   38480.8] action: hide (Esc)
[   38480.8] hide: copy=false value="みかくていあか" composing=false
[   38487.7] window active=false frontmost=テキストエディット
[   38696.0] hide: frontmost 200 ms later = テキストエディット
[   39595.3] toggle reached GPUI thread 0.1 ms after it was received
[   39595.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   39598.7] show: OS show done 3.5 ms after toggle (active=false)
[   39601.6] show: first render 6.4 ms after toggle
[   39602.4] input blur
[   39611.5] window active=true frontmost=mawok-gpui-spike
[   39622.3] show: first frame 27.0 ms after toggle (active=true)
[   39623.3] input focus
[   40721.1] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   40721.1] action: hide (Esc)
[   40721.1] hide: copy=false value="みかくていあか" composing=false
[   40726.4] window active=false frontmost=テキストエディット
[   40935.1] hide: frontmost 200 ms later = テキストエディット
[   41844.6] toggle reached GPUI thread 0.1 ms after it was received
[   41844.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   41848.0] show: OS show done 3.5 ms after toggle (active=false)
[   41851.7] show: first render 7.1 ms after toggle
[   41852.5] input blur
[   41861.0] window active=true frontmost=mawok-gpui-spike
[   41879.3] show: first frame 34.7 ms after toggle (active=true)
[   41880.0] input focus
[   43583.5] key down: key="`" key_char=Some("`") mods= composing=false held=false native=keyCode=0x32 Backquote
[   43583.8] input change: value="みかくていあか`" composing=false
[   43901.4] key down: key="1" key_char=Some("1") mods= composing=false held=false native=keyCode=0x12 Digit1
[   43901.7] input change: value="みかくていあか`1" composing=false
[   44226.7] key down: key="2" key_char=Some("2") mods= composing=false held=false native=keyCode=0x13 Digit2
[   44227.0] input change: value="みかくていあか`12" composing=false
[   44504.4] key down: key="-" key_char=Some("-") mods= composing=false held=false native=keyCode=0x1b Minus
[   44504.7] input change: value="みかくていあか`12-" composing=false
[   44827.9] key down: key="=" key_char=Some("=") mods= composing=false held=false native=keyCode=0x18 Equal
[   44828.2] input change: value="みかくていあか`12-=" composing=false
[   45138.7] key down: key="[" key_char=Some("[") mods= composing=false held=false native=keyCode=0x21 BracketLeft
[   45139.1] input change: value="みかくていあか`12-=[" composing=false
[   45469.7] key down: key="]" key_char=Some("]") mods= composing=false held=false native=keyCode=0x1e BracketRight
[   45470.1] input change: value="みかくていあか`12-=[]" composing=false
[   45768.4] key down: key="\\" key_char=Some("\\") mods= composing=false held=false native=keyCode=0x2a Backslash
[   45768.7] input change: value="みかくていあか`12-=[]\\" composing=false
[   46062.5] key down: key=";" key_char=Some(";") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   46062.8] input change: value="みかくていあか`12-=[]\\;" composing=false
[   46349.1] key down: key="'" key_char=Some("'") mods= composing=false held=false native=keyCode=0x27 Quote
[   46349.5] input change: value="みかくていあか`12-=[]\\;'" composing=false
[   46668.8] key down: key="," key_char=Some(",") mods= composing=false held=false native=keyCode=0x2b Comma
[   46669.1] input change: value="みかくていあか`12-=[]\\;'," composing=false
[   46997.5] key down: key="." key_char=Some(".") mods= composing=false held=false native=keyCode=0x2f Period
[   46997.8] input change: value="みかくていあか`12-=[]\\;',." composing=false
[   47321.4] key down: key="/" key_char=Some("/") mods= composing=false held=false native=keyCode=0x2c Slash
[   47321.7] input change: value="みかくていあか`12-=[]\\;',./" composing=false
[   47650.3] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5d IntlYen
[   47962.8] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5e IntlRo
[   48277.3] key down: key="a" key_char=Some("a") mods= composing=false held=false native=keyCode=0x00 KeyA
[   48277.6] input change: value="みかくていあか`12-=[]\\;',./a" composing=false
[   48566.9] key down: key="b" key_char=Some("b") mods= composing=false held=false native=keyCode=0x0b KeyB
[   48567.3] input change: value="みかくていあか`12-=[]\\;',./ab" composing=false
[   48856.0] key down: key="@" key_char=Some("@") mods= composing=false held=false native=keyCode=0x13 Digit2
[   48856.3] input change: value="みかくていあか`12-=[]\\;',./ab@" composing=false
[   49191.9] key down: key="^" key_char=Some("^") mods= composing=false held=false native=keyCode=0x16 Digit6
[   49192.3] input change: value="みかくていあか`12-=[]\\;',./ab@^" composing=false
[   49512.6] key down: key="_" key_char=Some("_") mods= composing=false held=false native=keyCode=0x1b Minus
[   49512.9] input change: value="みかくていあか`12-=[]\\;',./ab@^_" composing=false
[   49810.2] key down: key=":" key_char=Some(":") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   49810.6] input change: value="みかくていあか`12-=[]\\;',./ab@^_:" composing=false
[   50110.0] key down: key="\"" key_char=Some("\"") mods= composing=false held=false native=keyCode=0x27 Quote
[   50110.4] input change: value="みかくていあか`12-=[]\\;',./ab@^_:\"" composing=false
[   50401.9] key down: key="" key_char=Some("") mods=shift composing=false held=false native=keyCode=0x5e IntlRo
[   51708.1] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   51708.1] action: hide (Esc)
[   51708.1] hide: copy=false value="みかくていあか`12-=[]\\;',./ab@^_:\"" composing=false
[   51725.6] window active=false frontmost=テキストエディット
[   51935.5] hide: frontmost 200 ms later = テキストエディット
[   53025.4] stats: renders since last=60 total=143 window=true hidden=true rss=n/a (measure with footprint/ps)
### done
```

## popup-close

```
[       0.4] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("<scratch>/out/popup-close/spike.log") } pid=49654
[     188.9] hotkey "CmdOrCtrl+Shift+Space" registered
[    5286.0] toggle reached GPUI thread 0.1 ms after it was received
[    5286.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[    5730.1] show: first render 444.2 ms after toggle
[    5740.3] show: open_window returned 454.4 ms after toggle
[    5745.2] activate_input_context: done
[    5745.3] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    5747.5] window active=true frontmost=テキストエディット
[    5756.9] show: first frame 471.0 ms after toggle (active=true)
[    6567.9] input change: value="k" composing=false
[    6672.9] input change: value="ka" composing=false
[    7696.1] input change: value="kan" composing=false
[    7806.1] input change: value="kanj" composing=false
[    7932.5] input change: value="kanji" composing=false
[    8728.9] input change: value="kanji " composing=false
[    9451.9] input change: value="kanji  " composing=false
[   10488.8] input change: value="kanji   " composing=false
[   11337.2] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   11337.3] action: hide (Esc)
[   11337.3] hide: copy=false value="kanji   " composing=false
[   11571.6] hide: frontmost 200 ms later = テキストエディット
[   18526.7] toggle reached GPUI thread 0.1 ms after it was received
[   18526.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   18538.1] show: first render 11.4 ms after toggle
[   18539.0] show: open_window returned 12.4 ms after toggle
[   18539.2] activate_input_context: done
[   18539.2] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   18539.6] window active=true frontmost=テキストエディット
[   18548.2] show: first frame 21.6 ms after toggle (active=true)
[   19617.0] toggle reached GPUI thread 0.1 ms after it was received
[   19617.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   19617.2] action: copy and hide (hotkey)
[   19617.2] hide: copy=true value="kanji   " composing=false
[   19832.5] hide: frontmost 200 ms later = テキストエディット
[   23063.3] toggle reached GPUI thread 0.1 ms after it was received
[   23063.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[   23078.1] show: first render 14.9 ms after toggle
[   23079.0] show: open_window returned 15.7 ms after toggle
[   23079.1] activate_input_context: done
[   23079.1] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   23083.3] show: first frame 20.1 ms after toggle (active=true)
[   23085.7] window active=true frontmost=テキストエディット
[   25171.9] input change: value="k" composing=false
[   25280.6] input change: value="ka" composing=false
[   26060.9] input change: value="ka\n" composing=false
[   26061.0] input PressEnter secondary=false shift=false composing=false
[   26704.6] window active=false frontmost=テキストエディット
[   26710.8] input blur
[   26863.0] action: hide (blur)
[   26863.2] hide: copy=false value="ka\n" composing=false
[   27074.4] hide: frontmost 200 ms later = テキストエディット
[   27957.8] toggle reached GPUI thread 2.6 ms after it was received
[   27958.0] toggle from hotkey (frontmost=テキストエディット, token=false)
[   27966.6] show: first render 11.4 ms after toggle
[   27967.4] show: open_window returned 12.1 ms after toggle
[   27967.5] activate_input_context: done
[   27967.5] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   27971.5] show: first frame 16.3 ms after toggle (active=true)
[   27973.8] window active=true frontmost=テキストエディット
[   29449.1] action: hide (close button)
[   29449.1] hide: copy=false value="ka\n" composing=false
[   29664.7] hide: frontmost 200 ms later = テキストエディット
[   30192.3] stats: renders since last=40 total=40 window=false hidden=false rss=n/a (measure with footprint/ps)
[   30634.0] toggle reached GPUI thread 0.1 ms after it was received
[   30634.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   30647.1] show: first render 13.2 ms after toggle
[   30647.8] show: open_window returned 13.9 ms after toggle
[   30647.9] activate_input_context: done
[   30647.9] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   30651.9] show: first frame 18.0 ms after toggle (active=true)
[   30653.9] window active=true frontmost=テキストエディット
[   31724.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   31724.6] action: hide (Esc)
[   31724.6] hide: copy=false value="ka\n" composing=false
[   31942.5] hide: frontmost 200 ms later = テキストエディット
[   32869.9] toggle reached GPUI thread 0.1 ms after it was received
[   32870.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   32886.0] show: first render 16.2 ms after toggle
[   32886.8] show: open_window returned 16.9 ms after toggle
[   32886.9] activate_input_context: done
[   32886.9] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   32890.7] show: first frame 20.8 ms after toggle (active=true)
[   32892.8] window active=true frontmost=テキストエディット
[   33995.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   33995.9] action: hide (Esc)
[   33995.9] hide: copy=false value="ka\n" composing=false
[   34210.7] hide: frontmost 200 ms later = テキストエディット
[   35130.9] toggle reached GPUI thread 0.1 ms after it was received
[   35131.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   35139.5] show: first render 8.6 ms after toggle
[   35140.3] show: open_window returned 9.4 ms after toggle
[   35140.4] activate_input_context: done
[   35140.4] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   35140.8] window active=true frontmost=テキストエディット
[   35144.7] show: first frame 13.8 ms after toggle (active=true)
[   36246.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   36246.5] action: hide (Esc)
[   36246.5] hide: copy=false value="ka\n" composing=false
[   36461.3] hide: frontmost 200 ms later = テキストエディット
[   37402.5] toggle reached GPUI thread 0.1 ms after it was received
[   37402.7] toggle from hotkey (frontmost=テキストエディット, token=false)
[   37413.8] show: first render 11.5 ms after toggle
[   37414.8] show: open_window returned 12.4 ms after toggle
[   37414.9] activate_input_context: done
[   37414.9] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   37420.0] show: first frame 17.6 ms after toggle (active=true)
[   37422.5] window active=true frontmost=テキストエディット
[   38467.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   38467.7] action: hide (Esc)
[   38467.7] hide: copy=false value="ka\n" composing=false
[   38686.0] hide: frontmost 200 ms later = テキストエディット
[   39619.9] toggle reached GPUI thread 0.1 ms after it was received
[   39620.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   39636.2] show: first render 16.3 ms after toggle
[   39637.0] show: open_window returned 17.1 ms after toggle
[   39637.1] activate_input_context: done
[   39637.1] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   39641.4] show: first frame 21.5 ms after toggle (active=true)
[   39643.5] window active=true frontmost=テキストエディット
[   40731.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   40731.5] action: hide (Esc)
[   40731.5] hide: copy=false value="ka\n" composing=false
[   40949.8] hide: frontmost 200 ms later = テキストエディット
[   41822.4] toggle reached GPUI thread 0.1 ms after it was received
[   41822.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[   41831.8] show: first render 9.5 ms after toggle
[   41832.5] show: open_window returned 10.2 ms after toggle
[   41832.6] activate_input_context: done
[   41832.6] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   41836.4] show: first frame 14.1 ms after toggle (active=true)
[   41838.2] window active=true frontmost=テキストエディット
[   43538.2] key down: key="`" key_char=Some("`") mods= composing=false held=false native=keyCode=0x32 Backquote
[   43538.4] input change: value="`ka\n" composing=false
[   43849.8] key down: key="1" key_char=Some("1") mods= composing=false held=false native=keyCode=0x12 Digit1
[   43850.0] input change: value="`1ka\n" composing=false
[   44171.9] key down: key="2" key_char=Some("2") mods= composing=false held=false native=keyCode=0x13 Digit2
[   44172.1] input change: value="`12ka\n" composing=false
[   44460.3] key down: key="-" key_char=Some("-") mods= composing=false held=false native=keyCode=0x1b Minus
[   44460.6] input change: value="`12-ka\n" composing=false
[   44749.9] key down: key="=" key_char=Some("=") mods= composing=false held=false native=keyCode=0x18 Equal
[   44750.0] input change: value="`12-=ka\n" composing=false
[   45092.3] key down: key="[" key_char=Some("[") mods= composing=false held=false native=keyCode=0x21 BracketLeft
[   45092.6] input change: value="`12-=[ka\n" composing=false
[   45379.2] key down: key="]" key_char=Some("]") mods= composing=false held=false native=keyCode=0x1e BracketRight
[   45379.5] input change: value="`12-=[]ka\n" composing=false
[   45655.6] key down: key="\\" key_char=Some("\\") mods= composing=false held=false native=keyCode=0x2a Backslash
[   45655.9] input change: value="`12-=[]\\ka\n" composing=false
[   45967.3] key down: key=";" key_char=Some(";") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   45967.6] input change: value="`12-=[]\\;ka\n" composing=false
[   46252.0] key down: key="'" key_char=Some("'") mods= composing=false held=false native=keyCode=0x27 Quote
[   46252.2] input change: value="`12-=[]\\;'ka\n" composing=false
[   46567.8] key down: key="," key_char=Some(",") mods= composing=false held=false native=keyCode=0x2b Comma
[   46568.1] input change: value="`12-=[]\\;',ka\n" composing=false
[   46885.2] key down: key="." key_char=Some(".") mods= composing=false held=false native=keyCode=0x2f Period
[   46885.5] input change: value="`12-=[]\\;',.ka\n" composing=false
[   47200.0] key down: key="/" key_char=Some("/") mods= composing=false held=false native=keyCode=0x2c Slash
[   47200.4] input change: value="`12-=[]\\;',./ka\n" composing=false
[   47515.8] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5d IntlYen
[   47794.7] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5e IntlRo
[   48117.8] key down: key="a" key_char=Some("a") mods= composing=false held=false native=keyCode=0x00 KeyA
[   48118.0] input change: value="`12-=[]\\;',./aka\n" composing=false
[   48433.6] key down: key="b" key_char=Some("b") mods= composing=false held=false native=keyCode=0x0b KeyB
[   48433.9] input change: value="`12-=[]\\;',./abka\n" composing=false
[   48747.4] key down: key="@" key_char=Some("@") mods= composing=false held=false native=keyCode=0x13 Digit2
[   48747.7] input change: value="`12-=[]\\;',./ab@ka\n" composing=false
[   49071.7] key down: key="^" key_char=Some("^") mods= composing=false held=false native=keyCode=0x16 Digit6
[   49072.0] input change: value="`12-=[]\\;',./ab@^ka\n" composing=false
[   49357.6] key down: key="_" key_char=Some("_") mods= composing=false held=false native=keyCode=0x1b Minus
[   49357.9] input change: value="`12-=[]\\;',./ab@^_ka\n" composing=false
[   49679.0] key down: key=":" key_char=Some(":") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   49679.3] input change: value="`12-=[]\\;',./ab@^_:ka\n" composing=false
[   49988.1] key down: key="\"" key_char=Some("\"") mods= composing=false held=false native=keyCode=0x27 Quote
[   49988.4] input change: value="`12-=[]\\;',./ab@^_:\"ka\n" composing=false
[   50307.6] key down: key="" key_char=Some("") mods=shift composing=false held=false native=keyCode=0x5e IntlRo
[   51083.3] input change: value="`12-=[]\\;',./ab@^_:\"\u{10}ka\n" composing=false
[   51575.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   51575.8] action: hide (Esc)
[   51575.8] hide: copy=false value="`12-=[]\\;',./ab@^_:\"\u{10}ka\n" composing=false
[   51803.8] hide: frontmost 200 ms later = テキストエディット
[   52926.2] stats: renders since last=60 total=100 window=false hidden=false rss=n/a (measure with footprint/ps)
### done
```

## popup-os

```
[       0.3] start: Opts { kind: PopUp, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("<scratch>/out/popup-os/spike.log") } pid=53461
[     183.9] hotkey "CmdOrCtrl+Shift+Space" registered
[    6146.7] toggle reached GPUI thread 0.1 ms after it was received
[    6146.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[    6199.5] show: first render 52.9 ms after toggle
[    6208.1] show: open_window returned 61.5 ms after toggle
[    6218.6] activate_input_context: done
[    6218.6] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    6229.0] show: first frame 82.4 ms after toggle (active=true)
[    6237.1] window active=true frontmost=テキストエディット
[    7440.3] input change: value="k" composing=false
[    7540.7] input change: value="ka" composing=false
[    8551.6] input change: value="kan" composing=false
[    8654.0] input change: value="kanj" composing=false
[    8772.4] input change: value="kanji" composing=false
[    9543.0] input change: value="kanji " composing=false
[   10266.5] input change: value="kanji  " composing=false
[   11348.3] input change: value="kanji   " composing=false
[   12251.7] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   12251.7] action: hide (Esc)
[   12251.7] hide: copy=false value="kanji   " composing=false
[   12276.6] window active=false frontmost=テキストエディット
[   12487.4] hide: frontmost 200 ms later = テキストエディット
[   19429.0] toggle reached GPUI thread 0.1 ms after it was received
[   19429.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[   19430.2] show: first render 1.3 ms after toggle
[   19431.0] input blur
[   19431.6] activate_input_context: done
[   19431.6] show: OS show done 2.6 ms after toggle (active=false)
[   19433.5] window active=true frontmost=テキストエディット
[   19452.4] show: first frame 23.5 ms after toggle (active=true)
[   19452.9] input focus
[   20478.1] toggle reached GPUI thread 0.1 ms after it was received
[   20478.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[   20478.2] action: copy and hide (hotkey)
[   20478.2] hide: copy=true value="kanji   " composing=false
[   20485.7] window active=false frontmost=テキストエディット
[   20695.4] hide: frontmost 200 ms later = テキストエディット
[   24042.8] toggle reached GPUI thread 0.1 ms after it was received
[   24042.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   24044.6] show: first render 1.9 ms after toggle
[   24045.4] input blur
[   24046.2] activate_input_context: done
[   24046.2] show: OS show done 3.5 ms after toggle (active=false)
[   24046.5] window active=true frontmost=テキストエディット
[   24063.5] show: first frame 20.8 ms after toggle (active=true)
[   24064.0] input focus
[   26177.9] input change: value="k" composing=false
[   26289.2] input change: value="ka" composing=false
[   27078.8] input change: value="ka\n" composing=false
[   27078.8] input PressEnter secondary=false shift=false composing=false
[   27751.0] window active=false frontmost=テキストエディット
[   27758.6] input blur
[   27910.9] action: hide (blur)
[   27910.9] hide: copy=false value="ka\n" composing=false
[   28128.3] hide: frontmost 200 ms later = テキストエディット
[   28994.2] toggle reached GPUI thread 0.1 ms after it was received
[   28994.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   28996.3] show: first render 2.2 ms after toggle
[   28997.7] activate_input_context: done
[   28997.7] show: OS show done 3.6 ms after toggle (active=false)
[   28998.0] window active=true frontmost=テキストエディット
[   29021.8] show: first frame 27.7 ms after toggle (active=true)
[   29022.3] input focus
[   30189.1] stats: renders since last=42 total=42 window=true hidden=false rss=n/a (measure with footprint/ps)
[   30420.3] action: hide (close button)
[   30420.4] hide: copy=false value="ka\n" composing=false
[   30438.0] window active=false frontmost=テキストエディット
[   30647.3] hide: frontmost 200 ms later = テキストエディット
[   31609.2] toggle reached GPUI thread 0.1 ms after it was received
[   31609.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   31610.8] show: first render 1.7 ms after toggle
[   31611.6] input blur
[   31615.5] activate_input_context: done
[   31615.6] show: OS show done 6.5 ms after toggle (active=false)
[   31617.5] window active=true frontmost=テキストエディット
[   31633.0] show: first frame 23.9 ms after toggle (active=true)
[   31633.4] input focus
[   32732.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   32733.0] action: hide (Esc)
[   32733.0] hide: copy=false value="ka\n" composing=false
[   32735.9] window active=false frontmost=テキストエディット
[   32949.1] hide: frontmost 200 ms later = テキストエディット
[   33876.1] toggle reached GPUI thread 0.1 ms after it was received
[   33876.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   33877.9] show: first render 1.9 ms after toggle
[   33878.5] input blur
[   33879.0] activate_input_context: done
[   33879.0] show: OS show done 3.0 ms after toggle (active=false)
[   33879.4] window active=true frontmost=テキストエディット
[   33896.9] show: first frame 20.8 ms after toggle (active=true)
[   33897.4] input focus
[   34994.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   34994.4] action: hide (Esc)
[   34994.4] hide: copy=false value="ka\n" composing=false
[   34997.6] window active=false frontmost=テキストエディット
[   35211.6] hide: frontmost 200 ms later = テキストエディット
[   36140.0] toggle reached GPUI thread 0.1 ms after it was received
[   36140.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[   36144.2] show: first render 4.2 ms after toggle
[   36144.9] input blur
[   36145.4] activate_input_context: done
[   36145.4] show: OS show done 5.5 ms after toggle (active=false)
[   36145.7] window active=true frontmost=テキストエディット
[   36167.7] show: first frame 27.7 ms after toggle (active=true)
[   36168.1] input focus
[   37211.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   37211.3] action: hide (Esc)
[   37211.3] hide: copy=false value="ka\n" composing=false
[   37214.9] window active=false frontmost=テキストエディット
[   37428.3] hide: frontmost 200 ms later = テキストエディット
[   38355.3] toggle reached GPUI thread 0.1 ms after it was received
[   38356.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   38357.1] show: first render 1.9 ms after toggle
[   38357.5] input blur
[   38358.2] activate_input_context: done
[   38358.2] show: OS show done 3.0 ms after toggle (active=false)
[   38358.5] window active=true frontmost=テキストエディット
[   38382.9] show: first frame 27.7 ms after toggle (active=true)
[   38383.4] input focus
[   39480.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   39480.6] action: hide (Esc)
[   39480.6] hide: copy=false value="ka\n" composing=false
[   39486.3] window active=false frontmost=テキストエディット
[   39699.1] hide: frontmost 200 ms later = テキストエディット
[   40623.9] toggle reached GPUI thread 0.1 ms after it was received
[   40624.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   40625.1] show: first render 1.2 ms after toggle
[   40625.5] input blur
[   40626.0] activate_input_context: done
[   40626.0] show: OS show done 2.2 ms after toggle (active=false)
[   40628.2] window active=true frontmost=テキストエディット
[   40646.9] show: first frame 23.0 ms after toggle (active=true)
[   40647.3] input focus
[   41737.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   41737.4] action: hide (Esc)
[   41737.4] hide: copy=false value="ka\n" composing=false
[   41740.3] window active=false frontmost=テキストエディット
[   41953.0] hide: frontmost 200 ms later = テキストエディット
[   42834.5] toggle reached GPUI thread 0.1 ms after it was received
[   42834.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   42838.8] show: first render 4.4 ms after toggle
[   42839.3] input blur
[   42840.0] activate_input_context: done
[   42840.0] show: OS show done 5.6 ms after toggle (active=false)
[   42840.3] window active=true frontmost=テキストエディット
[   42862.1] show: first frame 27.7 ms after toggle (active=true)
[   42862.6] input focus
[   44582.5] key down: key="`" key_char=Some("`") mods= composing=false held=false native=keyCode=0x32 Backquote
[   44582.7] input change: value="ka\n`" composing=false
[   44897.2] key down: key="1" key_char=Some("1") mods= composing=false held=false native=keyCode=0x12 Digit1
[   44897.4] input change: value="ka\n`1" composing=false
[   45216.6] key down: key="2" key_char=Some("2") mods= composing=false held=false native=keyCode=0x13 Digit2
[   45216.9] input change: value="ka\n`12" composing=false
[   45529.7] key down: key="-" key_char=Some("-") mods= composing=false held=false native=keyCode=0x1b Minus
[   45529.8] input change: value="ka\n`12-" composing=false
[   45849.7] key down: key="=" key_char=Some("=") mods= composing=false held=false native=keyCode=0x18 Equal
[   45849.9] input change: value="ka\n`12-=" composing=false
[   46133.2] key down: key="[" key_char=Some("[") mods= composing=false held=false native=keyCode=0x21 BracketLeft
[   46133.5] input change: value="ka\n`12-=[" composing=false
[   46435.8] key down: key="]" key_char=Some("]") mods= composing=false held=false native=keyCode=0x1e BracketRight
[   46436.1] input change: value="ka\n`12-=[]" composing=false
[   46732.5] key down: key="\\" key_char=Some("\\") mods= composing=false held=false native=keyCode=0x2a Backslash
[   46732.8] input change: value="ka\n`12-=[]\\" composing=false
[   47053.9] key down: key=";" key_char=Some(";") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   47054.1] input change: value="ka\n`12-=[]\\;" composing=false
[   47383.2] key down: key="'" key_char=Some("'") mods= composing=false held=false native=keyCode=0x27 Quote
[   47383.5] input change: value="ka\n`12-=[]\\;'" composing=false
[   47700.6] key down: key="," key_char=Some(",") mods= composing=false held=false native=keyCode=0x2b Comma
[   47700.9] input change: value="ka\n`12-=[]\\;'," composing=false
[   48036.0] key down: key="." key_char=Some(".") mods= composing=false held=false native=keyCode=0x2f Period
[   48036.3] input change: value="ka\n`12-=[]\\;',." composing=false
[   48362.6] key down: key="/" key_char=Some("/") mods= composing=false held=false native=keyCode=0x2c Slash
[   48362.9] input change: value="ka\n`12-=[]\\;',./" composing=false
[   48695.7] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5d IntlYen
[   49018.5] key down: key="" key_char=Some("") mods= composing=false held=false native=keyCode=0x5e IntlRo
[   49306.8] key down: key="a" key_char=Some("a") mods= composing=false held=false native=keyCode=0x00 KeyA
[   49307.1] input change: value="ka\n`12-=[]\\;',./a" composing=false
[   49633.5] key down: key="b" key_char=Some("b") mods= composing=false held=false native=keyCode=0x0b KeyB
[   49633.7] input change: value="ka\n`12-=[]\\;',./ab" composing=false
[   49952.7] key down: key="@" key_char=Some("@") mods= composing=false held=false native=keyCode=0x13 Digit2
[   49953.0] input change: value="ka\n`12-=[]\\;',./ab@" composing=false
[   50265.1] key down: key="^" key_char=Some("^") mods= composing=false held=false native=keyCode=0x16 Digit6
[   50265.5] input change: value="ka\n`12-=[]\\;',./ab@^" composing=false
[   50578.0] key down: key="_" key_char=Some("_") mods= composing=false held=false native=keyCode=0x1b Minus
[   50578.3] input change: value="ka\n`12-=[]\\;',./ab@^_" composing=false
[   50891.3] key down: key=":" key_char=Some(":") mods= composing=false held=false native=keyCode=0x29 Semicolon
[   50891.6] input change: value="ka\n`12-=[]\\;',./ab@^_:" composing=false
[   51216.9] key down: key="\"" key_char=Some("\"") mods= composing=false held=false native=keyCode=0x27 Quote
[   51217.2] input change: value="ka\n`12-=[]\\;',./ab@^_:\"" composing=false
[   51536.0] key down: key="" key_char=Some("") mods=shift composing=false held=false native=keyCode=0x5e IntlRo
[   52352.1] input change: value="ka\n`12-=[]\\;',./ab@^_:\"\u{10}" composing=false
[   52839.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   52839.4] action: hide (Esc)
[   52839.4] hide: copy=false value="ka\n`12-=[]\\;',./ab@^_:\"\u{10}" composing=false
[   52860.5] window active=false frontmost=テキストエディット
[   53071.0] hide: frontmost 200 ms later = テキストエディット
[   54191.1] stats: renders since last=61 total=103 window=true hidden=true rss=n/a (measure with footprint/ps)
### done
```

## popup の追加の確かめ（pk）

```
[       0.3] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("pk.log") } pid=56191
[     188.8] hotkey "CmdOrCtrl+Shift+Space" registered
[    2485.1] toggle reached GPUI thread 0.1 ms after it was received
[    2485.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[    2546.8] show: first render 61.8 ms after toggle
[    2561.0] show: open_window returned 76.0 ms after toggle
[    2566.6] activate_input_context: done
[    2566.6] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    2576.1] show: first frame 91.1 ms after toggle (active=true)
[    2584.8] window active=true frontmost=テキストエディット
[    3760.2] input change: value="k" composing=false
[    3864.3] input change: value="ka" composing=false
[    4576.3] input change: value="ka\u{10}" composing=false
[    5329.0] input change: value="ka\u{10}k" composing=false
[    5437.0] input change: value="ka\u{10}ka" composing=false
[    6690.9] input change: value="ka\u{10}ka\u{10}" composing=false
[    7175.1] input change: value="ka\u{10}ka\u{10}k" composing=false
[    7284.3] input change: value="ka\u{10}ka\u{10}ka" composing=false
[    7988.2] input change: value="ka\u{10}ka\u{10}ka\n" composing=false
[    7988.3] input PressEnter secondary=false shift=false composing=false
[    8478.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[    8478.4] action: hide (Esc)
[    8478.4] hide: copy=false value="ka\u{10}ka\u{10}ka\n" composing=false
[    8707.8] hide: frontmost 200 ms later = テキストエディット
[   30194.6] stats: renders since last=23 total=23 window=false hidden=false rss=n/a (measure with footprint/ps)
```

## popup の追加の確かめ（pk3）

```
[       0.2] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("pk3.log") } pid=61888
[     162.1] hotkey "CmdOrCtrl+Shift+Space" registered
[    2822.8] toggle reached GPUI thread 0.1 ms after it was received
[    2823.0] toggle from hotkey (frontmost=テキストエディット, token=false)
[    2884.0] show: first render 61.3 ms after toggle
[    2893.7] show: open_window returned 71.0 ms after toggle
[    2899.7] activate_input_context: done
[    2899.8] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    2910.4] show: first frame 87.7 ms after toggle (active=true)
[    2918.6] window active=true frontmost=テキストエディット
[    5661.8] input change: value="か" composing=false
[    6151.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[    6151.5] action: hide (Esc)
[    6151.5] hide: copy=false value="か" composing=false
[    6378.9] hide: frontmost 200 ms later = テキストエディット
```

## 常駐（idle-close / idle-os）

```
[       0.1] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("out/idle/close.log") } pid=65689
[     157.8] hotkey "CmdOrCtrl+Shift+Space" registered
[    3585.7] toggle reached GPUI thread 0.1 ms after it was received
[    3585.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[    3639.2] show: first render 53.6 ms after toggle
[    3646.8] show: open_window returned 61.2 ms after toggle
[    3647.0] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    3672.2] show: first frame 86.6 ms after toggle (active=false)
[    3708.9] window active=true frontmost=mawok-gpui-spike
[    3711.3] input focus
[    4706.8] stats: renders since last=4 total=4 window=true hidden=false rss=n/a (measure with footprint/ps)
[   30163.1] stats: renders since last=48 total=52 window=true hidden=false rss=n/a (measure with footprint/ps)
[   34725.3] stats: renders since last=9 total=61 window=true hidden=false rss=n/a (measure with footprint/ps)
[   35202.2] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   35202.2] action: hide (Esc)
[   35202.2] hide: copy=false value="" composing=false
[   35427.2] hide: frontmost 200 ms later = テキストエディット
[   36330.9] stats: renders since last=3 total=64 window=false hidden=false rss=n/a (measure with footprint/ps)
[   60164.4] stats: renders since last=0 total=64 window=false hidden=false rss=n/a (measure with footprint/ps)
[   66345.2] stats: renders since last=0 total=64 window=false hidden=false rss=n/a (measure with footprint/ps)
[   66812.7] toggle reached GPUI thread 0.1 ms after it was received
[   66812.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   66832.3] show: first render 19.7 ms after toggle
[   66833.3] show: open_window returned 20.6 ms after toggle
[   66833.4] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   66847.3] show: first frame 34.7 ms after toggle (active=false)
[   66858.4] window active=true frontmost=mawok-gpui-spike
[   66871.7] input focus
[   67640.7] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   67640.8] action: hide (Esc)
[   67640.8] hide: copy=false value="" composing=false
[   67855.0] hide: frontmost 200 ms later = テキストエディット
[   68467.1] toggle reached GPUI thread 0.1 ms after it was received
[   68467.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   68479.5] show: first render 12.5 ms after toggle
[   68480.5] show: open_window returned 13.5 ms after toggle
[   68480.6] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   68493.5] show: first frame 26.4 ms after toggle (active=false)
[   68506.5] window active=true frontmost=mawok-gpui-spike
[   68514.9] input focus
[   69311.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   69311.5] action: hide (Esc)
[   69311.5] hide: copy=false value="" composing=false
[   69524.6] hide: frontmost 200 ms later = テキストエディット
[   70152.6] toggle reached GPUI thread 0.1 ms after it was received
[   70152.9] toggle from hotkey (frontmost=テキストエディット, token=false)
[   70165.9] show: first render 13.4 ms after toggle
[   70166.9] show: open_window returned 14.4 ms after toggle
[   70167.0] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   70179.9] show: first frame 27.4 ms after toggle (active=false)
[   70190.0] window active=true frontmost=mawok-gpui-spike
[   70204.6] input focus
[   70978.7] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   70978.7] action: hide (Esc)
[   70978.7] hide: copy=false value="" composing=false
[   71195.1] hide: frontmost 200 ms later = テキストエディット
[   71802.1] toggle reached GPUI thread 0.1 ms after it was received
[   71802.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   71810.9] show: first render 8.9 ms after toggle
[   71811.8] show: open_window returned 9.7 ms after toggle
[   71811.8] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   71819.0] show: first frame 16.9 ms after toggle (active=false)
[   71838.2] window active=true frontmost=mawok-gpui-spike
[   71848.3] input focus
[   72641.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   72641.6] action: hide (Esc)
[   72641.6] hide: copy=false value="" composing=false
[   72855.3] hide: frontmost 200 ms later = テキストエディット
[   73481.4] toggle reached GPUI thread 0.1 ms after it was received
[   73481.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   73492.9] show: first render 11.5 ms after toggle
[   73493.8] show: open_window returned 12.5 ms after toggle
[   73493.9] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   73503.1] show: first frame 21.8 ms after toggle (active=false)
[   73514.7] window active=true frontmost=mawok-gpui-spike
[   73528.9] input focus
[   74314.1] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   74314.1] action: hide (Esc)
[   74314.1] hide: copy=false value="" composing=false
[   74528.7] hide: frontmost 200 ms later = テキストエディット
[   75125.0] toggle reached GPUI thread 0.1 ms after it was received
[   75125.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   75138.8] show: first render 13.9 ms after toggle
[   75139.7] show: open_window returned 14.8 ms after toggle
[   75139.8] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   75152.2] show: first frame 27.3 ms after toggle (active=false)
[   75165.6] window active=true frontmost=mawok-gpui-spike
[   75174.8] input focus
[   75925.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   75925.7] action: hide (Esc)
[   75925.7] hide: copy=false value="" composing=false
[   76139.9] hide: frontmost 200 ms later = テキストエディット
[   76764.8] toggle reached GPUI thread 0.1 ms after it was received
[   76765.0] toggle from hotkey (frontmost=テキストエディット, token=false)
[   76777.1] show: first render 12.4 ms after toggle
[   76778.2] show: open_window returned 13.4 ms after toggle
[   76778.3] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   76790.7] show: first frame 26.0 ms after toggle (active=false)
[   76800.8] window active=true frontmost=mawok-gpui-spike
[   76813.8] input focus
[   77605.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   77605.9] action: hide (Esc)
[   77605.9] hide: copy=false value="" composing=false
[   77824.2] hide: frontmost 200 ms later = テキストエディット
[   78451.2] toggle reached GPUI thread 0.1 ms after it was received
[   78451.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[   78460.1] show: first render 8.9 ms after toggle
[   78461.0] show: open_window returned 9.8 ms after toggle
[   78461.1] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   78470.6] show: first frame 19.4 ms after toggle (active=false)
[   78482.0] window active=true frontmost=mawok-gpui-spike
[   78494.4] input focus
[   79230.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   79230.8] action: hide (Esc)
[   79230.8] hide: copy=false value="" composing=false
[   79445.0] hide: frontmost 200 ms later = テキストエディット
[   80017.6] toggle reached GPUI thread 0.1 ms after it was received
[   80017.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   80028.6] show: first render 11.1 ms after toggle
[   80029.5] show: open_window returned 12.1 ms after toggle
[   80029.7] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   80044.6] show: first frame 27.1 ms after toggle (active=false)
[   80054.8] window active=true frontmost=mawok-gpui-spike
[   80063.9] input focus
[   80856.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   80856.6] action: hide (Esc)
[   80856.6] hide: copy=false value="" composing=false
[   81070.7] hide: frontmost 200 ms later = テキストエディット
[   81684.7] toggle reached GPUI thread 0.1 ms after it was received
[   81685.0] toggle from hotkey (frontmost=テキストエディット, token=false)
[   81693.2] show: first render 8.6 ms after toggle
[   81694.0] show: open_window returned 9.4 ms after toggle
[   81694.1] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   81701.7] show: first frame 17.1 ms after toggle (active=false)
[   81719.7] window active=true frontmost=mawok-gpui-spike
[   81730.3] input focus
[   82467.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   82467.3] action: hide (Esc)
[   82467.3] hide: copy=false value="" composing=false
[   82680.7] hide: frontmost 200 ms later = テキストエディット
```

```
[       0.3] start: Opts { kind: Normal, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("out/idle/os.log") } pid=67720
[     191.1] hotkey "CmdOrCtrl+Shift+Space" registered
[    3500.4] toggle reached GPUI thread 0.1 ms after it was received
[    3500.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[    3559.1] show: first render 58.8 ms after toggle
[    3567.6] show: open_window returned 67.4 ms after toggle
[    3567.8] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    3586.4] show: first frame 86.1 ms after toggle (active=false)
[    3629.9] window active=true frontmost=mawok-gpui-spike
[    3640.3] input focus
[    4633.5] stats: renders since last=4 total=4 window=true hidden=false rss=n/a (measure with footprint/ps)
[   30196.3] stats: renders since last=49 total=53 window=true hidden=false rss=n/a (measure with footprint/ps)
[   34655.2] stats: renders since last=8 total=61 window=true hidden=false rss=n/a (measure with footprint/ps)
[   35092.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   35092.6] action: hide (Esc)
[   35092.6] hide: copy=false value="" composing=false
[   35119.7] window active=false frontmost=テキストエディット
[   35321.0] hide: frontmost 200 ms later = テキストエディット
[   36222.7] stats: renders since last=3 total=64 window=true hidden=true rss=n/a (measure with footprint/ps)
[   60198.6] stats: renders since last=0 total=64 window=true hidden=true rss=n/a (measure with footprint/ps)
[   66241.5] stats: renders since last=0 total=64 window=true hidden=true rss=n/a (measure with footprint/ps)
[   66690.4] toggle reached GPUI thread 0.1 ms after it was received
[   66690.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   66693.7] show: OS show done 3.4 ms after toggle (active=false)
[   66694.9] show: first render 4.6 ms after toggle
[   66696.0] input blur
[   66707.5] window active=true frontmost=mawok-gpui-spike
[   66722.9] show: first frame 32.7 ms after toggle (active=true)
[   66723.4] input focus
[   67522.7] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   67522.7] action: hide (Esc)
[   67522.7] hide: copy=false value="" composing=false
[   67526.8] window active=false frontmost=テキストエディット
[   67737.6] hide: frontmost 200 ms later = テキストエディット
[   68355.5] toggle reached GPUI thread 0.1 ms after it was received
[   68355.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[   68358.6] show: OS show done 3.1 ms after toggle (active=false)
[   68361.5] show: first render 6.0 ms after toggle
[   68361.9] input blur
[   68371.6] window active=true frontmost=mawok-gpui-spike
[   68375.7] show: first frame 20.3 ms after toggle (active=true)
[   68376.2] input focus
[   69189.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   69189.4] action: hide (Esc)
[   69189.5] hide: copy=false value="" composing=false
[   69197.1] window active=false frontmost=テキストエディット
[   69404.3] hide: frontmost 200 ms later = テキストエディット
[   70021.1] toggle reached GPUI thread 0.1 ms after it was received
[   70021.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   70024.2] show: OS show done 3.2 ms after toggle (active=false)
[   70028.3] show: first render 7.2 ms after toggle
[   70028.7] input blur
[   70038.4] window active=true frontmost=mawok-gpui-spike
[   70048.8] show: first frame 27.8 ms after toggle (active=true)
[   70049.4] input focus
[   70838.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   70838.4] action: hide (Esc)
[   70838.4] hide: copy=false value="" composing=false
[   70844.4] window active=false frontmost=テキストエディット
[   71053.9] hide: frontmost 200 ms later = テキストエディット
[   71685.3] toggle reached GPUI thread 0.1 ms after it was received
[   71685.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   71688.3] show: OS show done 3.1 ms after toggle (active=false)
[   71688.6] show: first render 3.4 ms after toggle
[   71689.1] input blur
[   71696.8] window active=true frontmost=mawok-gpui-spike
[   71709.1] show: first frame 23.9 ms after toggle (active=true)
[   71709.5] input focus
[   72508.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   72508.8] action: hide (Esc)
[   72508.8] hide: copy=false value="" composing=false
[   72518.0] window active=false frontmost=テキストエディット
[   72726.7] hide: frontmost 200 ms later = テキストエディット
[   73362.8] toggle reached GPUI thread 0.1 ms after it was received
[   73363.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[   73366.5] show: OS show done 3.8 ms after toggle (active=false)
[   73368.5] show: first render 5.8 ms after toggle
[   73369.0] input blur
[   73378.7] window active=true frontmost=mawok-gpui-spike
[   73396.0] show: first frame 33.3 ms after toggle (active=true)
[   73396.6] input focus
[   74179.0] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   74179.0] action: hide (Esc)
[   74179.0] hide: copy=false value="" composing=false
[   74186.4] window active=false frontmost=テキストエディット
[   74394.0] hide: frontmost 200 ms later = テキストエディット
[   75011.1] toggle reached GPUI thread 0.1 ms after it was received
[   75011.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   75014.1] show: OS show done 3.1 ms after toggle (active=false)
[   75014.5] show: first render 3.5 ms after toggle
[   75015.0] input blur
[   75022.8] window active=true frontmost=mawok-gpui-spike
[   75035.5] show: first frame 24.5 ms after toggle (active=true)
[   75035.9] input focus
[   75801.8] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   75801.9] action: hide (Esc)
[   75801.9] hide: copy=false value="" composing=false
[   75808.4] window active=false frontmost=テキストエディット
[   76019.2] hide: frontmost 200 ms later = テキストエディット
[   76646.1] toggle reached GPUI thread 0.1 ms after it was received
[   76646.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   76649.1] show: OS show done 3.1 ms after toggle (active=false)
[   76653.8] show: first render 7.7 ms after toggle
[   76654.3] input blur
[   76661.2] window active=true frontmost=mawok-gpui-spike
[   76667.5] show: first frame 21.4 ms after toggle (active=true)
[   76668.0] input focus
[   77467.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   77468.0] action: hide (Esc)
[   77468.0] hide: copy=false value="" composing=false
[   77475.9] window active=false frontmost=テキストエディット
[   77682.5] hide: frontmost 200 ms later = テキストエディット
[   78264.2] toggle reached GPUI thread 0.1 ms after it was received
[   78264.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   78269.1] show: OS show done 5.0 ms after toggle (active=false)
[   78278.4] show: first render 14.3 ms after toggle
[   78278.9] input blur
[   78292.1] window active=true frontmost=mawok-gpui-spike
[   78298.8] show: first frame 34.7 ms after toggle (active=true)
[   78299.6] input focus
[   79064.4] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   79064.5] action: hide (Esc)
[   79064.5] hide: copy=false value="" composing=false
[   79068.7] window active=false frontmost=テキストエディット
[   79279.7] hide: frontmost 200 ms later = テキストエディット
[   79903.1] toggle reached GPUI thread 0.1 ms after it was received
[   79903.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   79907.1] show: OS show done 4.0 ms after toggle (active=false)
[   79910.3] show: first render 7.2 ms after toggle
[   79910.7] input blur
[   79919.9] window active=true frontmost=mawok-gpui-spike
[   79924.4] show: first frame 21.4 ms after toggle (active=true)
[   79924.9] input focus
[   80724.1] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   80724.2] action: hide (Esc)
[   80724.2] hide: copy=false value="" composing=false
[   80728.2] window active=false frontmost=テキストエディット
[   80939.8] hide: frontmost 200 ms later = テキストエディット
[   81557.0] toggle reached GPUI thread 0.1 ms after it was received
[   81557.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[   81560.2] show: OS show done 3.2 ms after toggle (active=false)
[   81562.9] show: first render 6.0 ms after toggle
[   81563.4] input blur
[   81577.0] window active=true frontmost=mawok-gpui-spike
[   81583.6] show: first frame 26.7 ms after toggle (active=true)
[   81584.1] input focus
[   82351.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   82351.7] action: hide (Esc)
[   82351.7] hide: copy=false value="" composing=false
[   82357.0] window active=false frontmost=テキストエディット
[   82568.4] hide: frontmost 200 ms later = テキストエディット
[   90203.7] stats: renders since last=40 total=104 window=true hidden=true rss=n/a (measure with footprint/ps)
```

## サンドボックス

```
[       0.2] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("~/Library/Containers/com.amiiby.mawok.gpui-spike/Data/spike.log") } pid=71386
[     172.3] hotkey "CmdOrCtrl+Shift+Space" registered
[    3745.2] toggle reached GPUI thread 0.2 ms after it was received
[    3745.8] toggle from hotkey (frontmost=テキストエディット, token=false)
[    4422.5] show: first render 677.5 ms after toggle
[    4433.0] show: open_window returned 687.9 ms after toggle
[    4433.2] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    4453.3] show: first frame 708.2 ms after toggle (active=false)
[    4492.7] window active=true frontmost=MawokSpike
[    4502.3] input focus
[    7265.3] input change: value="感じ" composing=false
[    8404.4] toggle reached GPUI thread 0.2 ms after it was received
[    8404.7] toggle from hotkey (frontmost=MawokSpike, token=false)
[    8404.8] action: copy and hide (hotkey)
[    8404.8] hide: copy=true value="感じか" composing=true
[    8624.7] hide: frontmost 200 ms later = テキストエディット
[    9394.1] toggle reached GPUI thread 0.7 ms after it was received
[    9394.8] toggle from --toggle (frontmost=テキストエディット, token=false)
[    9437.2] show: first render 43.7 ms after toggle
[    9439.8] show: open_window returned 46.4 ms after toggle
[    9440.3] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    9467.0] show: first frame 73.5 ms after toggle (active=false)
[    9484.5] window active=true frontmost=MawokSpike
[    9490.4] input focus
[   10515.6] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   10515.7] action: hide (Esc)
[   10515.7] hide: copy=false value="" composing=false
[   10734.5] hide: frontmost 200 ms later = テキストエディット
```

## --early-nsapp

```
[       0.0] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: true, log_path: None } pid=11939
[      51.4] NSApplication created before GPUI (gpui#134 workaround)

thread 'main' (40195797) panicked at ~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/gpui-fast-macos-0.1.20/src/platform.rs:1332:10:
platform ivar is missing
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
```

# popup と gpui#134 の回避策（72e7417、2026-12-16）

手順は `tools.md` の scenario.sh を縮めたもの（出す→ka→nji→スペース2回→変換中の Esc 2回→kana+Enter→kana+Cmd+Enter→Enter→Esc で隠す→出して ka→Enter→ホットキーでコピーして隠す）。`###` は手順の側の出力（候補の窓の階層と前面のアプリ）。

## popup / close / --early-nsapp

```
[       0.2] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: true, level: None, unhide: false, log_path: … } pid=20402
[      51.9] GPUIApplication created before GPUI's platform (gpui#134 workaround)
[     194.4] hotkey "CmdOrCtrl+Shift+Space" registered
[  106341.1] toggle reached GPUI thread 0.1 ms after it was received
[  106341.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[  106419.7] show: first render 78.7 ms after toggle
[  106430.5] show: open_window returned 89.5 ms after toggle
[  106430.6] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[  106477.6] show: first frame 136.6 ms after toggle (active=true)
[  106487.3] window active=true frontmost=テキストエディット
[  113708.6] input change: value="かな" composing=false
[  116196.7] input change: value="かなかな" composing=false
[  116861.9] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[  116861.9] action: hide (Esc)
[  116862.0] hide: copy=false value="かなかな" composing=false
[  117086.3] hide: frontmost 200 ms later = テキストエディット
[  117908.2] toggle reached GPUI thread 0.1 ms after it was received
[  117908.3] toggle from hotkey (frontmost=テキストエディット, token=false)
[  117918.3] show: first render 10.2 ms after toggle
[  117919.2] show: open_window returned 11.1 ms after toggle
[  117919.2] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[  117919.6] window active=true frontmost=テキストエディット
[  117926.2] show: first frame 18.1 ms after toggle (active=true)
[  120119.3] input change: value="かかなかな" composing=false
[  120609.4] toggle reached GPUI thread 0.1 ms after it was received
[  120609.5] toggle from hotkey (frontmost=テキストエディット, token=false)
[  120609.5] action: copy and hide (hotkey)
[  120609.6] hide: copy=true value="かかなかな" composing=false
[  120822.9] hide: frontmost 200 ms later = テキストエディット
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### spike windows: 1045 555 560 392 45682 layer=101;
### renderer windows: 1035 624 145 193 2496 layer=101;
### front of the two: front=846 layer=101
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
```

## popup / os / --early-nsapp

```
[       0.3] start: Opts { kind: PopUp, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: true, level: None, unhide: false, log_path: … } pid=27711
[      72.3] GPUIApplication created before GPUI's platform (gpui#134 workaround)
[     209.5] hotkey "CmdOrCtrl+Shift+Space" registered
[    6020.2] toggle reached GPUI thread 0.1 ms after it was received
[    6020.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[    6077.9] show: first render 57.8 ms after toggle
[    6087.5] show: open_window returned 67.4 ms after toggle
[    6087.6] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    6094.5] window active=true frontmost=テキストエディット
[    6104.4] show: first frame 84.3 ms after toggle (active=true)
[   13353.6] input change: value="かな" composing=false
[   15857.0] input change: value="かなかな" composing=false
[   16513.0] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   16513.1] action: hide (Esc)
[   16513.1] hide: copy=false value="かなかな" composing=false
[   16531.0] window active=false frontmost=テキストエディット
[   16736.1] hide: frontmost 200 ms later = テキストエディット
[   17552.8] toggle reached GPUI thread 0.1 ms after it was received
[   17553.0] toggle from hotkey (frontmost=テキストエディット, token=false)
[   17554.6] show: first render 1.8 ms after toggle
[   17555.1] input blur
[   17555.7] show: OS show done 2.9 ms after toggle (active=false)
[   17556.0] window active=true frontmost=テキストエディット
[   17580.5] show: first frame 27.7 ms after toggle (active=true)
[   17581.0] input focus
[   19757.9] input change: value="かなかなか" composing=false
[   20268.1] toggle reached GPUI thread 0.1 ms after it was received
[   20268.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   20268.4] action: copy and hide (hotkey)
[   20268.4] hide: copy=true value="かなかなか" composing=false
[   20280.1] window active=false frontmost=テキストエディット
[   20486.7] hide: frontmost 200 ms later = テキストエディット
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### spike windows: 1045 555 560 392 45700 layer=101;
### renderer windows: 1035 624 145 193 2496 layer=101;
### front of the two: front=846 layer=101
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
```

## normal / close / --early-nsapp

```
[       0.5] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: true, level: None, unhide: false, log_path: … } pid=29397
[      69.7] GPUIApplication created before GPUI's platform (gpui#134 workaround)
[     173.5] hotkey "CmdOrCtrl+Shift+Space" registered
[    5998.0] toggle reached GPUI thread 0.1 ms after it was received
[    5998.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[    6058.2] show: first render 60.3 ms after toggle
[    6066.3] show: open_window returned 68.4 ms after toggle
[    6066.5] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[    6085.4] show: first frame 87.5 ms after toggle (active=false)
[    6120.6] window active=true frontmost=mawok-gpui-spike
[    6124.6] input focus
[   13284.8] input change: value="かな" composing=false
[   15742.4] input change: value="かなかな" composing=false
[   16374.5] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   16374.5] action: hide (Esc)
[   16374.5] hide: copy=false value="かなかな" composing=false
[   16593.8] hide: frontmost 200 ms later = テキストエディット
[   17428.1] toggle reached GPUI thread 0.1 ms after it was received
[   17428.4] toggle from hotkey (frontmost=テキストエディット, token=false)
[   17440.0] show: first render 12.0 ms after toggle
[   17441.2] show: open_window returned 13.2 ms after toggle
[   17441.3] after_open: level=3 behavior=NSWindowCollectionBehavior(258) key=false
[   17451.1] show: first frame 23.1 ms after toggle (active=false)
[   17463.9] window active=true frontmost=mawok-gpui-spike
[   17470.4] input focus
[   19624.7] input change: value="かかなかな" composing=false
[   20109.7] toggle reached GPUI thread 0.1 ms after it was received
[   20109.9] toggle from hotkey (frontmost=mawok-gpui-spike, token=false)
[   20109.9] action: copy and hide (hotkey)
[   20109.9] hide: copy=true value="かかなかな" composing=false
[   20323.0] hide: frontmost 200 ms later = テキストエディット
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=mawok-gpui-spike source=com.google.inputmethod.Japanese.base
### spike windows: 1045 555 560 392 45717 layer=3;
### renderer windows: 1035 624 145 193 2496 layer=101;
### front of the two: front=846 layer=101
### front=mawok-gpui-spike source=com.google.inputmethod.Japanese.base
### front=mawok-gpui-spike source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=mawok-gpui-spike source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
```

## popup / close（--early-nsapp なし。対照）

```
[       0.3] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, level: None, unhide: false, log_path: … } pid=34030
[     169.5] hotkey "CmdOrCtrl+Shift+Space" registered
[    6001.9] toggle reached GPUI thread 0.9 ms after it was received
[    6002.1] toggle from hotkey (frontmost=テキストエディット, token=false)
[    6062.1] show: first render 61.1 ms after toggle
[    6076.8] show: open_window returned 75.7 ms after toggle
[    6076.8] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[    6084.4] window active=true frontmost=テキストエディット
[    6093.6] show: first frame 92.5 ms after toggle (active=true)
[    7251.0] input change: value="k" composing=false
[    7361.0] input change: value="ka" composing=false
[    8310.5] input change: value="kan" composing=false
[    8427.8] input change: value="kanj" composing=false
[    8552.9] input change: value="kanji" composing=false
[    9276.9] input change: value="kanji " composing=false
[    9978.0] input change: value="kanji  " composing=false
[   11106.3] key down: key="escape" key_char=None mods= composing=false held=false native=keyCode=0x35 Escape
[   11106.3] action: hide (Esc)
[   11106.3] hide: copy=false value="kanji  " composing=false
[   11323.1] hide: frontmost 200 ms later = テキストエディット
[   17591.4] toggle reached GPUI thread 0.1 ms after it was received
[   17591.6] toggle from hotkey (frontmost=テキストエディット, token=false)
[   17611.3] show: first render 20.0 ms after toggle
[   17612.3] show: open_window returned 21.0 ms after toggle
[   17612.3] after_open: level=101 behavior=NSWindowCollectionBehavior(257) key=true
[   17617.9] show: first frame 26.5 ms after toggle (active=true)
[   17620.3] window active=true frontmost=テキストエディット
[   18839.6] input change: value="kkanji  " composing=false
[   18959.7] input change: value="kakanji  " composing=false
[   19818.7] input change: value="ka\nkanji  " composing=false
[   19818.7] input PressEnter secondary=false shift=false composing=false
[   20300.1] toggle reached GPUI thread 0.1 ms after it was received
[   20300.2] toggle from hotkey (frontmost=テキストエディット, token=false)
[   20300.3] action: copy and hide (hotkey)
[   20300.3] hide: copy=true value="ka\nkanji  " composing=false
[   20511.6] hide: frontmost 200 ms later = テキストエディット
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### spike windows: 1045 555 560 392 45738 layer=101;
### renderer windows: 
### front of the two: front=34030 layer=101
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
### front=テキストエディット source=com.google.inputmethod.Japanese.base
```
