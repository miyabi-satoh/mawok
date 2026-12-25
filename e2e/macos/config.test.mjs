import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { PROFILE_IDENTIFIER, SETTINGS_TITLE } from '../lib/app-conf.mjs';
import { SETTINGS_FILE } from '../lib/settings-files.mjs';
import {
	DATA_DIR,
	closeFinderWindow,
	elementName,
	folderPanelElements,
	finderSelection,
	finderWindowNames,
	frontmostApp,
	resetTestState,
	launchMawok,
	openSettings,
	pressFolderPanelButton,
	pressInSettings,
	quitMawok,
	readTrayMenu,
	recordBeforeCleanup,
	relaunchWithTestConfig,
	writeConfigBytes,
	writeTestConfig,
	mawokPids
} from '../lib/macos.mjs';
import { waitFor } from '../lib/wait.mjs';

// 設定のファイルを読めないときにメニューバーのメニューに出る警告と、設定のファイルとログを Finder で表示することを
// macOS で見る。読めないファイルの項目を既定値で補うこと・読めないファイルを書き換えないことは、
// どの OS にも共通の作りなので単体テスト (crates/core/src/settings_files.rs) に任せ、ここではメニューバーのメニューと Finder の側だけを見る

/** メニューバーのメニューの「⚠ …」の項目の文言 */
async function readWarnings() {
	return (await readTrayMenu())
		.filter((name) => name?.startsWith('⚠ '))
		.map((name) => name.slice('⚠ '.length));
}

/** Finder で表示したフォルダーのウィンドウを閉じ、消えるまで待つ。2つのケースのフォルダーは同じ名前なので、残ると取り違える */
async function closeRevealed() {
	await closeFinderWindow(PROFILE_IDENTIFIER);
	await waitFor(finderWindowNames, (names) => !names.includes(PROFILE_IDENTIFIER), {
		label: 'Finder のウィンドウが閉じる'
	});
}

