// 紹介のページ (amiiby-site) の画像・動画と Microsoft Store の画面写真の場面 (DEVELOPMENT.md「紹介とストアの画面を撮る」)。
// VM の中で、windows-guest.ps1 が入れた MSIX 版を動かし、vm-checks の capture.ps1 の関数で撮る。撮ったものは
// $env:VM_CHECKS_OUT\shots に書く (流し手が手元へ持ち帰る)。引数は場面の名前 (intro・store。省くと両方)。
// 撮影用の状態は 3840x2160 を 200% で描くので、大きさはすべて物理ピクセル (論理の2倍) で決める。
// 窓の操作と入力は、GPUI 版の Windows の確認 (e2e/windows-gpui) の補助を使い回す。

import { spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
import { INTRO as INTRO_DATA, STORE as STORE_DATA } from './scene-data.mjs';
import { SETTINGS_TITLES } from '../../e2e/lib/app-conf.mjs';
import { clickClientPoint, sendKeySequence, VK } from '../../e2e/lib/input.mjs';
import { findVisibleMawokWindow, isDraftWindowVisible, runPowerShell } from '../../e2e/lib/os.mjs';
import { moveWindow, readVisibleFrame, readWindow } from '../../e2e/lib/window.mjs';
import { waitFor } from '../../e2e/lib/wait.mjs';
import {
	dataDirs,
	dumpUia,
	invokeUia,
	launch,
	pressCopy,
	requirePackage,
	showDraft,
	stopMawok,
	waitDraftHidden
} from '../../e2e/windows-gpui/lib.mjs';

const OUT = process.env.VM_CHECKS_OUT ?? path.resolve('out');
const SHOTS = path.join(OUT, 'shots');
const CAPTURE = process.env.VM_CHECKS_CAPTURE;
if (!CAPTURE)
	throw new Error('VM_CHECKS_CAPTURE がありません (vm.ps1 run -Staging の中で流してください)');
const HERE = path.dirname(fileURLToPath(import.meta.url));
const EDGE = 'C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe';

// --- 撮る・録る (vm-checks の capture.ps1) ---

/** capture.ps1 の関数を、別の PowerShell 7 で動かす (関数は倍率を意識するプロセスにするので、e2e の補助の PowerShell と分ける) */
function capturePwsh(command, { keepOpen = false } = {}) {
	return spawn('pwsh', ['-NoProfile', '-Command', `. $env:VM_CHECKS_CAPTURE; ${command}`], {
		stdio: [keepOpen ? 'pipe' : 'ignore', 'pipe', 'pipe']
	});
}

async function runCapture(command) {
	const child = capturePwsh(command);
	let output = '';
	child.stdout.on('data', (chunk) => (output += chunk));
	child.stderr.on('data', (chunk) => (output += chunk));
	const code = await new Promise((resolve) => child.on('exit', resolve));
	if (code !== 0) throw new Error(`撮れませんでした (${command}): ${output}`);
}

/** 窓を前面に出し、見えている枠で切り抜いた PNG を shots/<name>.png に書く */
async function saveWindow(name, hwnd) {
	// ポインターを画面の左上の隅へ逃がす (窓の上にあると、ホバーの色が写る)
	await runPowerShell(`${UNICODE_TYPE}\n[CaptureUnicode]::Wheel(0, 0, 0)`);
	await runCapture(`Save-VmWindow ${name} -Handle ([IntPtr][long]${BigInt(hwnd)}) | Out-Null`);
	console.log(`shot ${name}`);
}

/** 窓の枠の範囲を shots/<name>.mp4 に録り始める。返した stop() で止める */
async function startRecording(name, hwnd) {
	const child = capturePwsh(
		`Start-VmRecording ${name} -Handle ([IntPtr][long]${BigInt(hwnd)}); 'started'; [void][Console]::In.ReadLine(); Stop-VmRecording | Out-Null; 'stopped'`,
		{ keepOpen: true }
	);
	let output = '';
	child.stdout.on('data', (chunk) => (output += chunk));
	child.stderr.on('data', (chunk) => (output += chunk));
	const exited = new Promise((resolve) => child.on('exit', resolve));
	await waitFor(
		() => output,
		(text) => text.includes('started') || child.exitCode !== null,
		{ label: `録画 ${name} の開始`, timeout: 20000 }
	);
	if (!output.includes('started')) throw new Error(`録画を始められません: ${output}`);
	return {
		async stop() {
			child.stdin.end('\n');
			const code = await exited;
			if (code !== 0 || !output.includes('stopped'))
				throw new Error(`録画を止められません: ${output}`);
		}
	};
}

// --- 入力・窓 ---

const UNICODE_TYPE = `
if (-not ([System.Management.Automation.PSTypeName]'CaptureUnicode').Type) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Threading;
public static class CaptureUnicode {
    [StructLayout(LayoutKind.Sequential)] struct KEYBDINPUT { public ushort wVk; public ushort wScan; public uint dwFlags; public uint time; public IntPtr dwExtraInfo; }
    [StructLayout(LayoutKind.Explicit, Size = 40)] struct INPUT { [FieldOffset(0)] public uint type; [FieldOffset(8)] public KEYBDINPUT ki; }
    [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint n, INPUT[] inputs, int size);
    // KEYEVENTF_UNICODE (4) の文字を送る。delay が 0 なら一度に、そうでなければ1文字ずつ delay ミリ秒おきに
    public static void Type(string text, int delay) {
        var all = new System.Collections.Generic.List<INPUT>();
        foreach (char c in text) {
            var down = new INPUT { type = 1, ki = new KEYBDINPUT { wScan = c, dwFlags = 4 } };
            var up = new INPUT { type = 1, ki = new KEYBDINPUT { wScan = c, dwFlags = 4 | 2 } };
            if (delay == 0) { all.Add(down); all.Add(up); continue; }
            SendInput(2, new[] { down, up }, Marshal.SizeOf(typeof(INPUT)));
            Thread.Sleep(delay);
        }
        if (all.Count > 0) SendInput((uint)all.Count, all.ToArray(), Marshal.SizeOf(typeof(INPUT)));
    }
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    // 画面の点 (物理ピクセル) にポインターを置き、ホイールを下へ notches 回まわす
    public static void Wheel(int x, int y, int notches) {
        SetProcessDpiAwarenessContext(new IntPtr(-4));
        SetCursorPos(x, y);
        for (int i = 0; i < notches; i++) { mouse_event(0x0800, 0, 0, unchecked((uint)-120), UIntPtr.Zero); Thread.Sleep(30); }
    }
}
"@
}
`;

/** 文字を前面の窓へ打つ (IME を通さない Unicode の入力)。改行は Enter のキーで送る */
async function typeText(text, delay = 0) {
	const lines = text.split('\n');
	for (const [index, line] of lines.entries()) {
		if (index > 0) await sendKeySequence([[VK.ENTER]]);
		if (line)
			await runPowerShell(`${UNICODE_TYPE}\n[CaptureUnicode]::Type($args[0], [int]$args[1])`, [
				line,
				delay
			]);
	}
}

/** 窓の中央でホイールを下へまわす (設定の窓を下まで送る) */
async function scrollDown(hwnd, notches = 30) {
	const frame = await readVisibleFrame(hwnd);
	await runPowerShell(
		`${UNICODE_TYPE}\n[CaptureUnicode]::Wheel([int]$args[0], [int]$args[1], [int]$args[2])`,
		[Math.round(frame.x + frame.width * 0.6), Math.round(frame.y + frame.height / 2), notches]
	);
	// 送った後、ポインターは画面の隅へ逃がす (ホバーの色が写らないように)
	await runPowerShell(`${UNICODE_TYPE}\n[CaptureUnicode]::Wheel(0, 0, 0)`);
	await sleep(600);
}

/** 窓の見えている枠 (影を除く) を、物理ピクセルで target にする */
async function placeVisibleFrame(hwnd, target) {
	for (let i = 0; i < 3; i++) {
		const win = (await readWindow(hwnd)).window;
		const frame = await readVisibleFrame(hwnd);
		await moveWindow(hwnd, {
			x: target.x - (frame.x - win.x),
			y: target.y - (frame.y - win.y),
			width: target.width + (win.width - frame.width),
			height: target.height + (win.height - frame.height)
		});
	}
	const frame = await readVisibleFrame(hwnd);
	if (frame.width !== target.width || frame.height !== target.height) {
		console.warn(
			`見えている枠が ${frame.width}x${frame.height} (決めたのは ${target.width}x${target.height})`
		);
	}
}

/** クライアント領域を物理ピクセルで width×height にし、枠の左上を at に置く */
async function resizeClient(hwnd, width, height, at) {
	for (let i = 0; i < 3; i++) {
		const w = await readWindow(hwnd);
		await moveWindow(hwnd, {
			x: at.x,
			y: at.y,
			width: width + (w.window.width - w.client.width),
			height: height + (w.window.height - w.client.height)
		});
	}
	const w = await readWindow(hwnd);
	if (w.client.width !== width || w.client.height !== height) {
		throw new Error(
			`クライアント領域が ${w.client.width}x${w.client.height} (決めたのは ${width}x${height})`
		);
	}
}

async function clientOrigin(hwnd) {
	const stdout = await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'CaptureClientOrigin').Type) {
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class CaptureClientOrigin {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
    [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr value);
    public static string Origin(IntPtr h) { SetProcessDpiAwarenessContext(new IntPtr(-4)); var p = new POINT(); ClientToScreen(h, ref p); return p.X + "," + p.Y; }
}
"@
}
[CaptureClientOrigin]::Origin([IntPtr][long]$args[0])`,
		[String(BigInt(hwnd))]
	);
	const [x, y] = stdout.trim().split(',').map(Number);
	return { x, y };
}

async function closeWindow(hwnd) {
	await runPowerShell(
		`
