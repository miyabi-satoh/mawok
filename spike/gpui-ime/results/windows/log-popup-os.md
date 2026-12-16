# Windows log: popup-os

```text
    [       1.0] start: Opts { kind: PopUp, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("C:\\Users\\masayuki\\AppData\\Local\\Temp\\claude\\d1c8ff2cfc4de2af\\95fb440e-9db7-4e6f-8ec4-8344696e5eea\\scratchpad\\out\\popup-os\\spike.log") } pid=17580
    [     429.6] hotkey "CmdOrCtrl+Shift+Space" registered
### 1a first show by hotkey from Notepad (window created)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [    2948.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    2986.7] show: first render 39.2 ms after toggle
    [    2997.7] show: open_window returned 50.2 ms after toggle
    [    2998.5] after_open: topmost=false foreground is ours=false
    !! after hotkey (first): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=False; pressing hotkey again
    [    4093.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    4094.3] show: first frame 1146.8 ms after toggle (active=false)
    [    4128.9] show: ShowWindow + SetForegroundWindow = 1
    [    4129.7] show: OS show done 38.8 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [    4133.5] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    fg=0x1b80510 Mawok GPUI spike ime=0 411 spikeVisible=True
### 1a IME on inside the spike window, then ka
    ime after on: 1 411
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3a Esc during composition
    [    6035.5] input change: value="" composing=false
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
### 2 nihon / Space (inline conversion) / Space (candidates)
    [    9697.5] input change: value="" composing=false
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3b Enter during composition (ka)
    [   10636.9] input change: value="か" composing=false
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3c Ctrl+Enter during composition (ki)
    [   11218.9] input change: value="かき" composing=false
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
### 4 hotkey during composition (sa)
    [   12764.2] toggle from hotkey (frontmost=0x1b80510 "Mawok GPUI spike", token=false)
    [   12764.4] action: copy and hide (hotkey)
    [   12764.5] hide: copy=true value="かきさ" composing=true
    [   12777.3] input change: value="さ" composing=false
    [   12891.0] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   12892.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   13100.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    clipboard=かきさ
### 4b + 1b show again (second show): what remains, IME state, first key ka without IME_ON
    [   14022.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   14110.7] show: first render 165.1 ms after toggle
    [   14142.0] show: ShowWindow + SetForegroundWindow = 1
    [   14175.5] show: OS show done 229.9 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   14177.3] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   14188.1] show: first frame 242.6 ms after toggle (active=true)
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   15665.7] input change: value="さ" composing=false
    [   15873.4] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   15902.4] action: hide (Esc)
    [   15902.6] hide: copy=false value="さ" composing=false
    [   15905.8] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   15908.9] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   16123.5] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5a Esc hides (not composing) -> focus back
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 1c show, click empty area (status line), then ka
    [   17836.1] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   17836.7] show: first render 33.7 ms after toggle
    [   17846.9] show: ShowWindow + SetForegroundWindow = 1
    [   17847.6] show: OS show done 44.6 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   17852.9] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   17865.1] show: first frame 62.1 ms after toggle (active=true)
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   20038.1] input change: value="さ" composing=false
    [   20243.8] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   20245.5] action: hide (Esc)
    [   20245.7] hide: copy=false value="さ" composing=false
    [   20248.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   20250.6] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   20463.6] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5b topmost while shown
    [   20854.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   20855.5] show: first render 2.5 ms after toggle
    [   20863.8] show: ShowWindow + SetForegroundWindow = 1
    [   20864.1] show: OS show done 11.1 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   20866.0] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   20880.2] show: first frame 27.2 ms after toggle (active=true)
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    top at center=0x1b80510 Mawok GPUI spike exstyle=0x200188 style=0x14c00000
### 5c hotkey hides (copy) -> focus back
    [   22155.6] toggle from hotkey (frontmost=0x1b80510 "Mawok GPUI spike", token=false)
    [   22163.0] action: copy and hide (hotkey)
    [   22163.2] hide: copy=true value="さ" composing=false
    [   22170.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   22173.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   22379.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5e click another app (Notepad) -> blur hide
    [   23231.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   23246.1] show: first render 26.2 ms after toggle
    [   23271.9] show: ShowWindow + SetForegroundWindow = 1
    [   23284.3] show: OS show done 64.4 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   23286.8] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   23297.6] show: first frame 77.6 ms after toggle (active=true)
    fg=0x1b80510 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   24288.1] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   24454.4] action: hide (blur)
    [   24456.5] hide: copy=false value="" composing=false
    [   24673.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 6 latency x5 (hotkey from Notepad, Esc)
    [   25560.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   25560.9] show: first render 6.3 ms after toggle
    [   25572.6] show: ShowWindow + SetForegroundWindow = 1
    [   25576.0] show: OS show done 21.4 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   25578.0] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   25590.2] show: first frame 35.6 ms after toggle (active=true)
    [   26266.0] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   26276.4] action: hide (Esc)
    [   26276.6] hide: copy=false value="" composing=false
    [   26282.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   26285.5] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   26501.1] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   26995.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   26996.7] show: first render 17.7 ms after toggle
    [   27043.4] show: ShowWindow + SetForegroundWindow = 1
    [   27087.4] show: OS show done 108.5 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   27108.3] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   27134.0] show: first frame 155.1 ms after toggle (active=true)
    [   27686.8] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   27690.8] action: hide (Esc)
    [   27691.0] hide: copy=false value="" composing=false
    [   27694.9] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   27697.0] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   27904.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   28398.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   28399.2] show: first render 4.0 ms after toggle
    [   28406.3] show: ShowWindow + SetForegroundWindow = 1
    [   28407.9] show: OS show done 12.7 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   28411.3] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   28424.7] show: first frame 29.6 ms after toggle (active=true)
    [   29102.0] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   29118.1] action: hide (Esc)
    [   29161.5] hide: copy=false value="" composing=false
    [   29165.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   29167.4] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   29367.7] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   29849.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   29850.9] show: first render 13.8 ms after toggle
    [   29857.7] show: ShowWindow + SetForegroundWindow = 1
    [   29859.4] show: OS show done 22.3 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   29861.8] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   29877.0] show: first frame 39.8 ms after toggle (active=true)
    [   30431.2] stats: renders since last=108 total=108 window=true hidden=false rss=working set 59536 KB, private 64200 KB
    [   30584.4] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   30596.4] action: hide (Esc)
    [   30596.6] hide: copy=false value="" composing=false
    [   30601.4] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   30604.5] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   30813.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   31307.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   31307.7] show: first render 2.0 ms after toggle
    [   31326.6] show: ShowWindow + SetForegroundWindow = 1
    [   31327.2] show: OS show done 21.4 ms after toggle; foreground=0x1b80510 "Mawok GPUI spike"
    [   31329.1] window active=true frontmost=0x1b80510 "Mawok GPUI spike"
    [   31349.2] show: first frame 43.4 ms after toggle (active=true)
    [   32022.6] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   32022.9] action: hide (Esc)
    [   32023.2] hide: copy=false value="" composing=false
    [   32028.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   32033.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   32240.4] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### done
```
