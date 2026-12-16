# Windows log: behind-popup-close

```text
[       0.5] start: Opts { kind: PopUp, hide: Close, hotkey: "CmdOrCtrl+Shift+Space", topmost: false, hide_on_blur: false, show_at_start: false, early_nsapp: false, log_path: Some("C:\\Users\\masayuki\\AppData\\Local\\Temp\\claude\\d1c8ff2cfc4de2af\\95fb440e-9db7-4e6f-8ec4-8344696e5eea\\scratchpad\\out\\behind-popup-close\\spike.log") } pid=20992
[      74.6] hotkey "CmdOrCtrl+Shift+Space" registered
[    2674.8] toggle reached GPUI thread 0.2 ms after it was received
[    2675.2] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
[    2704.8] show: first render 30.2 ms after toggle
[    2713.1] show: open_window returned 38.5 ms after toggle
[    2713.5] after_open: topmost=false foreground is ours=false
[    2713.9] show: first frame 39.3 ms after toggle (active=false)
[    2739.8] after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true
[    2740.9] window active=true frontmost=0xdc0970 "Mawok GPUI spike"
[    2744.9] input focus
[    3621.0] window active=false frontmost=0x2e7005a "*かきさかさきさ - メモ帳"
[    3624.6] input blur
[    4248.2] toggle reached GPUI thread 0.2 ms after it was received
[    4248.4] toggle from hotkey (frontmost=0x2e7005a "*かきさかさきさ - メモ帳", token=false)
[    4253.4] show: ShowWindow + SetForegroundWindow = 1
[    4253.6] show: OS show done 5.6 ms after toggle; foreground=0xdc0970 "Mawok GPUI spike"
[    4253.9] window active=true frontmost=0xdc0970 "Mawok GPUI spike"
[    4258.7] input focus
```
