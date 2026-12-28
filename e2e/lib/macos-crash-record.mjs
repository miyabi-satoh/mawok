// 確認の間に Mawok が落ちたら、OS のクラッシュの記録 (.ips) とアプリのログを集める (e2e/README.md「落ちたときの記録」)。
// テストが通っていても、.ips が増えていれば集める。集めるのに失敗しても、ログに出すだけにする (落ちた回があれば失敗にするのは runner.mjs)
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';
import { INSTALLED_APP } from './macos-install.mjs';
import { PROCESS_NAME } from './posix.mjs';
import { sleep, waitFor } from './wait.mjs';

const execFileAsync = promisify(execFile);

const REPORTS_DIR = path.join(os.homedir(), 'Library', 'Logs', 'DiagnosticReports');
/** 落ちた数だけ .ips がそろうのを待つ上限 (ミリ秒)。OS は落ちた後に別のプロセスで書き、起動後の最初の1件は1分を超えることがある */
const REPORT_TIMEOUT = 180_000;

/** Mawok の .ips の、REPORTS_DIR からの相対パス。書き終わった記録を OS が下のフォルダー (Retired) へ移すので、下も探す */
async function crashReports() {
	const files = await fs.readdir(REPORTS_DIR, { recursive: true }).catch((error) => {
		if (error.code === 'ENOENT') return [];
		throw error;
	});
	return files.filter((file) => {
		const name = path.basename(file);
		return name.startsWith(`${PROCESS_NAME}-`) && name.endsWith('.ips');
	});
}

/** カーネルが落ちたことをログに残してから、読めるようになるまでの待ち (ミリ秒) */
const LOG_DELAY = 3000;

/**
 * `since` (Date) から後に落ちた Mawok の数。落ちた時点でカーネルがログに残す行を、プロセスごとに1回と数える。
 * .ips を書くプロセスの有無では、macOS の版によって常駐しているので見分けられない
 */
export async function countCrashes(since) {
	await sleep(LOG_DELAY);
	const { stdout } = await execFileAsync(
		'/usr/bin/log',
		[
			...[
				'show',
				'--start',
				`@${Math.floor(since.getTime() / 1000)}`,
				'--style',
				'compact',
				'--predicate'
			],
			`process == "kernel" AND eventMessage BEGINSWITH "${PROCESS_NAME}[" AND eventMessage CONTAINS "Corpse allowed"`
		],
		{ timeout: 60_000 }
	);
	return new Set(
		[...stdout.matchAll(new RegExp(`\\b${PROCESS_NAME}\\[(\\d+)\\]`, 'g'))].map((match) => match[1])
	).size;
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
 * クラッシュの記録を見張る。すべて回した後に `collect` を呼ぶと、増えた .ips があるか `failed` なら `dir` に集め、
 * 増えた .ips の名前 (`reports`) と、落ちたか (`crashed`。調べられないときも true) を返す。
 * 最後に1回だけ集めてよいのは、確認で起動したアプリは古いログを消さないため (crates/app/src/view_log.rs の KEEP_LOGS)
 *
 * @param {{ dir: string, logs: string[] }} options `dir` は集める先、`logs` はアプリのログ
 */
export function watchCrashes({ dir, logs }) {
	const since = new Date();
	const before = crashReports().then(
		(files) => new Set(files.map((file) => path.basename(file))),
		(error) => {
			console.error(`[macos-check] クラッシュの記録の一覧を読めませんでした: ${error.message}`);
			return null;
		}
	);
	return {
		async collect({ failed }) {
			const reports = [];
			/** 落ちた回数。null は調べられない */
			let crashed = null;
			const result = () => ({ reports, crashed: crashed !== 0 || reports.length > 0 });
			try {
				const known = await before;
				crashed = await countCrashes(since).catch((error) => {
					console.error(
						`[macos-check] 落ちた回数をカーネルのログから読めないので、クラッシュの記録を上限まで待ちます: ${error.message}`
					);
					return null;
				});
				if (crashed !== 0) {
					console.log('[macos-check] クラッシュの記録が書かれるのを待っています (最長3分)');
				}
				// 始める前の一覧が無ければ、増えた分を見分けられないので、アプリのログだけを集める
				if (known !== null) {
					await waitFor(
						async () => {
							for (const file of await crashReports()) {
								const name = path.basename(file);
								if (known.has(name) || reports.includes(name)) continue;
								await fs.mkdir(dir, { recursive: true });
								try {
									await fs.copyFile(path.join(REPORTS_DIR, file), path.join(dir, name));
								} catch (error) {
									// 写す前に OS が移したものは、次の回に移った先から写す
									if (error.code === 'ENOENT') continue;
									throw error;
								}
								reports.push(name);
							}
							return reports.length;
						},
						(count) => crashed !== null && count >= crashed,
						{
							timeout: REPORT_TIMEOUT,
							interval: 1000,
							onTimeout: (count) => {
								if (crashed === null) return;
								console.error(
									`[macos-check] カーネルのログでは Mawok が ${crashed} 回落ちましたが、クラッシュの記録は ${count} 件しかありません`
								);
							}
						}
					);
				}
				if (reports.length === 0 && crashed === 0 && !failed) return result();
				await fs.mkdir(dir, { recursive: true });
				await copyLogs(logs, path.join(dir, 'logs'));
			} catch (error) {
				console.error(`[macos-check] クラッシュの記録を集められませんでした: ${error.message}`);
			}
			return result();
		}
	};
}
