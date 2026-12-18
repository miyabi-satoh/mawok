// `just macos-check` の入口。macOS の自動の確認 (`macos/*.test.mjs`) を回す。
//
// Terminal.app から回す。e2e/ とリポジトリ直下の依存を入れ、今のツリーをビルドして /Applications/Mawok.app を差し替えてから回す
// (常用の Mawok がこのビルドになる。動いていれば終了し、終わっても起動し直さない)。差し替えと新しさの確かめは lib/macos-install.mjs。
// ADR: ほかの場所のビルドを指して回さない。Dock とログイン項目からの起動は /Applications に入れた版を開くので、
// 利用者がたどる道を確かめられないため。
// `--no-build` はビルドだけを飛ばす。前に作ったビルドを (違っていれば) 入れ、そのビルドの後にソースが変わっていれば止まる。
// 引数でテストファイルを選べる。`draft` のように名前だけなら `macos/<名前>.test.mjs`。
// `--restore` は、中断して残った控えから、設定・履歴・クリップボードなどを戻すだけ。
// `just gpui-macos-check-vm` は、VM の中で MAWOK_E2E_GPUI=1 を付けて呼ぶ。手元で作った GPUI 版 (scripts/bundle-macos-gpui.sh local が作る
// ユニバーサル・サンドボックスの版) を入れ、macos-gpui/*.test.mjs を回す (e2e/README.md「GPUI 版の macOS の確認」)
import { spawn } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { DEPS_COPIED_ENV, installDeps } from './lib/deps.mjs';
import {
	assertBuildIsCurrent,
	assertInstalledIsBuild,
	assertNoTestTargetOverride,
	installBuild
} from './lib/macos-install.mjs';
import { GPUI } from './lib/app-conf.mjs';
import { parseArgs, run, runPnpm, runTests, testFiles } from './lib/runner.mjs';

if (process.platform !== 'darwin') {
	console.error('[macos-check] macOS で回してください');
	process.exit(1);
}

const e2eDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(e2eDir, '..');
const IN_VM = Boolean(process.env[DEPS_COPIED_ENV]);
let options;
try {
	options = parseArgs(process.argv.slice(2), ['--restore', '--no-build']);
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(2);
}

try {
	await installDeps(e2eDir);
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(1);
}

const {
	FAILURE_CAPTURE_ARGS,
	FAILURE_DIR,
	assertGuiSession,
	assertPermissions,
	assertScreenUnlocked,
	quitMawok,
	restoreUserState,
	watchSystemDialogs
} = await import('./lib/macos.mjs');
try {
	await assertGuiSession();
	await assertScreenUnlocked();
	// 戻すときも、ログイン項目を戻すために Mawok を一度起動し、メニューバーのアイコンをアクセシビリティで待つ
	await assertPermissions({ screenCapture: !options.flags.has('--restore') });
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(1);
}

// 中断して控えが残ったときに、テストを回さずに戻す (Ctrl+C では後始末が走らない)
if (options.flags.has('--restore')) {
	const restored = await restoreUserState();
	console.log(restored ? '[macos-check] 控えから戻しました' : '[macos-check] 戻す控えはありません');
	process.exit(0);
}

try {
	assertNoTestTargetOverride();
	if (!IN_VM && !options.flags.has('--no-build')) {
		await installDeps(repoRoot);
		// .app だけを作る。DMG は確かめに使わず、作るのに時間がかかる。CI=true は just bundle と同じく、DMG の Finder の操作を省くため
		const code = GPUI
			? await run('bash', ['scripts/bundle-macos-gpui.sh', 'local'], repoRoot)
			: await runPnpm(['tauri', 'build', '--bundles', 'app'], repoRoot, {
					CI: 'true'
				});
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
} catch (error) {
	console.error(`[macos-check] ${error.message}`);
	process.exit(1);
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
		testFiles(GPUI ? 'macos-gpui' : 'macos', options.tests, e2eDir),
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
