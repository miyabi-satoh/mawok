// `just linux-check` の入口。Linux の自動の確認 (`linux/*.test.mjs`) を、Hyprland か GNOME の上で回す。
// VM の中で回すときは linux-vm-run.mjs がこれを VM の中で動かす。
//
// ビルドはしない。e2e/ の依存を入れ、入れてある /usr/bin/mawok で回す。CI では回さない
// (runner に Wayland のデスクトップと portal が無いため)。
// `MAWOK_E2E_APP=gpui` では GPUI 版の組 (`linux-gpui/*.test.mjs`) を回す (just gpui-linux-check-vm)。
// 引数でテストファイルを選べる。`tray` のように名前だけなら `linux/<名前>.test.mjs`。
// `--restore` は、中断して残った控えから、ログイン時の起動・クリップボード・ホットキーの割り当てを戻すだけ (常用の Mawok は起動し直さない)
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { installDeps } from './lib/deps.mjs';
import { parseArgs, runTests, testFiles, waitForChildOnInterrupt } from './lib/runner.mjs';

if (process.platform !== 'linux') {
	console.error('[linux-check] Linux で回してください');
	process.exit(1);
}

const e2eDir = path.dirname(fileURLToPath(import.meta.url));
let options;
try {
	options = parseArgs(process.argv.slice(2), ['--restore']);
} catch (error) {
	console.error(`[linux-check] ${error.message}`);
	process.exit(2);
}

try {
	if (process.env.MAWOK_APP !== undefined) {
		// ADR: ほかの場所のビルドを指して回さない。起動の入口のテストは、アプリの一覧の .desktop・mawok --toggle・
		// ログイン時の起動から /usr/bin/mawok を起動するので、利用者がたどる道を確かめられないため
		throw new Error(
			'MAWOK_APP が付いています。起動の入口はどれも /usr/bin/mawok を起動するので、ほかの場所のビルドは指せません。ビルドを /usr/bin/mawok に入れ、MAWOK_APP を外して回してください (e2e/README.md「Linux の確認」)'
		);
	}
	await installDeps(e2eDir);
} catch (error) {
	console.error(`[linux-check] ${error.message}`);
	process.exit(1);
}

const {
	FAILURE_CAPTURE_ARGS,
	FAILURE_DIR,
	ensureSessionEnv,
	holdUserState,
	preflight,
	restoreUserState
} = await import('./lib/linux.mjs');

if (options.flags.has('--restore')) {
	await ensureSessionEnv();
	const restored = await restoreUserState();
	console.log(restored ? '[linux-check] 控えから戻しました' : '[linux-check] 戻す控えはありません');
	process.exit(0);
}

try {
	await preflight();
} catch (error) {
	console.error(`[linux-check] ${error.message}`);
	process.exit(1);
}

// 中断されたら、テスト側の後始末を待ってから、利用者の状態を戻す
waitForChildOnInterrupt();
// 前の実行で落ちた時点の記録と混ざらないよう、回す前に空にする
await fs.rm(FAILURE_DIR, { recursive: true, force: true });
// 常用の Mawok と同時には動かせない (単一起動とホットキーが OS の上で1つ) ので、始めに止める。終わっても起動し直さない
try {
	// 控えの途中で落ちても、取れた分は finally で戻す
	await holdUserState();
	process.exitCode = await runTests(
		testFiles(process.env.MAWOK_E2E_APP === 'gpui' ? 'linux-gpui' : 'linux', options.tests, e2eDir),
		e2eDir,
		FAILURE_CAPTURE_ARGS
	);
} finally {
	try {
		await restoreUserState();
	} catch (error) {
		console.warn(
			`[linux-check] 利用者の状態を戻せませんでした (just linux-check --restore で戻せます): ${error.message}`
		);
	}
}
