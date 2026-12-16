# Windows log: normal-close-fix

```text
    [       1.1] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("C:\\Users\\masayuki\\AppData\\Local\\Temp\\claude\\d1c8ff2cfc4de2af\\95fb440e-9db7-4e6f-8ec4-8344696e5eea\\scratchpad\\out\\normal-close-fix\\spike.log") } pid=20968
    [     366.8] hotkey "CmdOrCtrl+Shift+Space" registered
### 1a first show by hotkey from Notepad (window created)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [    2753.1] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    2791.8] show: first render 39.8 ms after toggle
    [    2805.2] show: open_window returned 53.2 ms after toggle
    [    2806.3] after_open: topmost=true foreground is ours=false
    [    2806.8] show: first frame 54.8 ms after toggle (active=false)
    [    2846.6] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [    2848.6] window active=true frontmost=0xde0940 "Mawok GPUI spike"
    fg=0xde0940 Mawok GPUI spike ime=0 411 spikeVisible=True
### 1a IME on inside the spike window, then ka
    ime after on: 1 411
    fg=0xde0940 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3a Esc during composition
    [    5116.3] input change: value="" composing=false
    fg=0xde0940 Mawok GPUI spike ime=1 411 spikeVisible=True
### 2 nihon / Space (inline conversion) / Space (candidates)
    [    8809.4] input change: value="" composing=false
    fg=0xde0940 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3b Enter during composition (ka)
    [    9585.1] input change: value="か" composing=false
    fg=0xde0940 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3c Ctrl+Enter during composition (ki)
    [   10166.8] input change: value="かき" composing=false
    fg=0xde0940 Mawok GPUI spike ime=1 411 spikeVisible=True
### 4 hotkey during composition (sa)
    [   11397.7] toggle from hotkey (frontmost=0xde0940 "Mawok GPUI spike", token=false)
    [   11399.9] action: copy and hide (hotkey)
    [   11413.4] hide: copy=true value="かきさ" composing=true
    [   11425.4] input change: value="さ" composing=false
    [   11427.7] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   11632.1] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    clipboard=かきさ
### 4b + 1b show again (second show): what remains, IME state, first key ka without IME_ON
    [   13421.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   13450.5] show: first render 48.2 ms after toggle
    [   13832.5] show: open_window returned 430.2 ms after toggle
    [   13887.8] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   13908.3] after_open: topmost=true foreground is ours=false
    [   13921.9] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   13942.8] show: first frame 540.5 ms after toggle (active=true)
    fg=0x1740806 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x1740806 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   15984.9] input change: value="" composing=false
    [   16210.2] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   16340.4] action: hide (Esc)
    [   16377.9] hide: copy=false value="" composing=false
    [   16507.2] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   16851.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5a Esc hides (not composing) -> focus back
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 1c show, click empty area (status line), then ka
    [   18136.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   18207.6] show: first render 100.3 ms after toggle
    [   18218.2] show: open_window returned 110.9 ms after toggle
    [   18238.4] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   18248.6] after_open: topmost=true foreground is ours=false
    [   18273.0] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   18275.2] show: first frame 167.9 ms after toggle (active=true)
    fg=0x2d206ce Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x2d206ce Mawok GPUI spike ime=1 411 spikeVisible=True
    [   20427.8] input change: value="" composing=false
    [   20639.7] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   20642.1] action: hide (Esc)
    [   20642.4] hide: copy=false value="" composing=false
    [   20646.1] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   20852.6] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5b topmost while shown
    [   21278.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   21302.9] show: first render 26.2 ms after toggle
    [   21306.7] show: open_window returned 29.9 ms after toggle
    [   21307.7] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   21309.9] after_open: topmost=true foreground is ours=false
    [   21312.7] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   21317.1] show: first frame 40.3 ms after toggle (active=true)
    fg=0x2d306ce Mawok GPUI spike ime=1 411 spikeVisible=True
    top at center=0x2d306ce Mawok GPUI spike exstyle=0x240108 style=0x14cd0000
### 5c hotkey hides (copy) -> focus back
    [   22424.4] toggle from hotkey (frontmost=0x2d306ce "Mawok GPUI spike", token=false)
    [   22424.7] action: copy and hide (hotkey)
    [   22424.9] hide: copy=true value="" composing=false
    [   22430.1] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   22640.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5d close button
    [   23461.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   23485.9] show: first render 31.5 ms after toggle
    [   23490.8] show: open_window returned 36.4 ms after toggle
    [   23491.5] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   23493.2] after_open: topmost=true foreground is ours=false
    [   23496.2] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   23501.0] show: first frame 46.6 ms after toggle (active=true)
    fg=0x2d406ce Mawok GPUI spike ime=1 411 spikeVisible=True
    [   24579.5] action: hide (close button)
    [   24579.8] hide: copy=false value="" composing=false
    [   24583.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   24789.1] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5e click another app (Notepad) -> blur hide
    [   25565.6] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   25581.8] show: first render 16.6 ms after toggle
    [   25584.4] show: open_window returned 19.1 ms after toggle
    [   25585.2] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   25586.6] after_open: topmost=true foreground is ours=false
    [   25589.8] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   25592.7] show: first frame 27.5 ms after toggle (active=true)
    fg=0x2d506ce Mawok GPUI spike ime=1 411 spikeVisible=True
    [   26614.2] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   26764.4] action: hide (blur)
    [   26764.6] hide: copy=false value="" composing=false
    [   26967.6] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 6 latency x5 (hotkey from Notepad, Esc)
    [   27834.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   27851.1] show: first render 18.4 ms after toggle
    [   27853.8] show: open_window returned 21.1 ms after toggle
    [   27854.7] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   27856.1] after_open: topmost=true foreground is ours=false
    [   27859.0] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   27863.5] show: first frame 30.8 ms after toggle (active=true)
    [   28561.9] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   28567.8] action: hide (Esc)
    [   28572.0] hide: copy=false value="" composing=false
    [   28581.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   28786.5] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   29317.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   29353.3] show: first render 59.4 ms after toggle
    [   29380.8] show: open_window returned 86.9 ms after toggle
    [   29388.1] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   29402.2] after_open: topmost=true foreground is ours=false
    [   29409.7] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   29421.2] show: first frame 127.3 ms after toggle (active=true)
    [   30011.5] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   30018.4] action: hide (Esc)
    [   30020.9] hide: copy=false value="" composing=false
    [   30024.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   30232.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   30367.9] stats: renders since last=90 total=90 window=false hidden=false rss=working set 89060 KB, private 77692 KB
    [   30725.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   30757.8] show: first render 37.0 ms after toggle
    [   30769.0] show: open_window returned 48.2 ms after toggle
    [   30769.5] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   30772.1] after_open: topmost=true foreground is ours=false
    [   30775.4] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   30776.5] show: first frame 55.7 ms after toggle (active=true)
    [   31441.2] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   31441.4] action: hide (Esc)
    [   31441.6] hide: copy=false value="" composing=false
    [   31445.1] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   31655.4] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   32204.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   32228.6] show: first render 66.1 ms after toggle
    [   32279.9] show: open_window returned 117.3 ms after toggle
    [   32302.9] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   32307.9] after_open: topmost=true foreground is ours=false
    [   32310.5] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   32320.3] show: first frame 157.7 ms after toggle (active=true)
    [   32897.8] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   32898.4] action: hide (Esc)
    [   32898.6] hide: copy=false value="" composing=false
    [   32902.2] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   33116.1] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   33607.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   33625.6] show: first render 18.7 ms after toggle
    [   33629.1] show: open_window returned 22.2 ms after toggle
    [   33629.8] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   33631.4] after_open: topmost=true foreground is ours=false
    [   33634.8] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [   33636.9] show: first frame 30.0 ms after toggle (active=true)
    [   34467.6] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   34522.0] action: hide (Esc)
    [   34537.4] hide: copy=false value="" composing=false
    [   34540.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   34743.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### done
```
