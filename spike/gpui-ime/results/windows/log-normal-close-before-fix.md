# Windows log: normal-close-before-fix

```text
    [       0.9] start: Opts { kind: Normal, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: true, hide_on_blur: true, show_at_start: false, early_nsapp: false, log_path: Some("C:\\Users\\masayuki\\AppData\\Local\\Temp\\claude\\d1c8ff2cfc4de2af\\95fb440e-9db7-4e6f-8ec4-8344696e5eea\\scratchpad\\out\\normal-close\\spike.log") } pid=15164
    [     101.3] hotkey "CmdOrCtrl+Shift+Space" registered
### 1a first show by hotkey from Notepad (window created)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [    3943.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    4013.4] show: first render 82.8 ms after toggle
    [    4038.0] show: open_window returned 107.4 ms after toggle
    [    4045.6] after_open: topmost=true foreground is ours=false
    !! after hotkey (first): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=False; pressing hotkey again
    [    5068.6] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [    5068.9] show: first frame 1138.3 ms after toggle (active=false)
    [    5118.0] show: ShowWindow + SetForegroundWindow = 1
    [    5120.1] show: OS show done 62.8 ms after toggle; foreground=0x10f0756 "Mawok GPUI spike"
    [    5121.5] window active=true frontmost=0x10f0756 "Mawok GPUI spike"
    fg=0x10f0756 Mawok GPUI spike ime=0 411 spikeVisible=True
### 1a IME on inside the spike window, then ka
    ime after on: 1 411
    fg=0x10f0756 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3a Esc during composition
    [    6970.4] input change: value="" composing=false
    fg=0x10f0756 Mawok GPUI spike ime=1 411 spikeVisible=True
### 2 nihon / Space (inline conversion) / Space (candidates)
    [   10736.3] input change: value="" composing=false
    fg=0x10f0756 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3b Enter during composition (ka)
    [   11502.4] input change: value="か" composing=false
    fg=0x10f0756 Mawok GPUI spike ime=1 411 spikeVisible=True
### 3c Ctrl+Enter during composition (ki)
    [   12208.6] input change: value="かき" composing=false
    fg=0x10f0756 Mawok GPUI spike ime=1 411 spikeVisible=True
### 4 hotkey during composition (sa)
    [   13308.3] toggle from hotkey (frontmost=0x10f0756 "Mawok GPUI spike", token=false)
    [   13309.0] action: copy and hide (hotkey)
    [   13309.6] hide: copy=true value="かきさ" composing=true
    [   13318.5] input change: value="さ" composing=false
    [   13321.2] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   13535.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    clipboard=かきさ
### 4b + 1b show again (second show): what remains, IME state, first key ka without IME_ON
    [   14323.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   14347.8] show: first render 24.8 ms after toggle
    [   14352.8] show: open_window returned 29.9 ms after toggle
    [   14355.6] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   14360.5] after_open: topmost=true foreground is ours=false
    [   14361.0] show: first frame 38.0 ms after toggle (active=true)
    !! after hotkey (second): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=True; pressing hotkey again
    [   15380.9] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   15385.3] action: copy and hide (hotkey)
    [   15390.0] hide: copy=true value="" composing=false
    [   15392.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   15608.0] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    fg=0x2e7005a *かきさかかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5a Esc hides (not composing) -> focus back
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 1c show, click empty area (status line), then ka
    [   18841.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   18862.4] show: first render 22.0 ms after toggle
    [   18865.7] show: open_window returned 25.3 ms after toggle
    [   18866.7] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   18868.5] after_open: topmost=true foreground is ours=false
    [   18868.9] show: first frame 28.4 ms after toggle (active=true)
    !! after hotkey (click-test): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=True; pressing hotkey again
    [   20014.0] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   20016.1] action: copy and hide (hotkey)
    [   20016.3] hide: copy=true value="" composing=false
    [   20023.2] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   20241.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    fg=0x1010e  ime=0 411 spikeVisible=False
### 5b topmost while shown
    [   23108.4] toggle from hotkey (frontmost=0x1010e "", token=false)
    [   23127.8] show: first render 23.0 ms after toggle
    [   23131.9] show: open_window returned 27.1 ms after toggle
    [   23132.6] window active=true frontmost=0x1010e ""
    [   23134.3] after_open: topmost=true foreground is ours=false
    [   23135.1] show: first frame 30.3 ms after toggle (active=true)
    !! after hotkey (topmost-test): not visible+front -> 0x1010e  visible=True; pressing hotkey again
    [   24146.4] toggle from hotkey (frontmost=0x1010e "", token=false)
    [   24146.7] action: copy and hide (hotkey)
    [   24147.0] hide: copy=true value="" composing=false
    [   24150.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   24356.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    top at center=0x1010e  exstyle=0x0 style=0x0
### 5c hotkey hides (copy) -> focus back
    [   25327.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   25353.2] show: first render 34.6 ms after toggle
    [   25373.2] show: open_window returned 54.6 ms after toggle
    [   25374.0] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   25375.9] after_open: topmost=true foreground is ours=false
    [   25376.4] show: first frame 57.8 ms after toggle (active=true)
    !! after hotkey (hotkey-hide-test): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=True; pressing hotkey again
    [   26324.3] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   26325.0] action: copy and hide (hotkey)
    [   26325.7] hide: copy=true value="" composing=false
    [   26327.0] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   26541.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    [   27371.5] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   27393.9] show: first render 24.3 ms after toggle
    [   27397.2] show: open_window returned 27.7 ms after toggle
    [   27398.5] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   27400.4] after_open: topmost=true foreground is ours=false
    [   27400.8] show: first frame 31.3 ms after toggle (active=true)
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=True
### 5d close button
    [   28382.9] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   28383.9] action: copy and hide (hotkey)
    [   28384.4] hide: copy=true value="" composing=false
    [   28385.3] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   28598.7] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    !! after hotkey (close-test): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=False; pressing hotkey again
    [   29396.8] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   29416.8] show: first render 20.4 ms after toggle
    [   29421.0] show: open_window returned 24.7 ms after toggle
    [   29421.9] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   29424.0] after_open: topmost=true foreground is ours=false
    [   29424.4] show: first frame 28.0 ms after toggle (active=true)
    [   30102.5] stats: renders since last=60 total=60 window=true hidden=false rss=working set 90444 KB, private 77864 KB
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=True
    [   30488.7] action: hide (close button)
    [   30489.2] hide: copy=false value="" composing=false
    [   30495.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   30699.8] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 5e click another app (Notepad) -> blur hide
    [   31504.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   31528.9] show: first render 26.3 ms after toggle
    [   31533.9] show: open_window returned 31.3 ms after toggle
    [   31537.6] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   31541.7] after_open: topmost=true foreground is ours=false
    [   31543.0] show: first frame 40.3 ms after toggle (active=true)
    !! after hotkey (blur-test): not visible+front -> 0x2e7005a *かきさかさきさ - メモ帳 visible=True; pressing hotkey again
    [   32518.7] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   32519.3] action: copy and hide (hotkey)
    [   32519.6] hide: copy=true value="" composing=false
    [   32520.5] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   32721.4] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
    fg=0x2e7005a *かきさかさきさ - メモ帳 ime=1 411 spikeVisible=False
### 6 latency x5 (hotkey from Notepad, Esc)
    [   34876.6] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   34897.2] show: first render 22.4 ms after toggle
    [   34900.8] show: open_window returned 26.0 ms after toggle
    [   34901.5] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   34903.0] after_open: topmost=true foreground is ours=false
    [   34903.5] show: first frame 28.8 ms after toggle (active=true)
    [   36300.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   36300.7] action: copy and hide (hotkey)
    [   36300.9] hide: copy=true value="" composing=false
    [   36301.6] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   36499.3] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   37728.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   37747.3] show: first render 31.8 ms after toggle
    [   37752.2] show: open_window returned 36.7 ms after toggle
    [   37753.0] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   37754.6] after_open: topmost=true foreground is ours=false
    [   37755.0] show: first frame 39.5 ms after toggle (active=true)
    [   39136.6] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   39137.2] action: copy and hide (hotkey)
    [   39138.2] hide: copy=true value="" composing=false
    [   39140.1] hide: SetForegroundWindow(return target 0x2e7005a) = 1
    [   39344.2] hide: foreground 200 ms later = 0x2e7005a "*かきさかさきさ - メモ帳"
    [   40581.9] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
    [   40599.7] show: first render 27.8 ms after toggle
    [   40606.9] show: open_window returned 35.0 ms after toggle
    [   40608.8] window active=true frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
    [   40610.7] after_open: topmost=true foreground is ours=false
    [   40611.0] show: first frame 39.2 ms after toggle (active=true)
### done
```