if (-not ([System.Management.Automation.PSTypeName]'CapturePost').Type) {
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class CapturePost { [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l); }
"@
}
[void][CapturePost]::PostMessage([IntPtr][long]$args[0], 0x0010, [IntPtr]::Zero, [IntPtr]::Zero)`,
		[String(BigInt(hwnd))]
	);
}

// --- Mawok ---

function writeToml(file, text) {
	fs.mkdirSync(path.dirname(file), { recursive: true });
	fs.writeFileSync(file, text);
}

const tomlValue = (value) => (typeof value === 'string' ? JSON.stringify(value) : String(value));

/** 設定・置き換え辞書・定型文のファイルを、設定の保存先 `dir` に書く (docs/config.md「ファイル」) */
function writeSettingsFiles(dir, { settings, replacements = [], snippets = [] }) {
	writeToml(
		path.join(dir, 'settings.toml'),
		`${Object.entries(settings)
			.map(([key, value]) => `${key} = ${tomlValue(value)}`)
			.join('\n')}\n`
	);
	writeToml(
		path.join(dir, 'replacements.toml'),
		replacements
			.map(
				([from, to]) =>
					`[[replacements]]\nenabled = true\nfrom = ${tomlValue(from)}\nto = ${tomlValue(to)}\n`
			)
			.join('\n')
	);
	writeToml(
		path.join(dir, 'snippets.toml'),
		snippets
			.map(
				([name, body]) =>
					`[[snippets]]\nbody = ${tomlValue(body)}\nenabled = true\nname = ${tomlValue(name)}\n`
			)
			.join('\n')
	);
}

/** Mawok を止め、履歴を消して起動し直す。初めての起動で出たテキストウィンドウは、テキストを消して隠す */
async function relaunch(pkg, settingsDir) {
	await stopMawok();
	fs.rmSync(path.join(settingsDir, 'history'), { recursive: true, force: true });
	await launch(pkg);
	await sleep(1500);
	if (!(await isDraftWindowVisible())) await showDraft('テキストを消すために出す');
	await sendKeySequence([[VK.CONTROL, VK.A], [0x2e]]);
	await sendKeySequence([[VK.ESCAPE]]);
	await waitDraftHidden('テキストを消して隠す');
}

/** テキストウィンドウからキー (既定の Ctrl+,) で設定の窓を開き、`category` の欄を選ぶ */
async function openSettings(category) {
	// 出ているテキストウィンドウにホットキーを送ると隠れるので、出ていないときだけ出す
	if (!(await isDraftWindowVisible())) await showDraft('設定を開く前に出す');
	await sendKeySequence([[VK.CONTROL, VK.COMMA]]);
	const hwnd = await waitFor(
		async () => {
			for (const title of SETTINGS_TITLES) {
				const found = await findVisibleMawokWindow(title);
				if (found) return found;
			}
			return null;
		},
		(found) => found !== null,
		{ label: '設定の窓が出る' }
	);
	await sleep(800);
	await selectCategory(hwnd, category);
	return hwnd;
}

async function selectCategory(hwnd, category) {
	const how = await waitFor(
		() => invokeUia(hwnd, category),
		(result) => result !== null && result !== 'none',
		{ label: `設定の「${category}」を選ぶ`, timeout: 10000, interval: 500 }
	).catch(async (error) => {
		fs.mkdirSync(OUT, { recursive: true });
		fs.writeFileSync(path.join(OUT, `uia-settings-${Date.now()}.txt`), await dumpUia(hwnd));
		throw error;
	});
	console.log(`category ${category} (${how})`);
	await sleep(800);
}

// --- 紹介のページ (amiiby-site の src/content/products/mawok/images・public/apps/mawok) ---

const INTRO = {
	...INTRO_DATA,
	// 大きさ (物理ピクセル) は、前の画像・動画と同じ
	draftSize: { width: 1114, height: 710 },
	settingsSize: { width: 1714, height: 1120 },
	// 動画は、チャット風の画面 (chat.html) の題の帯の下の 1492x720 を使う。テキストウィンドウの見えている枠はその中の (198,20) に 1096x467
	region: { width: 1492, height: 720 },
	draftInRegion: { x: 198, y: 20, width: 1096, height: 467 },
	// Edge のアプリの窓は、題の帯 (200% で 58 px) をクライアント領域の中に描く
	edgeCaption: 58
};

async function edgeChatWindow() {
	const stdout = await runPowerShell(`
