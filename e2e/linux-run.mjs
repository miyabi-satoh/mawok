// `just linux-check-vm` が VM の中で実行する入口。Linux の自動の確認 (`linux/*.test.mjs`) を、Hyprland か GNOME の上で回す。
//
// ビルドはしない。e2e/ の依存を入れ、入れてある /usr/bin/mawok で回す。CI では回さない
// (runner に Wayland のデスクトップと portal が無いため)。
// 引数でテストファイルを選べる。`tray` のように名前だけなら `linux/<名前>.test.mjs`。
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { installDeps } from './lib/deps.mjs';
import {
	exitOnError,
	parseArgs,
	runTests,
	testFiles,
	waitForChildOnInterrupt
} from './lib/runner.mjs';

if (process.platform !== 'linux') {
	console.error('[linux-check] Linux で回してください');
	process.exit(1);
}

const e2eDir = path.dirname(fileURLToPath(import.meta.url));
const options = await exitOnError('linux-check', 2, () => parseArgs(process.argv.slice(2), []));

await exitOnError('linux-check', 1, () => installDeps(e2eDir));

const {
	FAILURE_CAPTURE_ARGS,
	FAILURE_DIR,
	LOG_PATH,
	countCrashes,
	holdUserState,
	preflight,
	recordBeforeCleanup,
	restoreUserState
} = await import('./lib/linux.mjs');

await exitOnError('linux-check', 1, preflight);

// 中断されたら、テスト側の後始末を待ってから、利用者の状態を戻す
waitForChildOnInterrupt();
// 前の実行で落ちた時点の記録と混ざらないよう、回す前に空にする
await fs.rm(FAILURE_DIR, { recursive: true, force: true });

/** 落ちた回のアプリのログを写す */
async function keepLog(file, attempt) {
	const name = `${path.basename(file, '.test.mjs')} ${attempt}回目 Mawok.log`;
	try {
		await fs.mkdir(FAILURE_DIR, { recursive: true });
		await fs.copyFile(LOG_PATH, path.join(FAILURE_DIR, name));
	} catch (error) {
		console.error(`[linux-check] アプリのログを残せませんでした: ${error.message}`);
	}
}

// 常用の Mawok と同時には動かせない (単一起動とホットキーが OS の上で1つ) ので、始めに止める。終わっても起動し直さない
try {
	// 控えの途中で落ちても、取れた分は finally で戻す
	await recordBeforeCleanup('利用者の状態を控える', holdUserState);
	process.exitCode = await runTests(
		testFiles('linux', options.tests, e2eDir),
		e2eDir,
		FAILURE_CAPTURE_ARGS,
		{ onFailure: keepLog, countCrashes }
	);
} finally {
	try {
		await restoreUserState();
	} catch (error) {
		console.warn(`[linux-check] 利用者の状態を戻せませんでした: ${error.message}`);
	}
}
