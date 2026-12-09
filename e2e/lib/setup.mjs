import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { startTauriDriver } from './tauri-driver.mjs';
import { MSEDGEDRIVER_ENV, resolveMsedgedriver } from './msedgedriver.mjs';
import {
	AUTOSTART_HELD_ENV,
	captureIfFailed,
	ensureMawokNotRunning,
	recoverStaleAppsThemeIfAny,
	recoverStaleAutostartBackupIfAny,
	snapshotAutostartEntry,
	stopPowerShell
} from './os.mjs';
import { launchApp } from './app.mjs';
import { neutralizeForeground } from './input.mjs';
import { PROFILE_ENV } from './app-conf.mjs';
import { markLog, readLogSince } from './files.mjs';
import { waitFor } from './wait.mjs';
import {
	APP_DATA_DIRS,
	acquireLock,
	releaseLock,
	recoverStaleBackupIfAny,
	registerCrashRecovery
} from './config.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, '..', '..');
const LOG_PATH = path.join(APP_DATA_DIRS.local, 'logs', 'Mawok.log');

/**
 * 1テストファイルぶんの前後処理をまとめる。
 * - 実行の排他ロックを取る (2つの `just e2e` が同時に 設定の置き場を取り合わないため)
 * - 前回の実行が中断されて 設定の置き場やログイン時の起動の登録の控えが残っていれば書き戻し、以後の中断にも備える。
 *   登録の控えと書き戻しは、run.mjs を通さずに回すときだけ行う (`just e2e` では run.mjs が全体の前後で1度だけ行う)
 * - 常用の Mawok が動いていないことを確認する (動いていれば終了する。起動し直すのは run.mjs だけ)
 * - tauri-driver を起動する
 * - テストごとに新しい Mawok インスタンスを起動して WebDriver セッションに繋ぎ、画面の読み込みを待つ
 *
 * @returns {{
 *   before: () => Promise<void>,
 *   after: () => Promise<void>,
 *   newClient: (options?: { waitForPage?: boolean }) => Promise<WebdriverIO.Browser>,
 *   closeClient: (client: WebdriverIO.Browser) => Promise<void>,
 * }}
 */
export function createSuite() {
	let driver;
	let lockToken;
	let autostart;

	async function closeClient(client) {
		// テストの本体が落ちていたら、窓を閉じる前に、その時点の画面と窓の一覧を残す (windows-failure-capture.mjs)
		await captureIfFailed();
		try {
			await client.deleteSession();
		} catch {
			// セッションが既に切れていてもよい
		}
		// deleteSession() で Mawok プロセスも終了するはず。終了が遅れて残っていたら、
		// 次のテストのアプリが single-instance で起動できないので、少し待ってから終了させる
		await ensureMawokNotRunning();
	}

	return {
		async before() {
			// ドライバーが無ければ、Mawok の終了や控えなど、ほかに手を付ける前に止める
			const msedgedriverPath =
				process.env[MSEDGEDRIVER_ENV] || (await resolveMsedgedriver(repoRoot));
			lockToken = await acquireLock();
			await recoverStaleBackupIfAny();
			await recoverStaleAppsThemeIfAny();
			// run.mjs から回すときは、run.mjs が全体の前後で1度だけ控えて戻す (AUTOSTART_HELD_ENV)。
			// そのときの控えのファイルは run.mjs のもので、ここで書き戻してはいけない
			const held = process.env[AUTOSTART_HELD_ENV] === '1';
			if (!held) await recoverStaleAutostartBackupIfAny();
			registerCrashRecovery(lockToken);
			await ensureMawokNotRunning();
			// E2E が起動するアプリは、設定や OS の登録しだいで、ログイン時の起動を E2E の実行ファイルのパスで登録し直す
			// (設定の置き場に autostart がなければ既定はオン)。run.mjs を通さずに回すときは、テストファイルごとに控えて戻す
			if (!held) autostart = await snapshotAutostartEntry();
			driver = await startTauriDriver({ msedgedriverPath });
		},
		async after() {
			try {
				await driver?.stop();
			} finally {
				try {
					await autostart?.restore();
				} finally {
					await releaseLock(lockToken);
					await stopPowerShell();
				}
			}
		},
		/**
		 * 既定では、画面の読み込みを待つため、下書きの入力欄が出るまで待ってから返す (DOM で見るので、
		 * ネイティブのウィンドウが隠れていても通る)。`waitForPage: false` は、初めての起動のように
		 * 起動した直後の振る舞いを、読み込みを待つ前から見るときに使う
		 */
		async newClient({ waitForPage = true } = {}) {
			// 前のテストの後始末 (closeClient) が終わっている前提だが、まだ残っていたり、
			// テストを node で直接回して常用版が動いていたりしたら、ここで終了させる
			await ensureMawokNotRunning();
			// 前面をシェルが握ったままだと、起動したアプリの前面化が通らない。テストの頭でニュートラルにしておく
			await neutralizeForeground();
			const mark = markLog(LOG_PATH);
			const client = await launchApp({ port: driver.port });
			// プロファイルを見ない版 (ビルドが古い) は、常用の置き場で動いて利用者の設定を書き換える。
			// プロファイルの置き場にログが書かれなければ、何も試さずに止める
			try {
				await waitFor(
					async () => readLogSince(LOG_PATH, mark),
					(log) => log !== '',
					{
						timeout: 10_000,
						label: 'プロファイルのログの書き込み'
					}
				);
			} catch {
				await closeClient(client).catch(() => {});
				throw new Error(
					`起動した Mawok が ${PROFILE_ENV} を見ていません (${LOG_PATH} にログが書かれません)。` +
						'--no-build を付けずに回してビルドし直してください'
				);
			}
			if (!waitForPage) return client;
			try {
				await client.$('textarea').waitForDisplayed({ timeout: 5000 });
			} catch (error) {
				// 呼ぶ側に client が渡らず後始末できないので、ここで閉じてから投げる
				await closeClient(client).catch(() => {});
				throw error;
			}
			return client;
		},
		closeClient
	};
}