$ids = @(Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like '*mawok-capture-edge*' } | ForEach-Object { $_.ProcessId })
$p = Get-Process msedge -ErrorAction SilentlyContinue | Where-Object { $ids -contains $_.Id -and $_.MainWindowHandle -ne 0 -and $_.MainWindowTitle } | Select-Object -First 1
if ($p) { $p.MainWindowHandle.ToInt64() } else { 0 }`);
	const hwnd = stdout.trim();
	return hwnd === '0' || hwnd === '' ? null : hwnd;
}

async function intro(pkg) {
	const dir = dataDirs(pkg).roaming;
	writeSettingsFiles(dir, { settings: INTRO.settings, replacements: INTRO.replacements });
	await relaunch(pkg, dir);

	// draft.png: テキストウィンドウに3行
	let draft = await showDraft();
	await placeVisibleFrame(draft, { x: 400, y: 300, ...INTRO.draftSize });
	await typeText(INTRO.draftText);
	await saveWindow('draft', draft);
	await sendKeySequence([[VK.CONTROL, VK.A], [0x2e]]);

	// settings-keys.png: 設定の「キー操作」
	const settings = await openSettings('キー操作');
	await placeVisibleFrame(settings, { x: 400, y: 200, ...INTRO.settingsSize });
	await sleep(800);
	await saveWindow('settings-keys', settings);
	await closeWindow(settings);
	if (await isDraftWindowVisible()) await sendKeySequence([[VK.ESCAPE]]);

	// チャット風の画面を Edge のアプリの窓で開き、題の帯の下を 1492x720 にする
	const edgeProfile = path.join(process.env.TEMP ?? OUT, 'mawok-capture-edge');
	const edge = spawn(
		EDGE,
		[
			`--user-data-dir=${edgeProfile}`,
			'--no-first-run',
			'--no-default-browser-check',
			`--app=file:///${path.join(HERE, 'chat.html').replace(/\\/g, '/')}`
		],
		{ stdio: 'ignore', detached: true }
	);
	edge.unref();
	try {
		const edgeHwnd = await waitFor(edgeChatWindow, Boolean, {
			timeout: 30000,
			label: 'チャットの窓'
		});
		await sleep(2000);
		await resizeClient(edgeHwnd, INTRO.region.width, 934 + INTRO.edgeCaption, { x: 400, y: 300 });
		await sleep(800);
		const client = await clientOrigin(edgeHwnd);
		const origin = { x: client.x, y: client.y + INTRO.edgeCaption };

		// テキストウィンドウを動画の中の位置に置く (位置と大きさは、出し直しても残る)
		draft = await showDraft('置くために出す');
		await placeVisibleFrame(draft, {
			x: origin.x + INTRO.draftInRegion.x,
			y: origin.y + INTRO.draftInRegion.y,
			width: INTRO.draftInRegion.width,
			height: INTRO.draftInRegion.height
		});
		await sendKeySequence([[VK.ESCAPE]]);
		await waitDraftHidden('置いた後に隠す');

		const scenes = {
			flow: async () => {
				await sleep(1000);
				await sendKeySequence([[VK.CONTROL, VK.SHIFT, VK.SPACE]]);
				await sleep(1100);
				await typeText(INTRO.flowText, 30);
				await sleep(1100);
				await pressCopy();
				await sleep(1100);
				await sendKeySequence([[VK.CONTROL, VK.V]]);
				await sleep(3600);
			},
			cleanup: async () => {
				await sleep(500);
				await sendKeySequence([[VK.CONTROL, VK.SHIFT, VK.SPACE]]);
				await sleep(1500);
				await typeText(INTRO.cleanupText);
				await sleep(2300);
				await pressCopy();
				await sleep(1500);
				await sendKeySequence([[VK.CONTROL, VK.V]]);
				await sleep(3800);
			}
		};
		for (const [name, scene] of Object.entries(scenes)) {
			// 前の動画のコピーで履歴ができると、テキストウィンドウに前・次のボタンが効くので、履歴を消して起動し直す
			await relaunch(pkg, dir);
			// チャットの入力欄を空にしてフォーカスを置く
			await clickClientPoint(edgeHwnd, 600, 527 + INTRO.edgeCaption);
			await sendKeySequence([[VK.CONTROL, VK.A], [0x2e]]);
			await sleep(800);
			// 録るのは Edge の窓の枠の範囲。仕上げで切り抜く範囲 (枠の左上からの位置) を、動画と並べて書く
			const frame = await readVisibleFrame(edgeHwnd);
			fs.mkdirSync(SHOTS, { recursive: true });
			fs.writeFileSync(
				path.join(SHOTS, `${name}.json`),
				`${JSON.stringify({ crop: { x: origin.x - frame.x, y: origin.y - frame.y, ...INTRO.region } })}\n`
			);
			const recording = await startRecording(name, edgeHwnd);
			try {
				await sleep(1000);
				const started = Date.now();
				await scene();
				console.log(`${name}: scene ${Date.now() - started}ms`);
			} finally {
				await recording.stop();
			}
		}
	} finally {
		await runPowerShell(
			`Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -like '*mawok-capture-edge*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`
		).catch(() => {});
	}
}

