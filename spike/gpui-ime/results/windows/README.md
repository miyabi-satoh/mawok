# Phase 0 spike — Windows results (2026-12-16, X1 Nano)

Tested by the Nano session for the parent (mawok-2c/aero). Raw facts only; the verdict and the record are the parent's.

## Environment (item 9)

- Windows 11 Pro 26H2, build 26300. GPU: Intel Iris Xe Graphics, driver 32.0.101.7026 (2025-08-19). A "Microsoft Remote Display Adapter" is also present.
- **The whole run was over Remote Desktop** (session `rdp-tcp#0` from mac-mini-2020), which is how this machine is normally used. Keyboard type in the session is 4 (101-key); see item 7.
- IME: **Google Japanese Input only** (the user's IME; Microsoft IME is not installed on Nano). The user decided not to add Microsoft IME or a US layout: every IME reaches the app through the same TSF/IMM32 path, so one IME is enough to check GPUI's side; IME-specific differences are not GPUI's concern.
- gpui-fast logs `Using GPU: …` and `Created device with Direct3D 11.x feature level.` with `log::info!` (`gpui-fast-windows-0.1.20/src/directx_devices.rs`), but the spike installs no `log` backend, so these lines are not in our logs. Adapter / feature level therefore not recorded.
- Build: `cargo build --release` compiled on Windows without changes (15 min cold).

## Code change

- `src/plat/windows.rs` `after_open`: if the new window is not foreground, call `ShowWindow(SW_SHOW)` + `SetForegroundWindow` (same calls `show` already used for `--hide os`). See item 1. Commit: see the branch log (`試作: Windows で作った窓を前面にする`).

## Results

Kinds × modes: N-os = `--kind normal --hide os`, N-close, P-os, P-close. "fix" = with the `after_open` change above. MSIX = N-os in a test package.

| # | Check | N-os | N-close | P-os | P-close | MSIX (N-os) |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | First show of a **newly created** window becomes foreground | failed → fixed | failed (every show) → fixed | failed → (same fix, not rerun) | failed (every show) → fixed | passed (fix) |
| 1 | First key after hotkey goes through IME (`か`, not `kあ`) | passed | passed (fix) | passed | passed (fix) | passed |
| 1 | First key after clicking the window's empty area | passed | passed (fix) | passed | passed (fix) | passed |
| 2 | Marked text inline, candidates at the caret | passed | passed | passed | passed | passed |
| 3 | Esc / Enter / Ctrl+Enter during composition go to the IME only | passed | passed | passed | passed | passed |
| 4 | Hotkey during composition copies marked text | passed (`かきさ`) | passed | passed | passed | passed |
| 4 | Nothing left after that copy+clear | **failed**: `さ` reappears | passed (window is closed) | **failed** | passed | **failed** |
| 5 | Esc / hotkey / close button return focus to previous app | passed | passed (fix) | passed (no close button) | passed (fix) | passed |
| 5 | Topmost | passed (`WS_EX_TOPMOST`) | passed | passed (always topmost) | passed | passed |
| 5 | Click another app → `window active=false` → hide 150 ms later | passed | passed | passed | passed | passed |
| 5 | Visible but behind another app → hotkey brings it front | passed (`--no-topmost --no-hide-on-blur`) | — | — | passed (stays on top anyway) | — |

### 1. Newly created windows do not take the foreground

- Without the fix, `gpui_kit::open_window` (`focus: true, show: true`) from the hotkey leaves the previous app in front: `after_open: topmost=true foreground is ours=false`. Keys typed next go to Notepad.
- The **very first** window of the process is not even visible and draws no frame until the next input: `show: first frame 1022.6 ms after toggle (active=false)` logged only when the second hotkey arrived (log-normal-os-fix: pre-fix lines in log-normal-close-before-fix / log-popup-os).
- In `--hide close` this happened on **every** show, while GPUI itself reported `first frame … (active=true)` — GPUI's idea of "active" and the OS foreground disagreed.
- With the fix, every config: `after_open: ShowWindow + SetForegroundWindow = 1; foreground is ours=true`.

### 1. IME open state

- A new window starts with IME **off** only for the first window of the process (`ime=0 411` right after the first show; Notepad had IME on). After turning it on once, later windows — including recreated ones in close mode — started with IME on (`ime=1`), and the first `k a` became marked `か` (screenshots `1b-first-key-normal-close.png`, `1c-after-click-popup-close.png`).
- Note: gpui-kit `Textarea` emits no `InputEvent::Change` while composing; marked text only shows in `hide: value=… composing=true` and on screen. Judged from screenshots.

### 2. Marked text and candidates

- `2-reading-normal-os.png` (`にほｎ` inline, prediction list under it), `2-converted-normal-os.png` (`日本` underlined inline), `2-candidates-normal-os.png` (candidate list anchored at the start of the clause, follows the caret).

### 3. Keys during composition

- Esc: cancels composition, no `action:` line, window stays.
- Enter: commits (`input change: value="か" composing=false`), no newline, no action.
- Ctrl+Enter: Google IME commits `き` (`value="かき"`), no `action: copy and hide`.

### 4. Hotkey during composition

- `hide: copy=true value="かきさ" composing=true` → clipboard `かきさ` (spec 01 item 8 satisfied).
- Then the IME commits the pending reading **into the cleared field**: `input change: value="さ" composing=false` right after the hide. With `--hide os` the next show contains `さ` (`4-leftover-and-first-key-msix.png`). With `--hide close` the commit lands in the closing window and nothing remains. The app has to cancel the IME composition (e.g. `ImmNotifyIME(CPS_CANCEL)` / TSF equivalent) before clearing; not tried.

### 5. Hide and focus

- Every hide logs `hide: foreground 200 ms later = … "メモ帳"`.
- Normal: `exstyle=0x240108` (TOPMOST). PopUp: `exstyle=0x200188` (TOPMOST|TOOLWINDOW), no title buttons; GPUI draws its own dark title strip.
- Blur: `window active=false frontmost=… メモ帳` then `action: hide (blur)` ~150 ms later.
- Behind: `after clicking Notepad: top at spike center = メモ帳` → hotkey → `show: OS show done 7.4 ms … foreground=Mawok GPUI spike`.

## 6. Latency and idle

Show latency, 5 hotkey shows each from Notepad (ms after the hotkey reached the process):

| Config | values |
| --- | --- |
| N-os (`OS show done` / `first frame`) | 34.6/47.9, 28.4/43.0, 12.7/30.7, 33.3/49.2, 96.4/120.8 |
| P-os | 21.4/35.6, 108.5/155.1, 12.7/29.6, 22.3/39.8, 21.4/43.4 |
| N-close (`first frame`) | 30.8, 127.3, 55.7, 157.7, 30.0 |
| P-close (`first frame`) | 17.6, 104.9, 156.7, 90.1, 53.1 |

Another session was building / running tests at the same time, so the outliers (~100–160 ms) are not clean.

Idle, 30 s each (`log-idle-*`; CPU from `Get-Process` TotalProcessorTime):

| State | CPU / 30 s | working set | private | renders / 30 s |
| --- | --- | --- | --- | --- |
| Resident, never shown | 0 ms | 43.8 MB | 45.1 MB | 0 |
| Shown, focused, idle | 109–156 ms (≈0.4–0.5 % of a core) | 74.3 MB | 63.5 MB | ≈51 (caret blink) |
| Hidden after showing, os | 16 ms | 73.8 MB | 63.4 MB | 0 |
| Closed after showing, close | 0 ms | 74.0 MB | 62.7 MB | 0 |

Closing the window does not return the memory (stays ≈74 MB).

## 7. Keys

- Over RDP the session's keyboard type is 4 (101/102), so Windows applies the **US** character table to the Japanese layout (`KLID=00000411`, `GetKeyboardType(0)=4`). JIS proper (type 7, `kbd106.dll`) could not be exercised from RDP; it needs the local console.
- Keys sent as scan codes with IME off (`log-keys.md`): `key` is the US character, `native=` scan code is the physical position, e.g. scan 0x1A (JIS `@`) → `key="["`, 0x0D (JIS `^`) → `key="="`, 0x28 (JIS `:`) → `key="'"`, 0x29 (半角/全角) → ``key="`"``. Scan 0x7D (¥) and 0x73 (ろ) produce no `key down` at all under this table.
- So GPUI's `Keystroke` carries the layout character only; the physical position is available only through the spike's own `WH_KEYBOARD` hook (scan code), which matched every key sent.

## 8. MSIX

- Packed the release exe with a separate test identity `Test.MawokGpuiSpike`, signed with the already trusted `CN=WebLAV Test` test cert, `uap10:Parameters` for the log path. Installed, launched via `shell:AppsFolder\…!Spike` (process path under `C:\Program Files\WindowsApps\Test.MawokGpuiSpike_0.0.1.0_x64__…`), ran items 1–5 (`log-normal-os-msix.md`): same results as the plain exe. Uninstalled afterwards.

## Not covered

- Microsoft IME and a real US layout (decided by the user, see Environment). JIS table on the local console (needs a non-RDP session).
- `--early-nsapp` is macOS only.
- Idle GPU usage was not measured separately (CPU only).