test.describe('macOS: 設定の置き場', () => {
	// 読める設定で動いているか。読めない設定と symlink のケースは、起動したときの読み方を見るので、それぞれ起動し直す
	let readable = false;

	/** 読める設定で動いていなければ起動し直す。Finder で表示する2つのケースは、同じ起動を使う */
	async function launchReadable() {
		if (readable && (await mawokPids()).length > 0) return;
		await relaunchWithTestConfig({ language: 'ja' });
		readable = true;
	}

	test.before(async () => {
		await resetTestState();
	});

	test.after(async () => {
		await quitMawok();
	});

	test('TOML として読めない設定のファイルでは、メニューに読めないことの警告が出る', async () => {
		readable = false;
		await quitMawok();
		await writeConfigBytes(Buffer.from('theme = \n'));
		await launchMawok();
		// 読めないと language も読めないので、文言の言語は OS の言語に従う。ここは日本語の macOS が前提
		assert.deepEqual(await readWarnings(), ['設定のファイルを読めません']);
	});

	test('設定の「ログを Finder で表示」で、ログのフォルダーが Finder で開き、ログが選ばれている', async (t) => {
		await launchReadable();
		// 前から開いていたログのフォルダーのウィンドウは、利用者のものなので閉じない
		const openedBefore = (await finderWindowNames()).includes(PROFILE_IDENTIFIER);
		await openSettings('このアプリについて', 'ログを Finder で表示');
		// 前のケースの Finder が前面のままだと、表示しなくても「Finder が前面に出る」が通ってしまう
		await waitFor(frontmostApp, (front) => front === 'mawok', { label: '設定が前面に出る' });
		await pressInSettings('AXButton', 'ログを Finder で表示');
		try {
			await recordBeforeCleanup(t.fullName, async () => {
				await waitFor(frontmostApp, (front) => front === 'Finder', {
					label: 'Finder が前面に出る'
				});
				assert.deepEqual(
					await waitFor(
						() => finderSelection(PROFILE_IDENTIFIER),
						(selected) => selected !== null,
						{ label: 'ログのフォルダーの Finder のウィンドウ' }
					),
					['Mawok.log']
				);
			});
		} finally {
			if (!openedBefore) await closeRevealed();
		}
	});

	test('設定の「設定の保存先を Finder で表示」で、保存先のフォルダーが Finder で開き、設定のファイルが選ばれている', async (t) => {
		await launchReadable();
		// 保存先はプロファイルの既定の置き場で、ログと同じ名前のフォルダー
		const openedBefore = (await finderWindowNames()).includes(PROFILE_IDENTIFIER);
		await openSettings('一般', '設定の保存先を Finder で表示');
		// 前のケースの Finder が前面のままだと、表示しなくても「Finder が前面に出る」が通ってしまう
		await waitFor(frontmostApp, (front) => front === 'mawok', { label: '設定が前面に出る' });
		await pressInSettings('AXButton', '設定の保存先を Finder で表示');
		try {
			await recordBeforeCleanup(t.fullName, async () => {
				await waitFor(frontmostApp, (front) => front === 'Finder', {
					label: 'Finder が前面に出る'
				});
				// ログと同じ名前のフォルダーなので、前のテストのログの選択が残っていれば、それを読み違えないよう選ばれるまで待つ
				await waitFor(
					() => finderSelection(PROFILE_IDENTIFIER),
					(selected) => selected?.length === 1 && selected[0] === 'settings.toml',
					{ label: '保存先のフォルダーの Finder のウィンドウで、設定のファイルが選ばれる' }
				);
			});
		} finally {
			if (!openedBefore) await closeRevealed();
		}
	});

	test('設定のファイルがサンドボックスの外への symlink なら、「アクセスを許可...」の窓が先のフォルダーで開き、「開く」だけで読める', async (t) => {
		// 先はホームの下に置く。コンテナの外で、窓で許可されるまでサンドボックスが読ませない。毎回新しい名前にし、
		// 窓が前に開いた場所 (macOS が覚える) で開いて通ってしまわないようにする
		const outside = await fs.realpath(
			await fs.mkdtemp(path.join(os.homedir(), 'mawok-e2e-grant-'))
		);
		const link = path.join(DATA_DIR, SETTINGS_FILE);
		readable = false;
		try {
			await recordBeforeCleanup(t.fullName, async () => {
				await quitMawok();
				await writeTestConfig({ language: 'ja' });
				await fs.rename(link, path.join(outside, SETTINGS_FILE));
				await fs.symlink(path.join(outside, SETTINGS_FILE), link);
				await launchMawok();
				await openSettings('一般', 'アクセスを許可');
				await pressInSettings('AXButton', 'アクセスを許可');
				const panel = await waitFor(folderPanelElements, (elements) => elements !== null, {
					timeout: 10_000,
					label: 'フォルダーの窓が出る'
				});
				const shown = (role, name) => panel.find((e) => e.role === role && e.name === name);
				assert.equal(
					shown('AXPopUpButton', '場所:')?.value,
					path.basename(outside),
					'先のフォルダーで開く'
				);
				assert.ok(
					panel.some(
						(e) => e.role === 'AXStaticText' && e.value === '「開く」でアクセスを許可します。'
					),
					`窓の上に案内が出る: ${JSON.stringify(panel.filter((e) => e.role === 'AXStaticText'))}`
				);
				await pressFolderPanelButton('開く');
				await waitFor(
					() => elementName(SETTINGS_TITLE, 'AXButton', 'アクセスを許可'),
					(name) => name === null,
					{
						label: '許可されて、「アクセスを許可...」のボタンが消える'
					}
				);
				assert.deepEqual(await readWarnings(), []);
			});
		} finally {
			await quitMawok();
			// symlink を消してから戻す。残すと、控えを戻すときに先のファイルへ書き込む
			await fs.rm(link, { force: true });
			await fs.rm(outside, { recursive: true, force: true });
		}
	});
});
