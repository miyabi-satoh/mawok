// アンインストール (e2e/README.md「GPUI 版の Windows の確認」)。最後に流す。
// EXE 版のファイルが無い環境で、設定がパッケージの LocalCache に回され (Local は Windows 11 だけ回される)、EXE 版の場所に設定ができないことを見てから外し、
// パッケージごとの場所 (%LOCALAPPDATA%\Packages\<ファミリー名>) がまるごと消えることを見る

import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { before, describe, test } from 'node:test';
import { runPowerShell } from '../lib/os.mjs';
import { waitFor } from '../lib/wait.mjs';
import {
	BASE_SETTINGS,
	EXE_DATA_DIRS,
	LOCAL_REDIRECTED,
	OUT_DIR,
	PACKAGE_NAME,
	captureOnFailure,
	dataDirs,
	launch,
	logFile,
	packageDataDir,
	requirePackage,
	stopMawok,
	writeSettings
} from './lib.mjs';

describe('アンインストール', () => {
	let pkg;

	before(async () => {
		pkg = await requirePackage();
		await stopMawok();
		writeSettings(pkg, BASE_SETTINGS);
	});

	test('設定・ログは LocalCache に回され、アンインストールでまるごと消える', async (t) => {
		await captureOnFailure(t, async () => {
			await launch(pkg);
			const dirs = dataDirs(pkg);
			assert.ok(
				fs.existsSync(path.join(dirs.roaming, 'settings.toml')),
				'回された先の settings.toml'
			);
			assert.ok(fs.existsSync(logFile(pkg)), '回された先のログ');
			assert.ok(fs.existsSync(path.join(dirs.local, 'device.json')), 'device.json');
			assert.equal(fs.existsSync(EXE_DATA_DIRS.roaming), false, 'EXE 版の場所に設定ができない');
			if (LOCAL_REDIRECTED)
				assert.equal(fs.existsSync(EXE_DATA_DIRS.local), false, 'EXE 版の場所にログができない');
			await stopMawok();
			// 外すとログも消えるので、先に記録へ写す
			fs.copyFileSync(logFile(pkg), path.join(OUT_DIR, 'app-Mawok-before-uninstall.log'));
			const dataDir = packageDataDir(pkg);
			await runPowerShell('Get-AppxPackage -Name $args[0] | Remove-AppxPackage', [PACKAGE_NAME]);
			await waitFor(
				() => fs.existsSync(dataDir),
				(exists) => !exists,
				{ label: `${dataDir} が消える`, timeout: 15000 }
			);
			assert.equal(fs.existsSync(EXE_DATA_DIRS.roaming), false);
			// Windows 10 では Local が回されないので、ログ・デバイスの設定・設定の控えはアンインストールの後も残る (OS の動き)
			assert.equal(fs.existsSync(EXE_DATA_DIRS.local), !LOCAL_REDIRECTED);
		});
	});
});
