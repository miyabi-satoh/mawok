// `just e2e` の入口。画面がロック中でないことを確かめ (消えていれば起こし)、終わるまで画面を点けたまま、
// リリース版 (インストーラー抜き・LTO なし) をビルドし直してからテストを回す。
//
// 引数でテストファイルを選べる。`draft-clipboard` のように名前だけなら `tests/<名前>.test.mjs`、
// パスやグロブならそのまま使う。省略すると全部回す。ファイルは1つずつ `node` で直接回す (runner.mjs の runTests)。
//
// `--no-build` を付けるとビルドだけを飛ばす (画面とスタンバイの面倒は、これまでどおり見る)。
// コードを変えずに続けて回すときのためのもので、成果物の新しさで自動では判断しない。
// 自動にすると、古いビルドで回していることに気づかないまま通ってしまう。
import { execFile } from 'node:child_process';
import { stat } from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { ensureSessionReady, keepDisplayOn } from './lib/power.mjs';
import {
	AUTOSTART_HELD_ENV,
	restartMawok,
	stopRunningMawok,
	clearAutostartEntry,
	clearFailures,
	FAILURE_CAPTURE_ARGS,
	recoverStaleAutostartBackupIfAny,
	snapshotAutostartEntry,
	stopPowerShell
} from './lib/os.mjs';
import { APP_PATH } from './lib/paths.mjs';
import { installDeps } from './lib/deps.mjs';
import { MSEDGEDRIVER_ENV, resolveMsedgedriver } from './lib/msedgedriver.mjs';
import { parseArgs, run, runTests, testFiles, waitForChildOnInterrupt } from './lib/runner.mjs';

const execFileAsync = promisify(execFile);
const e2eDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(e2eDir, '..');

/** `git` を回して結果を1つの文字列で返す。回せなければ `null` */
async function git(args) {
	try {
		return (await execFileAsync('git', args, { cwd: repoRoot })).stdout.trim();
	} catch {
		return null;
	}
}

/** ローカル時刻の `YYYY-MM-DD HH:mm:ss` */
function formatTime(date) {
	const pad = (value) => String(value).padStart(2, '0');
	return (
		`${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ` +
		`${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
	);
}

/**
 * ビルドを飛ばすとき、どのビルドで回すのかを先に出す。回せるなら `true`。
 *
 * 実行ファイルが無ければ、黙ってビルドし直さずに、何をすればよいかを書いて `false` を返す。
 * コミットや作業ツリーとの新旧は、実行ファイルの更新時刻との比べで見ているだけなので、
 * 目安であって保証ではない (古いコミットに戻した後などは、新しくなくても中身は合っていない)
 */
async function reportBuild() {
	let builtAt;
	try {
		builtAt = (await stat(APP_PATH)).mtime;
	} catch {
		console.error(`[e2e] --no-build を付けましたが、実行ファイルがありません: ${APP_PATH}`);
		console.error('[e2e] 先に --no-build なしで1度回してください');
		return false;
	}
	console.log('[e2e] ビルドを飛ばします (--no-build)');
	console.log(`[e2e]   実行ファイル: ${APP_PATH}`);
	console.log(`[e2e]   ビルドした時刻: ${formatTime(builtAt)}`);

	const head = await git(['rev-parse', '--short', 'HEAD']);
	const committedAt = await git(['log', '-1', '--format=%cI']);
	console.log(
		`[e2e]   今の HEAD: ${head ?? '読めませんでした'}` +
			(committedAt
				? ` (${formatTime(new Date(committedAt))} のコミット)`
				: ' (コミット時刻は読めませんでした)')
	);
	if (committedAt && new Date(committedAt) > builtAt) {
		console.log('[e2e]   ※ HEAD のコミットは、この実行ファイルより後です。古いビルドで回します');
	}

	const dirty = await git(['status', '--porcelain']);
	if (dirty === null) console.log('[e2e]   作業ツリー: 読めませんでした');
	else if (dirty === '') console.log('[e2e]   作業ツリー: 変更なし');
	else {
		const count = dirty.split('\n').length;
		console.log(`[e2e]   ※ 作業ツリーに ${count} 件の変更があります。ビルドに入っていません`);
	}
	return true;
}

let options;
try {
	options = parseArgs(process.argv.slice(2), ['--no-build']);
} catch (error) {
	console.error(`[e2e] ${error.message}`);
	process.exit(2);
}

try {
	process.env[MSEDGEDRIVER_ENV] = await resolveMsedgedriver(repoRoot);
} catch (error) {
	for (const line of error.message.split('\n')) console.error(`[e2e] ${line}`);
	process.exit(1);
}

try {
	await installDeps(e2eDir);
	if (!options.flags.has('--no-build')) await installDeps(repoRoot);
} catch (error) {
	console.error(`[e2e] ${error.message}`);
	process.exit(1);
}

// 中断されたら、テスト側が 設定の置き場を書き戻して終わるのを待ってから、画面を点けておく要求を取り消す
// (2回目の Ctrl+C で待たずに終わったときは、パイプが閉じれば取り消される)
waitForChildOnInterrupt();

await ensureSessionReady();
// 常用版が動いていると single-instance でテストのアプリを起動できないので、頼まずに終了し、終わったら戻す。
// 書きかけの下書きは失われるが、開発に使う機の常用版のデータは維持しない決め
const stoppedMawok = await stopRunningMawok();
// テストは別のプロセスで回るので、ここで立ち上げた PowerShell はビルドとテストのあいだ使わない
let display;
try {
	await stopPowerShell();
	display = await keepDisplayOn();
	let code = 0;
	if (options.flags.has('--no-build')) {
		if (!(await reportBuild())) code = 2;
	} else {
		// ADR: インストーラー抜きで、LTO を切って組み直す。配る版と同じコードで最適化だけが違い、
		// ビルドの時間の大半を占める LTO を省ける。LTO ありの配る形 (MSIX) は msix-check が見る。
		// Node は .cmd を直には起動できないので、cmd.exe 経由で pnpm を呼ぶ
		code = await run('cmd.exe', ['/c', 'pnpm', 'tauri', 'build', '--no-bundle'], repoRoot, {
			CARGO_PROFILE_RELEASE_LTO: 'false',
			CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16'
		});
	}
	if (code === 0) {
		// ログイン時の起動の登録は、全体の前後で1度だけ控えて戻し、回している間は外しておく。
		// 外しておけば、autostart をオフにしたテストの設定 (config.mjs の beginTestConfig) で起動したアプリは登録に触れない。
		// テストのプロセスには AUTOSTART_HELD_ENV で伝え、テストファイルごとの控えと書き戻しをさせない
		await recoverStaleAutostartBackupIfAny();
		const autostart = await snapshotAutostartEntry();
		try {
			await clearAutostartEntry();
			await stopPowerShell();
			process.env[AUTOSTART_HELD_ENV] = '1';
			await clearFailures();
			code = await runTests(
				testFiles('tests', options.tests, e2eDir),
				e2eDir,
				FAILURE_CAPTURE_ARGS
			);
		} finally {
			await autostart.restore();
			await stopPowerShell();
		}
	}
	process.exitCode = code;
} finally {
	// 片方が投げても、もう片方は行う。起動し直しの失敗は、テストの結果を隠さないようログだけにする
	try {
		await display?.release();
	} catch (error) {
		console.warn(`[e2e] 画面を点けておく要求を取り消せませんでした: ${error.message}`);
	}
	try {
		await restartMawok(stoppedMawok, APP_PATH);
	} catch (error) {
		console.warn(`[e2e] 終了した mawok.exe を起動し直せませんでした: ${error.message}`);
	}
}
