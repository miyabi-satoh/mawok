import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import {
	APP_PATH,
	AUTOSTART_FILE,
	CONFIG_DIR,
	ensureSessionEnv,
	launchApp,
	quitMawok
} from '../lib/linux.mjs';
import { readSettings } from '../lib/settings-files.mjs';
import { expectStays, waitFor } from '../lib/wait.mjs';

// ログイン時の起動の .desktop (XDG autostart) を、アプリが起動したときに揃えるかを見る (crates/app/src/autostart.rs)。
// 設定画面のスイッチから OS へ書く道は、画面のテスト (crates/app/src/ui_tests) が偽の OS で見る。ここでは実物の .desktop を、
// 起動したときの揃え (オンなら今の実行ファイルを指すよう書き直す・オフなのに有効ならオンに合わせる・デスクトップで切られていれば書かない) で見る

const readEntry = () => fs.readFile(AUTOSTART_FILE, 'utf8').catch(() => null);
const entry = (exec, extra = '') =>
	`[Desktop Entry]\nType=Application\nName=Mawok\nExec=${exec}\n${extra}`;

test.describe('Linux: ログイン時の起動', () => {
	test.before(async () => {
		await ensureSessionEnv();
	});

	test.after(async () => {
		await quitMawok();
		await fs.rm(AUTOSTART_FILE, { force: true });
	});

	test('オンの設定で起動すると、ほかの実行ファイルを指す .desktop を今の実行ファイルに書き直す', async () => {
		await fs.mkdir(path.dirname(AUTOSTART_FILE), { recursive: true });
		await fs.writeFile(AUTOSTART_FILE, entry('/opt/old/mawok'));
		await launchApp({ autostart: true });
		const text = await waitFor(readEntry, (t) => t?.includes(`Exec=${APP_PATH}`), {
			label: '今の実行ファイルを指す .desktop'
		});
		assert.match(text, /^\[Desktop Entry\]$/m);
		assert.match(text, new RegExp(`^Exec=${APP_PATH}$`, 'm'));
		assert.match(text, /^X-GNOME-Autostart-enabled=true$/m);
		await quitMawok();
	});

	test('有効な .desktop があれば、オフの設定で起動しても消さず、設定をオンに合わせる', async () => {
		const enabled = entry(APP_PATH);
		await fs.writeFile(AUTOSTART_FILE, enabled);
		await launchApp({ autostart: false });
		// Linux の既定はオンで、既定の値は書かない (crates/app/src/settings.rs の save_autostart)
		await waitFor(
			() => readSettings(CONFIG_DIR),
			(settings) => settings?.autostart !== false,
			{ label: '設定がオンになる' }
		);
		assert.equal(await readEntry(), enabled);
		await quitMawok();
	});

	test('デスクトップの設定で切られた (Hidden=true) .desktop は、オンの設定で起動しても書き直さない', async () => {
		const hidden = entry(APP_PATH, 'Hidden=true\n');
		await fs.writeFile(AUTOSTART_FILE, hidden);
		await launchApp({ autostart: true });
		await expectStays(readEntry, hidden, { label: '切られた .desktop のまま', duration: 2000 });
	});
});
