// 確認の相手にするウィンドウ (貼り付け先・背後に出す窓) を、PowerShell で別のプロセスとして出し、前面にする
import { spawn } from 'node:child_process';
import { clickWindow } from './input.mjs';
import { powerShellArgs, waitForegroundWindow } from './os.mjs';
import { raiseWindow } from './window.mjs';
import { recordBeforeCleanup } from './windows-failure.mjs';

// 起動からウィンドウが出るまで待つ上限。VM が遅くなっている間は、PowerShell の起動と WPF の読み込みだけで 15 秒を
// 超えることがあるので、長めにとる。出ればすぐ先へ進み、プロセスが先に終わればすぐ失敗する
const LAUNCH_TIMEOUT_MS = 60_000;

/**
 * `script` でウィンドウを1つ出す。`script` は、ウィンドウが出たらハンドル (10 進) を標準出力に1行で書き、閉じるまで終わらない形にする。
 * 出しただけでは前面にならないことがある (Windows は、ほかのプロセスが前面にいる間に起動したものを前面にしないことがある) ので、
 * 前面にするときは `activate()` を呼ぶ。後始末に `close()` を必ず呼ぶこと
 *
 * @param {string} script
 * @param {string} name エラーの文に出す名前
 */
export async function launchHelperWindow(script, name) {
	const child = spawn('powershell', powerShellArgs(script), {
		stdio: ['ignore', 'pipe', 'inherit']
	});
	const exited = new Promise((resolve) => child.once('exit', resolve));

	let timeout;
	const opened = new Promise((resolve, reject) => {
		let buffered = '';
		timeout = setTimeout(
			() => reject(new Error(`${name}のウィンドウがタイムアウト内に出ませんでした`)),
			LAUNCH_TIMEOUT_MS
		);
		child.stdout.on('data', (chunk) => {
			buffered += chunk.toString();
			const line = buffered.match(/^(\d+)\r?\n/);
			if (line) resolve(line[1]);
		});
		child.once('error', reject);
		child.once('exit', (code) =>
			reject(new Error(`${name}のウィンドウが出る前にプロセスが終わりました (code=${code})`))
		);
	});
	let hwnd;
	try {
		hwnd = await recordBeforeCleanup(`${name}を開く`, () => opened);
	} catch (error) {
		child.kill();
		throw error;
	} finally {
		clearTimeout(timeout);
	}

	return {
		hwnd,

		/**
		 * クリックして前面にし、前面になるまで待つ。ほかのウィンドウ (最大化したターミナルなど) に覆われていることが
		 * あるので、クリックの前に重なり順だけ上げる
		 */
		async activate() {
			await raiseWindow(hwnd);
			await clickWindow(hwnd);
			await waitForegroundWindow(hwnd, `${name}を前面にする`);
		},

		/** ウィンドウを閉じ、プロセスが終わるまで待つ */
		async close() {
			if (child.exitCode === null && child.signalCode === null) child.kill();
			await exited;
		}
	};
}
