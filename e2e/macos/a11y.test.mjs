import test from 'node:test';
import assert from 'node:assert/strict';
import {
	DRAFT_TITLE,
	LICENSES_TITLE,
	MANUAL_TITLE,
	SETTINGS_TITLE,
	TRAY_MENU_JA
} from '../lib/app-conf.mjs';
import {
	KEY,
	closeSettings,
	elementFrames,
	focusByAccessibility,
	focusedElement,
	resetTestState,
	keyCode,
	openSettings,
	openSettingsCategory,
	pressInSettings,
	pressTrayMenuItem,
	relaunchWithTestConfig,
	quitMawok,
	showDraft,
	windowElements,
	windowFrame,
	isSettingsVisible,
	hideDraft
} from '../lib/macos.mjs';
import { waitFor } from '../lib/wait.mjs';

// VoiceOver が読むもの (フォーカスのある要素・見出し・案内・一覧の行) が、OS のアクセシビリティに出ているかを見る。
// アプリの中の木の名前と文は crates/app/src/ui_tests/a11y.rs で見る

/** 木は初めて聞かれてから作り始めるので、出るまで聞き直す */
const waitElement = (title, role, name, label) =>
	waitFor(
		async () =>
			((await windowElements(title)) ?? []).find(
				(e) => e.role === role && `${e.name}${e.value ?? ''}`.includes(name)
			) ?? null,
		Boolean,
		{ timeout: 15_000, label }
	);

test('VoiceOver が読む要素が OS に出る', async (t) => {
	await resetTestState();
	t.after(quitMawok);
	await relaunchWithTestConfig({
		language: 'ja',
		snippets: [{ name: '見本', body: '本文' }]
	});

	await t.test('テキストウィンドウは入力欄にフォーカスがあり、案内を読める', async () => {
		await showDraft();
		await waitElement(DRAFT_TITLE, 'AXStaticText', 'ここに書いて', '入力欄の案内');
		await waitFor(focusedElement, (e) => e?.role === 'AXTextArea', { label: '入力欄のフォーカス' });
		await hideDraft();
	});

	await t.test(
		'設定は Tab で移った先がフォーカスのある要素になり、窓の中に見えている',
		async () => {
			await openSettings();
			await waitElement(SETTINGS_TITLE, 'AXRadioButton', '一般', '設定の分類');
			const frame = await windowFrame(SETTINGS_TITLE);
			const seen = new Set();
			for (let i = 0; i < 22; i++) {
				await keyCode(KEY.tab);
				const element = await waitFor(
					focusedElement,
					(e) => e !== null && e.role !== 'AXWindow' && e.frame.height > 0,
					{ label: `Tab ${i + 1} 回目のフォーカス` }
				);
				seen.add(`${element.role} ${element.name} ${element.frame.y}`);
				await waitFor(
					focusedElement,
					(e) => e.frame.y >= frame.y && e.frame.y + e.frame.height <= frame.y + frame.height,
					{ label: `Tab ${i + 1} 回目: ${element.role}「${element.name}」が窓の中に見える` }
				);
			}
			assert.ok(seen.size > 10, [...seen].join('\n'));
		}
	);

	await t.test('設定の分類は、選んでいる1つだけが選んだタブとして出る', async () => {
		if (!(await isSettingsVisible())) await openSettings();
		const selectedTabs = async () =>
			((await windowElements(SETTINGS_TITLE)) ?? [])
				.filter((e) => e.role === 'AXRadioButton' && e.value === 1)
				.map((e) => e.name);
		for (const category of ['キー操作', '一般']) {
			// 開いた直後は、押せても切り替わらないことがあるので、替わるまで押し直す
			await waitFor(
				async () => {
					await pressInSettings('AXRadioButton', category);
					return selectedTabs();
				},
				(names) => names.length === 1 && names[0] === category,
				{ timeout: 15_000, interval: 500, label: `「${category}」だけが選んだタブになる` }
			);
		}
	});

	await t.test('VoiceOver のカーソルからフォーカスを移せる', async () => {
		if (!(await isSettingsVisible())) await openSettings();
		await waitElement(SETTINGS_TITLE, 'AXRadioButton', 'このアプリについて', '設定の分類');
		await focusByAccessibility(SETTINGS_TITLE, 'AXRadioButton', 'このアプリについて');
		await waitFor(focusedElement, (e) => e?.name === 'このアプリについて', {
			label: '分類のフォーカス'
		});
	});

	// 押す操作 (AXPress) が出ていないボタンは、VoiceOver から開けない
	for (const [category, ready, button, item] of [
		['一般', '非表示後に入力をクリア', '非表示後に入力をクリア', 'しない'],
		['定型文', '追加', '「見本」の操作', '削除']
	]) {
		await t.test(`設定の「${category}」のメニューを、押す操作で開ける`, async () => {
			if (!(await isSettingsVisible())) await openSettings();
			await openSettingsCategory(category, ready);
			await pressInSettings('AXButton', button);
			await waitFor(
				() => elementFrames(SETTINGS_TITLE, 'AXMenuItem', item),
				(frames) => frames.length === 1,
				{ timeout: 10_000, label: `「${button}」のメニューに「${item}」が出る` }
			);
			await keyCode(KEY.escape);
			await waitFor(
				() => elementFrames(SETTINGS_TITLE, 'AXMenuItem', item),
				(frames) => frames.length === 0,
				{ label: `「${button}」のメニューが閉じる` }
			);
		});
	}

	await t.test('第三者のソフトウェアの一覧の行を読める', async () => {
		await openSettings('このアプリについて', 'ライセンスを表示');
		await pressInSettings('AXButton', 'ライセンスを表示');
		await waitFor(
			async () =>
				((await windowElements(LICENSES_TITLE)) ?? []).filter(
					(e) => e.role === 'AXButton' && e.name
				).length,
			(count) => count > 5,
			{ timeout: 15_000, label: '一覧の行' }
		);
		await closeSettings();
	});

	await t.test('使い方の見出しは見出しとして読める', async () => {
		await pressTrayMenuItem(TRAY_MENU_JA.manual);
		await waitFor(
			async () =>
				((await windowElements(MANUAL_TITLE)) ?? []).filter((e) => e.role === 'AXHeading').length,
			(count) => count > 0,
			{ timeout: 15_000, label: '見出し' }
		);
	});
});
