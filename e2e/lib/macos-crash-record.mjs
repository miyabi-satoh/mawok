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
		const { stdout } = await execFileAsync(
			'atos',
			['-o', binary, '-arch', arch, '-l', base, '-i', '-d', '--', ...calls],
			{ maxBuffer: 64 * 1024 * 1024 }
		);
		const names = stdout.split('\n--\n');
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
		try {
			const frames = await resolveFrames(text);
			if (frames !== '') await fs.writeFile(path.join(to, 'frames.txt'), frames);
		} catch (error) {
			console.error(`[macos-check] スタックの行を引けませんでした: ${error.message}`);
		}
	}
}

/**
 * クラッシュの記録を見張る。テストファイルが1つ終わるたびに `afterFile` を呼び、最後に `finish` で、増えた .ips の名前を受け取る。
 * ファイルごとに集めるのは、どのテストの間に落ちたかが分かるようにするため (.ips が遅れて書かれると、次のファイルの分に入る)
 *
 * @param {{ dir: string, logs: string[] }} options `dir` は集める先、`logs` はアプリのログ
 */
export function watchCrashes({ dir, logs }) {
	const before = crashReports().catch(() => []);
	const found = new Set();

	async function collect(name, always) {
		try {
			const known = new Set(await before);
			const reports = (await crashReports()).filter(
				(report) => !known.has(report) && !found.has(report)
			);
			if (reports.length === 0 && !always) return;
			await fs.mkdir(dir, { recursive: true });
			for (const report of reports) {
				await fs.copyFile(path.join(REPORTS_DIR, report), path.join(dir, report));
				found.add(report);
			}
			await copyLogs(logs, path.join(dir, `logs ${name}`));
		} catch (error) {
			console.error(`[macos-check] クラッシュの記録を集められませんでした: ${error.message}`);
		}
	}

	return {
		async afterFile(file, code) {
			await collect(path.basename(file, '.test.mjs'), code !== 0);
		},
		async finish() {
			// 落ちたときに、.ips がまだ書かれていないことがある
			await sleep(REPORT_DELAY);
			await collect('end', false);
			return [...found];
		}
	};
}
