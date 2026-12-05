// `just macos-check` の入口。macOS の自動の確認 (`macos/*.test.mjs`) を回す。
//
// Terminal.app から回す。ビルドはせず、常用の Mawok を使う (別のものは環境変数 MAWOK_APP で指す)。
// 引数でテストファイルを選べる。`draft` のように名前だけなら `macos/<名前>.test.mjs`。
// `--restore` は、中断して残った控えから、設定・履歴・クリップボードなどを戻すだけ
import { spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseArgs, runTests, testFiles } from './lib/runner.mjs';

if (process.platform !== 'darwin') {
	console.error('[macos-check] macOS で回してください');
	process.exit(1);
}

const e2eDir = path.dirname(fileURLToPath(import.meta.url));
let options;
try {
	options = parseArgs(process.argv.slice(2), ['--restore']);
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(2);
}

const {
	FAILURE_CAPTURE_ARGS,
	FAILURE_DIR,
	assertGuiSession,
	assertPermissions,
	assertScreenUnlocked,
	restoreUserState,
	watchSystemDialogs
} = await import('./lib/macos.mjs');
try {
	await assertGuiSession();
	await assertScreenUnlocked();
	// 戻すときも、利用者の状態に合わせて Mawok を起動し直し、メニューバーのアイコンをアクセシビリティで待つ
	await assertPermissions({ screenCapture: !options.flags.has('--restore') });
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(1);
}

// 中断して控えが残ったときに、テストを回さずに戻す (Ctrl+C では後始末が走らない)
if (options.flags.has('--restore')) {
	const restored = await restoreUserState();
	console.log(
		restored === null ? '[macos-check] 戻す控えはありません' : '[macos-check] 控えから戻しました'
	);
	process.exit(0);
}

// 前の実行で落ちた時点の記録と混ざらないよう、回す前に空にする
await fs.rm(FAILURE_DIR, { recursive: true, force: true });
const caffeinate = spawn('caffeinate', ['-d', '-i', '-u', '-w', String(process.pid)], {
	detached: false,
	stdio: 'ignore'
});
caffeinate.on('error', (error) =>
	console.error(`[macos-check] caffeinate を起動できません: ${error.message}`)
);
let dialogSeen = false;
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
});
try {
	process.exitCode = await runTests(
		testFiles('macos', options.tests, e2eDir),
		e2eDir,
		FAILURE_CAPTURE_ARGS
	);
} finally {
	await stopWatching();
	await writes;
	caffeinate.kill();
	if (dialogSeen) {
		console.error(
			process.exitCode === 0
				? '[macos-check] 実行中にシステムの確認のダイアログが出ました (e2e/screenshots/macos-failures/system-dialogs.txt)'
				: '[macos-check] 落ちたのは、途中で出たシステムの確認のダイアログのせいかもしれません (e2e/screenshots/macos-failures/system-dialogs.txt)'
		);
	}
}
