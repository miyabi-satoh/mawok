// `just macos-check-vm` が VM の中で実行する入口。macOS の自動の確認 (`macos/*.test.mjs`) を回す (e2e/README.md「macOS の確認」)。
//
// 手元で作った版 (scripts/bundle-macos.sh local が作るサンドボックスの版) で、VM の /Applications/Mawok.app を差し替えてから回す。差し替えと新しさの確かめは lib/macos-install.mjs。
// ADR: ほかの場所のビルドを指して回さない。Dock とログイン項目からの起動は /Applications に入れた版を開くので、
// 利用者がたどる道を確かめられないため。
// `--no-build` はビルドだけを飛ばす。前に作ったビルドを (違っていれば) 入れ、そのビルドの後にソースが変わっていれば止まる。
// 引数でテストファイルを選べる。`draft` のように名前だけなら `macos/<名前>.test.mjs`
import { spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEPS_COPIED_ENV, installDeps } from './lib/deps.mjs';
import {
	assertBuildIsCurrent,
	assertInstalledIsBuild,
	installBuild
} from './lib/macos-install.mjs';
import { countCrashes, watchCrashes } from './lib/macos-crash-record.mjs';
import {
	exitOnError,
	killRunning,
	parseArgs,
	run,
	runTests,
	testFiles,
	waitForChildOnInterrupt
} from './lib/runner.mjs';

if (process.platform !== 'darwin') {
	console.error('[macos-check] macOS で回してください');
	process.exit(1);
}

const e2eDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(e2eDir, '..');
const IN_VM = Boolean(process.env[DEPS_COPIED_ENV]);
const options = await exitOnError('macos-check', 2, () =>
	parseArgs(process.argv.slice(2), ['--no-build'])
);

await exitOnError('macos-check', 1, () => installDeps(e2eDir));

const {
	FAILURE_CAPTURE_ARGS,
	FAILURE_DIR,
	LOG_PATH,
	REGULAR_LOG_PATH,
	assertGuiSession,
	assertPermissions,
	assertScreenUnlocked,
	holdUserState,
	quitMawok,
	recordBeforeCleanup,
	restoreUserState,
	watchSystemDialogs
} = await import('./lib/macos.mjs');
await exitOnError('macos-check', 1, async () => {
	await assertGuiSession();
	await assertScreenUnlocked();
	await assertPermissions();
});

// 前の実行で落ちた時点の記録と混ざらないよう、記録を残しうる処理 (前の回の控えの戻しなど) より先に空にする
await fs.rm(FAILURE_DIR, { recursive: true, force: true });
await exitOnError('macos-check', 1, async () => {
	if (!IN_VM && !options.flags.has('--no-build')) {
		await installDeps(repoRoot);
		// .app だけを作る
		const code = await run('bash', ['scripts/bundle-macos.sh', 'local'], repoRoot);
		if (code !== 0) {
			console.error('[macos-check] ビルドに失敗しました');
			process.exit(code);
		}
	}
	if (!IN_VM) await assertBuildIsCurrent();
	// 前の回が中断して控えが残っていれば、差し替える前に戻す
	if (await restoreUserState()) console.log('[macos-check] 前の回の控えから戻しました');
	await installBuild({ quitMawok });
	await assertInstalledIsBuild();
});

const crashes = watchCrashes({ dir: FAILURE_DIR, logs: [LOG_PATH, REGULAR_LOG_PATH] });
const caffeinate = spawn('caffeinate', ['-d', '-i', '-u', '-w', String(process.pid)], {
	detached: false,
	stdio: 'ignore'
});
caffeinate.on('error', (error) =>
	console.error(`[macos-check] caffeinate を起動できません: ${error.message}`)
);
let dialogSeen = false;
let testFailed = false;
let writes = Promise.resolve();
const stopWatching = watchSystemDialogs((windows) => {
	dialogSeen = true;
	for (const { owner, name } of windows) {
		const line = `[macos-check] システムの確認のダイアログが出ています: ${owner}「${name}」。答えないと、テストの操作が届かずに落ちることがあります`;
		console.error(line);
		const sound = spawn('afplay', ['/System/Library/Sounds/Glass.aiff'], { stdio: 'ignore' });
		sound.on('error', () => {});
		writes = writes
			.then(async () => {
				await fs.mkdir(FAILURE_DIR, { recursive: true });
				await fs.appendFile(path.join(FAILURE_DIR, 'system-dialogs.txt'), `${line}\n`);
			})
			.catch((error) =>
				console.error(`[macos-check] ダイアログを記録できません: ${error.message}`)
			);
	}
}, giveUp);

/**
 * 画面が止まったら、残りのテストも後始末もせずに、全体を失敗で終わらせる。同じ VM では続きも後始末も、上限まで待って落ちるだけになる。
 * VM の複製は流し手が消す。VM の外で回したときは、残った控えから次の回の始めに戻す
 */
function giveUp() {
	console.error(
		'[macos-check] 窓の一覧の問い合わせ (CGWindowListCopyWindowInfo) が 60 秒たっても戻りません。画面 (WindowServer) が止まったとみて、残りのテストも後始末もせずに終わります。Mawok の不具合ではないので、確認を実行し直してください'
	);
	killRunning();
	process.exit(1);
}

// 中断されたら、テスト側の後始末を待ってから、利用者の状態を戻す
waitForChildOnInterrupt();
try {
	// 控えるのと戻すのは、すべてのファイルを通して1回だけにする。戻すときはログイン項目を外すために起動もするので、
	// ファイルごとに行うと、その分の起動と終了がファイルの数だけ増える。控えが揃う前に落ちたときは、まだ何も変えていないので、restoreUserState は控えを捨てるだけになる
	try {
		await recordBeforeCleanup('利用者の状態を控える', holdUserState);
		process.exitCode = await runTests(
			testFiles('macos', options.tests, e2eDir),
			e2eDir,
			FAILURE_CAPTURE_ARGS,
			{
				onFailure: () => {
					testFailed = true;
				},
				countCrashes
			}
		);
	} finally {
		await restoreUserState();
	}
} finally {
	await stopWatching();
	await writes;
	caffeinate.kill();
	const { reports, crashed } = await crashes.collect({
		failed: testFailed || process.exitCode !== 0
	});
	// 利用者の状態を控える・戻す間に落ちた分は、runTests の結果に入らない
	if (crashed) process.exitCode ||= 1;
	if (reports.length > 0) {
		console.error(
			`[macos-check] 実行中に Mawok が落ちました (${reports.length} 件)。クラッシュの記録とアプリのログは e2e/screenshots/macos-failures/ にあります: ${reports.join(', ')}`
		);
	}
	if (dialogSeen) {
		console.error(
			process.exitCode === 0
				? '[macos-check] 実行中にシステムの確認のダイアログが出ました (e2e/screenshots/macos-failures/system-dialogs.txt)'
				: '[macos-check] 落ちたのは、途中で出たシステムの確認のダイアログのせいかもしれません (e2e/screenshots/macos-failures/system-dialogs.txt)'
		);
	}
}