// --- Microsoft Store (knowledge の microsoft-store-listing.md「スクリーンショット」) ---

const STORE = {
	...STORE_DATA,
	// 前の画面写真 (1366x768) の2倍。テキストウィンドウは 760x460 の2倍で撮り、仕上げで余白に置く。設定は窓をそのまま使う
	draftSize: { width: 1520, height: 920 },
	settingsSize: { width: 2732, height: 1536 }
};

/**
 * 設定の保存先にする、ユーザー名の入らないクラウドストレージ風のフォルダー (D:\OneDrive\Mawok)。
 * VM に D: が無ければ subst で作る。作れなければ C:\OneDrive\Mawok にする
 */
async function storeSettingsDir() {
	const wanted = 'D:\\OneDrive\\Mawok';
	if (!fs.existsSync('D:\\')) {
		const backing = 'C:\\vm-captures-d';
		fs.mkdirSync(backing, { recursive: true });
		await runPowerShell(
			`& subst.exe D: $args[0]; if ($LASTEXITCODE) { throw "subst: $LASTEXITCODE" }`,
			[backing]
		).catch((error) => console.warn(`D: を作れません: ${error.message}`));
	}
	try {
		fs.mkdirSync(wanted, { recursive: true });
		return wanted;
	} catch (error) {
		console.warn(`${wanted} を作れないので C:\\OneDrive\\Mawok にします: ${error.message}`);
		fs.mkdirSync('C:\\OneDrive\\Mawok', { recursive: true });
		return 'C:\\OneDrive\\Mawok';
	}
}

