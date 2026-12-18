// 撮影用の macOS VM で場面を作る。浮いている窓も撮れるよう、窓番号を使ってゲスト内で撮る。
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { APP_IDENTIFIER, PROFILE_IDENTIFIER, DRAFT_TITLE } from '../../e2e/lib/app-conf.mjs';
import { writeSettings, HISTORY_DIR } from '../../e2e/lib/settings-files.mjs';
import { sleep, waitFor } from '../../e2e/lib/wait.mjs';
import {
	KEY,
	launchMawok,
	quitMawok,
	showDraft,
	setClipboard,
	keystroke,
	keyCode,
	windowFrame,
	setWindowFrame,
	moveMouse,
	scrollWheel,
	pressWindowElement,
	windowNames
} from '../../e2e/lib/macos.mjs';
import { INTRO, STORE } from './scene-data.mjs';

const exec = promisify(execFile);
const data = path.join(
	os.homedir(),
	'Library',
	'Containers',
	APP_IDENTIFIER,
	'Data',
	'Library',
	'Application Support',
	PROFILE_IDENTIFIER
);
const shots = path.join(os.homedir(), 'mawok', 'shots');
const cmd = ['command down'];

async function paste(text) {
	await setClipboard(text);
	await keystroke('v', cmd);
	await sleep(500);
}
async function size(title, width, height) {
	await setWindowFrame(title, {
		x: Math.round((1440 - width) / 2),
		y: Math.round((900 - height) / 2),
		width,
		height
	});
	const frame = await windowFrame(title);
	console.log(`${title}: ${frame.width}x${frame.height}`);
	await setWindowFrame(title, {
		...frame,
		x: Math.round((1440 - frame.width) / 2),
		y: Math.round((900 - frame.height) / 2)
	});
}
async function shot(name, title) {
	await moveMouse({ x: 1439, y: 899 });
	await sleep(800);
	// 所有者の名前ではなく PID で選ぶ。プロセス名と表示名が異なることがあるため。
	const jxa = `ObjC.import('CoreGraphics'); function run(argv) { const pid = Application('System Events').processes.byName('mawok').unixId(); const wins = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, $.kCGNullWindowID))); const hits = wins.filter((w) => w.kCGWindowOwnerPID === pid && w.kCGWindowName === argv[0]); if (hits.length !== 1) throw Error('窓の数が違います: ' + argv[0] + ' ' + hits.length); return String(hits[0].kCGWindowNumber); }`;
	const { stdout } = await exec('osascript', ['-l', 'JavaScript', '-e', jxa, title]);
	const file = path.join(shots, `${name}.png`);
	await exec('screencapture', ['-x', '-o', '-l', stdout.trim(), file]);
	const png = await fs.readFile(file);
	const frame = await windowFrame(title);
	if (png.readUInt32BE(16) !== frame.width * 2 || png.readUInt32BE(20) !== frame.height * 2)
		throw new Error(`${name}: 窓と画像の大きさが一致しません`);
	console.log(`shot ${name}`);
}
/** 設定の分類を押す。設定を開いた直後は、部品がまだアクセシビリティに出ていないので、出るまで試す */
async function category(title, name) {
	await waitFor(
		() =>
			pressWindowElement(title, 'AXButton', name).then(
				() => true,
				() => false
			),
		Boolean,
		{ timeout: 15000, interval: 500, label: `設定の「${name}」` }
	);
	await sleep(800);
}
async function settings(title, name, width, height) {
	await keystroke(',', cmd);
	await waitFor(windowNames, (names) => names.includes(title), {
		timeout: 10000,
		label: '設定の窓'
	});
	await size(title, width, height);
	await category(title, name);
}
async function write(settings, replacements = [], snippets = []) {
	await writeSettings(data, {
		autostart: false,
		...settings,
		replacements: replacements.map(([from, to]) => ({ enabled: true, from, to })),
		snippets: snippets.map(([name, body]) => ({ enabled: true, name, body }))
	});
}
async function intro() {
	await write(INTRO.settings, INTRO.replacements);
	await launchMawok();
	await showDraft();
	await size(DRAFT_TITLE, 557, 355);
	await paste(INTRO.draftText);
	await shot('draft', DRAFT_TITLE);
	await settings('設定', 'キー操作', 857, 560);
	await shot('settings-keys', '設定');
	await quitMawok();
}
// 設定の保存先の場面 (ほかの OS の5枚目) は撮らない。Mac App Store には4枚を載せ、サンドボックスの版の保存先は、確認用のパスが出るため
async function store() {
	for (const lang of ['ja', 'en']) {
		const d = STORE[lang];
		const title = lang === 'ja' ? '設定' : 'Settings';
		await quitMawok();
		await fs.rm(path.join(data, HISTORY_DIR), { recursive: true, force: true });
		await write(
			{
				language: lang,
				theme: 'light',
				show_text_window_buttons: true,
				hide_text_window_on_blur: false
			},
			d.replacements,
			d.snippets
		);
		await launchMawok();
		for (const text of d.history) {
			await showDraft();
			await paste(text);
			await keyCode(KEY.return, cmd);
			await sleep(700);
		}
		await showDraft();
		await size(DRAFT_TITLE, 760, 460);
		await paste(d.text);
		await shot(`store-${lang}-1-text`, DRAFT_TITLE);
		await keystroke('r', cmd);
		await paste(d.historyFilter);
		await shot(`store-${lang}-2-history`, DRAFT_TITLE);
		await keyCode(KEY.escape);
		await keystroke('k', cmd);
		await paste(d.snippetFilter);
		await shot(`store-${lang}-3-snippets`, DRAFT_TITLE);
		await keyCode(KEY.escape);
		await settings(title, d.categories.copy, 1024, 640);
		await scrollWheel({ x: 900, y: 700 }, -40);
		await shot(`store-${lang}-4-copy`, title);
	}
}
const scenes = process.argv.slice(2);
if (scenes.some((s) => !['intro', 'store'].includes(s))) throw new Error('場面がありません');
await fs.mkdir(shots, { recursive: true });
try {
	if (!scenes.length || scenes.includes('intro')) await intro();
	if (!scenes.length || scenes.includes('store')) await store();
} finally {
	await quitMawok().catch(() => {});
}
