# Windows log: normal-os-fix

```text
    [       0.7] start: Opts { kind: Normal, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("C:\\Users\\masayuki\\AppData\\Local\\Temp\\claude\\d1c8ff2cfc4de2af\\95fb440e-9db7-4e6f-8ec4-8344696e5eea\\scratchpad\\out\\normal-os-fix\\spike.log") } pid=23084
    [     218.6] hotkey "CmdOrCtrl+Shift+Space" registered
### 1a first show by hotkey from Notepad (window created)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [    3049.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    3093.0] show: first render 46.0 ms after toggle
    [    3102.5] show: open_window returned 55.4 ms after toggle
    [    3103.7] after_open: topmost=true foreground is ours=false
    [    3111.6] show: first frame 64.5 ms after toggle (active=false)
    [    3144.8] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [    3146.9] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    fg=0x9d0808 Mawok GPUI spike ime=0 411 spikeVisible=True
### 1a IME on inside the spike window, then ka
    ime after on: 1 411
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3a Esc during composition
    [    5306.9] input change: value="" composing=false
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
### 2 nihon / Space (inline conversion) / Space (candidates)
    [    9036.5] input change: value="" composing=false
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3b Enter during composition (ka)
    [    9885.0] input change: value="か" composing=false
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3c Ctrl+Enter during composition (ki)
    [   10459.7] input change: value="かき" composing=false
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
### 4 hotkey during composition (sa)
    [   11551.5] toggle from hotkey (frontmost=0x9d0808 "Mawok GPUI spike", token=false)
    [   11562.7] action: copy and hide (hotkey)
    [   11566.7] hide: copy=true value="かきさ" composing=true
    [   11576.8] input change: value="さ" composing=false
    [   11585.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   11596.5] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   11803.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    clipboard=かきさ
### 4b + 1b show again (second show): what remains, IME state, first key ka without IME_ON
    [   12806.1] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   12819.0] show: first render 23.7 ms after toggle
    [   12837.2] show: ShowWindow + SetForegroundWindow = 1
    [   12859.1] show: OS show done 63.8 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   12860.6] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   12918.1] show: first frame 122.8 ms after toggle (active=true)
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   14614.6] input change: value="さ" composing=false
    [   14815.2] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   14824.2] action: hide (Esc)
    [   14826.5] hide: copy=false value="さ" composing=false
    [   14830.8] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   14846.5] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   15050.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5a Esc hides (not composing) -> focus back
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 1c show, click empty area (status line), then ka
    [   16490.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   16490.7] show: first render 5.2 ms after toggle
    [   16499.1] show: ShowWindow + SetForegroundWindow = 1
    [   16499.6] show: OS show done 14.0 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   16503.8] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   16517.7] show: first frame 32.1 ms after toggle (active=true)
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   18738.8] input change: value="さ" composing=false
    [   18952.0] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   19015.0] action: hide (Esc)
    [   19032.3] hide: copy=false value="さ" composing=false
    [   19036.8] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   19129.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   19347.7] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5b topmost while shown
    [   19750.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   19750.5] show: first render 27.0 ms after toggle
    [   19758.7] show: ShowWindow + SetForegroundWindow = 1
    [   19759.7] show: OS show done 36.2 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   19763.2] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   19776.7] show: first frame 53.2 ms after toggle (active=true)
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    top at center=0x9d0808 Mawok GPUI spike exstyle=0x240108 style=0x14cd0000
### 5c hotkey hides (copy) -> focus back
    [   21208.6] toggle from hotkey (frontmost=0x9d0808 "Mawok GPUI spike", token=false)
    [   21244.6] action: copy and hide (hotkey)
    [   21268.3] hide: copy=true value="さ" composing=false
    [   21296.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   21315.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   21521.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5d close button
    [   22274.1] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   22275.2] show: first render 19.4 ms after toggle
    [   22283.4] show: ShowWindow + SetForegroundWindow = 1
    [   22283.8] show: OS show done 27.9 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   22284.4] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   22303.5] show: first frame 47.7 ms after toggle (active=true)
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   23393.5] action: hide (close button)
    [   23406.4] hide: copy=false value="" composing=false
    [   23410.1] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   23412.3] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   23621.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5e click another app (Notepad) -> blur hide
    [   24461.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   24461.9] show: first render 33.2 ms after toggle
    [   24471.6] show: ShowWindow + SetForegroundWindow = 1
    [   24472.0] show: OS show done 43.2 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   24474.0] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   24485.5] show: first frame 56.8 ms after toggle (active=true)
    fg=0x9d0808 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   25490.2] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   25655.1] action: hide (blur)
    [   25665.5] hide: copy=false value="" composing=false
    [   25889.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 6 latency x5 (hotkey from Notepad, Esc)
    [   26737.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   26746.0] show: first render 15.0 ms after toggle
    [   26760.3] show: ShowWindow + SetForegroundWindow = 1
    [   26765.5] show: OS show done 34.6 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   26767.6] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   26778.9] show: first frame 47.9 ms after toggle (active=true)
    [   27438.8] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   27443.2] action: hide (Esc)
    [   27456.0] hide: copy=false value="" composing=false
    [   27474.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   27496.0] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   27699.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   28150.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   28157.8] show: first render 12.7 ms after toggle
    [   28169.0] show: ShowWindow + SetForegroundWindow = 1
    [   28173.6] show: OS show done 28.4 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   28176.2] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   28188.2] show: first frame 43.0 ms after toggle (active=true)
    [   28860.6] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   28868.1] action: hide (Esc)
    [   28874.4] hide: copy=false value="" composing=false
    [   28878.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   28880.1] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   29092.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   29566.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   29567.2] show: first render 2.7 ms after toggle
    [   29576.8] show: ShowWindow + SetForegroundWindow = 1
    [   29577.3] show: OS show done 12.7 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   29582.0] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   29595.3] show: first frame 30.7 ms after toggle (active=true)
    [   30230.4] stats: renders since last=108 total=108 window=true hidden=false rss=working set 76036 KB, private 63916 KB
    [   30288.0] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   30293.4] action: hide (Esc)
    [   30295.5] hide: copy=false value="" composing=false
    [   30300.0] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   30306.0] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   30520.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   31017.9] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   31018.5] show: first render 22.0 ms after toggle
    [   31027.4] show: ShowWindow + SetForegroundWindow = 1
    [   31029.8] show: OS show done 33.3 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   31032.8] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   31045.7] show: first frame 49.2 ms after toggle (active=true)
    [   31716.2] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   31751.0] action: hide (Esc)
    [   31751.3] hide: copy=false value="" composing=false
    [   31754.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   31756.3] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   31964.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   32441.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   32457.1] show: first render 31.5 ms after toggle
    [   32495.9] show: ShowWindow + SetForegroundWindow = 1
    [   32522.0] show: OS show done 96.4 ms after toggle; foreground=0x9d0808 "Mawok GPUI spike"
    [   32523.2] window active=true frontmost=0x9d0808 "Mawok GPUI spike"
    [   32546.4] show: first frame 120.8 ms after toggle (active=true)
    [   33174.6] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   33189.3] action: hide (Esc)
    [   33189.4] hide: copy=false value="" composing=false
    [   33193.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   33195.9] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   33395.4] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### done
```
