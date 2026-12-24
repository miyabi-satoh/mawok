// 確認の間に Mawok が落ちたら、OS のクラッシュの記録 (.ips) とアプリのログを集める (e2e/README.md「落ちたときの記録」)。
// テストが通っていても、.ips が増えていれば集める。集めるのに失敗しても、テストの結果は変えずにログに出す
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { INSTALLED_APP } from './macos-install.mjs';
import { PROCESS_NAME } from './posix.mjs';
import { sleep } from './wait.mjs';

const execFileAsync = promisify(execFile);

const REPORTS_DIR = path.join(os.homedir(), 'Library', 'Logs', 'DiagnosticReports');
/** 落ちてから .ips が書かれるまで待つ長さ (ミリ秒)。OS は、落ちた後に別のプロセスで書く */
const REPORT_DELAY = 10_000;

async function crashReports() {
	const names = await fs.readdir(REPORTS_DIR).catch((error) => {
		if (error.code === 'ENOENT') return [];
		throw error;
	});
	return names.filter((name) => name.startsWith(`${PROCESS_NAME}-`) && name.endsWith('.ips'));
}

/**
 * ログにある Mawok のアドレスを、関数とファイルの行に直す。ログのスタックは関数の名前だけで、最適化で呼び出し元に
 * 埋め込まれた関数が出ないため。記号を外したビルドでは引けないので、空を返す
 */
async function resolveFrames(log) {
	const binary = path.join(INSTALLED_APP, 'Contents', 'MacOS', PROCESS_NAME);
	const lines = [];
	// 起動のたびに、読み込まれる場所が変わる
	for (const run of log.split('mawok is loaded at ').slice(1)) {
		const base = run.match(/^0x[0-9a-f]+/)?.[0];
		const addresses = [
			...new Set([...run.matchAll(/^\t\d+ mawok (0x[0-9a-f]+) /gm)].map((match) => match[1]))
		];
		if (base === undefined || addresses.length === 0) continue;
		// スタックのアドレスは呼び出しから戻る先なので、1つ前の命令で呼び出した行を引く
		const calls = addresses.map((address) => `0x${(BigInt(address) - 1n).toString(16)}`);
		const arch = process.arch === 'x64' ? 'x86_64' : 'arm64';
		// 埋め込まれた関数は内側から1行ずつ出るので、アドレスごとの区切りの行を入れる
		let names;
		try {
			const { stdout } = await execFileAsync(
				'atos',
				['-o', binary, '-arch', arch, '-l', base, '-i', '-d', '=====', ...calls],
				{ maxBuffer: 64 * 1024 * 1024, timeout: 60_000 }
			);
			names = stdout.split('\n=====\n');
		} catch (error) {
			// 1回分を引けなくても、ほかの起動の分は残す
			console.error(`[macos-check] スタックの行を引けませんでした: ${error.message}`);
			continue;
		}
		lines.push(`mawok is loaded at ${base}`);
		addresses.forEach((address, index) => {
			lines.push(`${address} ${(names[index] ?? '').trim().replaceAll('\n', ' <- ')}`);
		});
	}
	// 記号を外したビルドでは、行が1つも出ない
	return lines.some((line) => /\.rs:\d+\)/.test(line)) ? `${lines.join('\n')}\n` : '';
}

/** アプリのログを、回って名前の変わった分も含めて `dir` に写す。プロファイルのログと常用のログはフォルダーの名前で分ける */
async function copyLogs(logs, dir) {
	for (const log of logs) {
		const from = path.dirname(log);
		const current = path.basename(log);
		const names = (await fs.readdir(from).catch(() => [])).filter((name) =>
			/^Mawok.*\.log$/.test(name)
		);
		if (names.length === 0) continue;
		const to = path.join(dir, path.basename(from));
		await fs.mkdir(to, { recursive: true });
		// 古い順につなぐ。起動の行とその後のスタックが、回って別のファイルに分かれることがある
		const ordered = [...names.filter((name) => name !== current).sort(), current];
		let text = '';
		for (const name of ordered.filter((name) => names.includes(name))) {
			await fs.copyFile(path.join(from, name), path.join(to, name));
			text += await fs.readFile(path.join(to, name), 'utf8');
		}
		const frames = await resolveFrames(text);
		if (frames !== '') await fs.writeFile(path.join(to, 'frames.txt'), frames);
	}
}

/**
 * クラッシュの記録を見張る。すべて回した後に `collect` を呼ぶと、増えた .ips があるか `failed` なら `dir` に集め、増えた .ips の名前を返す。
 * 最後に1回だけ集めてよいのは、確認で起動したアプリは古いログを消さないため (crates/app/src/view_log.rs の KEEP_LOGS)
 *
 * @param {{ dir: string, logs: string[] }} options `dir` は集める先、`logs` はアプリのログ
 */
export function watchCrashes({ dir, logs }) {
	const before = crashReports().catch((error) => {
		console.error(`[macos-check] クラッシュの記録の一覧を読めませんでした: ${error.message}`);
		return null;
	});
	return {
		async collect({ failed }) {
			const reports = [];
			try {
				await sleep(REPORT_DELAY);
				const known = await before;
				// 始める前の一覧が無ければ、増えた分を見分けられないので、アプリのログだけを集める
				const added =
					known === null ? [] : (await crashReports()).filter((report) => !known.includes(report));
				if (added.length === 0 && !failed) return reports;
				await fs.mkdir(dir, { recursive: true });
				for (const report of added) {
					await fs.copyFile(path.join(REPORTS_DIR, report), path.join(dir, report));
					reports.push(report);
				}
				await copyLogs(logs, path.join(dir, 'logs'));
			} catch (error) {
				console.error(`[macos-check] クラッシュの記録を集められませんでした: ${error.message}`);
			}
			return reports;
		}
	};
}
