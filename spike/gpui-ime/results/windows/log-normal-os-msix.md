# Windows log: normal-os-msix

```text
    process path=C:\Program Files\WindowsApps\Test.MawokGpuiSpike_0.0.1.0_x64__b8sewc8v0hadc\mawok-gpui-spike.exe
    [       0.6] start: Opts { kind: Normal, hide: Os, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("D:\\Projects\\mawok\\.claude\\worktrees\\gpui-ime-win\\spike\\gpui-ime\\target\\msix-out\\spike.log") } pid=8876
    [     150.7] hotkey "CmdOrCtrl+Shift+Space" registered
### 1a first show by hotkey from Notepad (window created)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [    3482.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    3537.3] show: first render 55.0 ms after toggle
    [    3548.1] show: open_window returned 65.8 ms after toggle
    [    3549.1] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [    3550.3] after_open: topmost=true foreground is ours=false
    [    3575.5] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
    [    3577.3] show: first frame 95.0 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=0 411 spikeVisible=True
### 1a IME on inside the spike window, then ka
    ime after on: 1 411
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3a Esc during composition
    [    5350.6] input change: value="" composing=false
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
### 2 nihon / Space (inline conversion) / Space (candidates)
    [    8896.7] input change: value="" composing=false
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3b Enter during composition (ka)
    [    9696.4] input change: value="か" composing=false
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3c Ctrl+Enter during composition (ki)
    [   10291.3] input change: value="かき" composing=false
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
### 4 hotkey during composition (sa)
    [   11372.1] toggle from hotkey (frontmost=0xcc0900 "Mawok GPUI spike", token=false)
    [   11372.4] action: copy and hide (hotkey)
    [   11372.6] hide: copy=true value="かきさ" composing=true
    [   11382.6] input change: value="さ" composing=false
    [   11383.4] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   11388.2] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   11590.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    clipboard=かきさ
### 4b + 1b show again (second show): what remains, IME state, first key ka without IME_ON
    [   12373.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   12373.7] show: first render 0.7 ms after toggle
    [   12384.8] show: ShowWindow + SetForegroundWindow = 1
    [   12385.4] show: OS show done 12.5 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   12386.7] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   12398.0] show: first frame 25.0 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   13935.5] input change: value="さ" composing=false
    [   14142.3] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   14142.5] action: hide (Esc)
    [   14142.7] hide: copy=false value="さ" composing=false
    [   14146.0] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   14147.6] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   14360.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5a Esc hides (not composing) -> focus back
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 1c show, click empty area (status line), then ka
    [   15728.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   15728.7] show: first render 1.2 ms after toggle
    [   15738.6] show: ShowWindow + SetForegroundWindow = 1
    [   15738.8] show: OS show done 11.3 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   15739.3] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   15752.6] show: first frame 25.1 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   18060.9] input change: value="さ" composing=false
    [   18276.4] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   18276.6] action: hide (Esc)
    [   18276.7] hide: copy=false value="さ" composing=false
    [   18280.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   18282.4] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   18492.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### 5b topmost while shown
    [   18999.6] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   18999.9] show: first render 0.7 ms after toggle
    [   19007.2] show: ShowWindow + SetForegroundWindow = 1
    [   19007.4] show: OS show done 8.2 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   19007.6] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   19050.7] show: first frame 51.5 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    top at center=0xcc0900 Mawok GPUI spike exstyle=0x240108 style=0x14cd0000
### 5c hotkey hides (copy) -> focus back
    [   20157.5] toggle from hotkey (frontmost=0xcc0900 "Mawok GPUI spike", token=false)
    [   20157.8] action: copy and hide (hotkey)
    [   20158.0] hide: copy=true value="さ" composing=false
    [   20163.9] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   20166.0] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   20379.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5d close button
    [   21181.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   21181.9] show: first render 1.0 ms after toggle
    [   21191.6] show: ShowWindow + SetForegroundWindow = 1
    [   21191.9] show: OS show done 11.0 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   21192.7] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   21204.9] show: first frame 24.0 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   22212.0] action: hide (close button)
    [   22212.2] hide: copy=false value="" composing=false
    [   22215.9] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   22217.7] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   22430.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5e click another app (Notepad) -> blur hide
    [   23202.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   23203.0] show: first render 1.1 ms after toggle
    [   23212.3] show: ShowWindow + SetForegroundWindow = 1
    [   23213.4] show: OS show done 11.5 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   23215.0] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   23227.8] show: first frame 26.0 ms after toggle (active=true)
    fg=0xcc0900 Mawok GPUI spike ime=1 411 spikeVisible=True
    [   24215.9] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   24377.0] action: hide (blur)
    [   24377.2] hide: copy=false value="" composing=false
    [   24580.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 6 latency x5 (hotkey from Notepad, Esc)
    [   25482.1] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   25482.5] show: first render 0.7 ms after toggle
    [   25491.0] show: ShowWindow + SetForegroundWindow = 1
    [   25491.8] show: OS show done 10.0 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   25500.5] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   25509.6] show: first frame 27.9 ms after toggle (active=true)
    [   26208.8] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   26209.0] action: hide (Esc)
    [   26209.1] hide: copy=false value="" composing=false
    [   26212.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   26214.4] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   26419.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   26927.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   26927.9] show: first render 1.0 ms after toggle
    [   26938.3] show: ShowWindow + SetForegroundWindow = 1
    [   26938.8] show: OS show done 11.9 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   26939.8] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   26951.6] show: first frame 24.7 ms after toggle (active=true)
    [   27664.5] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   27665.1] action: hide (Esc)
    [   27665.3] hide: copy=false value="" composing=false
    [   27668.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   27670.6] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   27880.9] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   28369.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   28369.8] show: first render 0.9 ms after toggle
    [   28380.0] show: ShowWindow + SetForegroundWindow = 1
    [   28380.2] show: OS show done 11.2 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   28380.7] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   28393.0] show: first frame 24.1 ms after toggle (active=true)
    [   29084.7] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   29084.9] action: hide (Esc)
    [   29085.0] hide: copy=false value="" composing=false
    [   29088.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   29090.8] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   29302.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   29794.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   29794.8] show: first render 0.9 ms after toggle
    [   29803.8] show: ShowWindow + SetForegroundWindow = 1
    [   29804.7] show: OS show done 10.9 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   29805.7] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   29818.1] show: first frame 24.3 ms after toggle (active=true)
    [   30152.1] stats: renders since last=110 total=110 window=true hidden=false rss=working set 76296 KB, private 64292 KB
    [   30501.0] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   30501.1] action: hide (Esc)
    [   30501.2] hide: copy=false value="" composing=false
    [   30503.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   30504.9] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   30720.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   31209.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   31210.3] show: first render 1.1 ms after toggle
    [   31218.6] show: ShowWindow + SetForegroundWindow = 1
    [   31222.1] show: OS show done 12.9 ms after toggle; foreground=0xcc0900 "Mawok GPUI spike"
    [   31222.7] window active=true frontmost=0xcc0900 "Mawok GPUI spike"
    [   31231.3] show: first frame 22.1 ms after toggle (active=true)
    [   31946.2] key down: key="escape" key_char=None mods= composing=false held=false native=scan=0x001 vk=0x1b Escape
    [   31946.4] action: hide (Esc)
    [   31946.5] hide: copy=false value="" composing=false
    [   31949.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   31951.3] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   32163.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
### done
```