async function store(pkg) {
	const dir = await storeSettingsDir();
	console.log(`settings folder ${dir}`);
	await stopMawok();
	const local = dataDirs(pkg).local;
	fs.mkdirSync(local, { recursive: true });
	fs.writeFileSync(
		path.join(local, 'device.json'),
		`${JSON.stringify({ settings_dir: dir }, null, 2)}\n`
	);

	for (const lang of ['ja', 'en']) {
		const d = STORE[lang];
		writeSettingsFiles(dir, {
			settings: {
				language: lang,
				theme: 'light',
				show_text_window_buttons: true,
				hide_text_window_on_blur: false
			},
			replacements: d.replacements,
			snippets: d.snippets
		});
		await relaunch(pkg, dir);

		// 履歴は、テキストウィンドウで書いてコピーして作る
		for (const text of d.history) {
			await showDraft('履歴を作る');
			await typeText(text);
			await pressCopy();
			await waitDraftHidden('コピーで隠れる');
		}

		// 1: テキストウィンドウ (置き換え辞書のハイライト)
		const draft = await showDraft();
		await placeVisibleFrame(draft, { x: 600, y: 400, ...STORE.draftSize });
		await typeText(d.text);
		await saveWindow(`store-${lang}-1-text`, draft);

		// 2: 履歴の検索 (Ctrl+R)
		await sendKeySequence([[VK.CONTROL, VK.R]]);
		await sleep(600);
		await typeText(d.historyFilter);
		await sleep(600);
		await saveWindow(`store-${lang}-2-history`, draft);
		await sendKeySequence([[VK.ESCAPE]]);
		await sleep(500);

		// 3: 定型文の一覧 (Ctrl+K)
		await sendKeySequence([[VK.CONTROL, VK.K]]);
		await sleep(600);
		await typeText(d.snippetFilter);
		await sleep(600);
		await saveWindow(`store-${lang}-3-snippets`, draft);
		await sendKeySequence([[VK.ESCAPE]]);
		await sleep(500);

		// 4: 設定の「コピーの整え」を下まで送る
		const settings = await openSettings(d.categories.copy);
		await placeVisibleFrame(settings, { x: 400, y: 120, ...STORE.settingsSize });
		await sleep(800);
		await scrollDown(settings);
		await saveWindow(`store-${lang}-4-copy`, settings);

		// 5: 設定の「一般」を下まで送り、「設定の保存先」を見せる
		await selectCategory(settings, d.categories.general);
		await scrollDown(settings);
		await saveWindow(`store-${lang}-5-settings-folder`, settings);
		await closeWindow(settings);

		// 次の言語の前に、テキストを消す
		await showDraft('テキストを消す');
		await sendKeySequence([[VK.CONTROL, VK.A], [0x2e]]);
		await sendKeySequence([[VK.ESCAPE]]);
		await waitDraftHidden('テキストを消して隠す');
	}
}

const requested = process.argv.slice(2);
const scenes = requested.length > 0 ? requested : ['intro', 'store'];
const pkg = await requirePackage();
try {
	if (scenes.includes('intro')) await intro(pkg);
	if (scenes.includes('store')) await store(pkg);
} catch (error) {
	await runCapture('Save-VmScreen failure | Out-Null').catch(() => {});
	throw error;
} finally {
	await stopMawok().catch(() => {});
}
process.exit(0);
