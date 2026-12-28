import { spawn } from 'node:child_process';
import { globSync } from 'node:fs';
import { ATTEMPT_ENV } from './failure-record.mjs';

// 入口 (macos-run.mjs・linux-run.mjs) で共通の、引数の読み方と子プロセスの動かし方。OS によらない

/**
 * 引数を、フラグとテストファイルに分ける。`flags` に無いフラグは落とす。`--nobuild` のような打ち間違いを
 * テストファイルの名前として黙って受け取ると、飛ばしたつもりでビルドが走り、しかも `macos/--nobuild.test.mjs` を探して落ちる
 *
 * @param {string[]} argv
 * @param {string[]} flags 使えるフラグ (`--no-build` など)
 * @returns {{ flags: Set<string>, tests: string[] }}
 */
export function parseArgs(argv, flags) {
	const given = new Set();
	const tests = [];
	for (const arg of argv) {
		if (flags.includes(arg)) given.add(arg);
		else if (arg.startsWith('-')) {
			throw new Error(`知らない引数です: ${arg} (使えるフラグは ${flags.join('・')})`);
		} else tests.push(arg);
	}
	return { flags: given, tests };
}

/**
 * 選んだテストを、回すファイルの並びにする。`draft` のように名前だけなら `<dir>/<名前>.test.mjs`、
 * パスやグロブならそのまま (グロブは `cwd` から展開する)。省略すると `dir` の下を全部回す。並びはファイル名順
 */
export function testFiles(dir, tests, cwd) {
	const patterns = tests.length === 0 ? [`${dir}/*.test.mjs`] : tests;
	const files = patterns.flatMap((arg) => {
		const pattern = /[\\/*?[\]{}]|\.mjs$/.test(arg) ? arg : `${dir}/${arg}.test.mjs`;
		return /[*?[\]{}]/.test(pattern) ? globSync(pattern, { cwd }) : [pattern];
	});
	// 前のファイルの後始末に頼るテストがあるので、選び方によらずファイル名順に回す
	return [...new Set(files)].sort();
}

/** `run` で動かしている子プロセス */
const running = new Set();

/** `run` で動かしている子プロセスを、後始末をさせずに止める。後始末も戻らないと分かっているときに使う */
export function killRunning() {
	for (const child of running) child.kill('SIGKILL');
}

/**
 * 標準入出力をそのまま流して子プロセスを動かし、終了コードを返す (シグナルで終わったら 1)。`env` は今の環境変数に足す分。
 * `input` は標準入力に流すストリームで、無ければ標準入力は `stdin` (既定はそのまま流す)
 */
export function run(command, args, cwd, env = {}, { input, stdin = 'inherit' } = {}) {
	return new Promise((resolve, reject) => {
		const child = spawn(command, args, {
			cwd,
			stdio: [input ? 'pipe' : stdin, 'inherit', 'inherit'],
			env: { ...process.env, ...env }
		});
		running.add(child);
		child.once('error', (error) => {
			running.delete(child);
			reject(error);
		});
		child.once('exit', (code) => {
			running.delete(child);
			resolve(code ?? 1);
		});
		if (input) input.pipe(child.stdin);
	});
}

/** `run` で pnpm を動かす。Node は .cmd を直には起動できないので、Windows では cmd.exe 経由で呼ぶ */
export function runPnpm(args, cwd, env = {}, options = {}) {
	return process.platform === 'win32'
		? run('cmd.exe', ['/c', 'pnpm', ...args], cwd, env, options)
		: run('pnpm', args, cwd, env, options);
}

let interrupted = false;

/** 落ちたテストファイルを実行し直す回数 */
const RETRIES = 2;
/**
 * 実行し直しても落ちたファイルがこの数になったら、続くファイルは実行し直さない。広く壊れているときに、残りをすべて3回ずつ回すと、
 * VM の見込みの時間を超えて打ち切られ、結果と記録が残らない
 */
const MAX_RETRIED_FAILURES = 3;

/**
 * `files` を1つずつ順に `runFile(file, attempt)` で回す (`attempt` は 1 から。終了コードを返す)。落ちたら、続くファイルへ進む前に2回まで
 * 実行し直す。`canRetry(file)` が false のものと、最後まで落ちたファイルが `MAX_RETRIED_FAILURES` 個になった後は、実行し直さない。中断されたら、そこでやめる。
 * `countCrashes(since)` は、その時刻から後に Mawok が落ちた回数を返す。落ちた回は、実行し直して通ると不具合が隠れるので、実行し直さない。
 * 通ったファイルの間に落ちていることもあるので、最後に全体でも数えて `crashed` に入れる。調べられないときは、落ちたとみる。
 * `failed` は最後まで落ちたもの、`flaky` は実行し直して通ったもの
 *
 * @param {string[]} files
 * @param {(file: string, attempt: number) => number | Promise<number>} runFile
 * @param {{ canRetry?: (file: string) => boolean, countCrashes?: (since: Date) => Promise<number> }} [options]
 * @returns {Promise<{ failed: string[], flaky: string[], crashed: boolean }>}
 */
export async function runWithRetries(
	files,
	runFile,
	{ canRetry = () => true, countCrashes = async () => 0 } = {}
) {
	const crashedSince = async (since) => {
		try {
			return (await countCrashes(since)) > 0;
		} catch (error) {
			console.error(`[e2e] Mawok が落ちたかを調べられません: ${error.message}`);
			return true;
		}
	};
	const startedAt = new Date();
	const failed = [];
	const flaky = [];
	for (const file of files) {
		const attempts = canRetry(file) && failed.length < MAX_RETRIED_FAILURES ? 1 + RETRIES : 1;
		for (let attempt = 1; attempt <= attempts; attempt++) {
			const since = new Date();
			const code = await runFile(file, attempt);
			if (interrupted) return { failed, flaky, crashed: false };
			if (code === 0) {
				if (attempt > 1) flaky.push(file);
				break;
			}
			if (attempt === attempts) {
				failed.push(file);
				break;
			}
			const crashed = await crashedSince(since);
			// 調べている間に中断されることもある
			if (interrupted) return { failed, flaky, crashed: false };
			if (crashed) {
				console.error(`[e2e] 途中で Mawok が落ちたので、${file} は実行し直しません`);
				failed.push(file);
				break;
			}
			console.error(`[e2e] ${file} が落ちました。実行し直します (${attempt}/${attempts - 1})`);
		}
	}
	return { failed, flaky, crashed: await crashedSince(startedAt) };
}

/** 途中で Mawok が落ちたときに、最後に出す文 */
export const CRASHED_MESSAGE =
	'[e2e] 途中で Mawok が落ちたか、落ちたかを調べられなかったので、テストが通っていても失敗にします';

/** 実行し直して通ったテストファイルの警告の行。通っても直さなくてよいわけではないので、出力の最後に出す */
export function flakyWarnings(flaky) {
	return flaky.map((file) => `⚠ Flaky test: ${file}`);
}

/**
 * テストファイルを1つずつ順に `node` で直接回し、終了コードを返す (どれかが実行し直しても落ちたら 1)。
 * `node --test` を通さないのは、Ctrl+C を受けた `node --test` がテストのプロセスをすぐ強制終了し、
 * テスト側の書き戻しが途中で打ち切られるため (Node 24 で確認)。
 * 中断されたら、残りのファイルは回さない。`nodeArgs` は各ファイルの `node` に先に渡す引数 (`--import` など)。
 * `onFailure(file, attempt)` は、ファイルが落ちるたびに、実行し直す前に呼ぶ (次の回が消す記録を写すなど)。`countCrashes` は `runWithRetries` に渡す
 */
export async function runTests(
	files,
	cwd,
	nodeArgs = [],
	{ onFailure = () => {}, countCrashes } = {}
) {
	if (files.length === 0) {
		console.error('[e2e] 選んだテストに当たるファイルがありません');
		return 1;
	}
	const { failed, flaky, crashed } = await runWithRetries(
		files,
		async (file, attempt) => {
			const code = await run(process.execPath, [...nodeArgs, file], cwd, {
				[ATTEMPT_ENV]: String(attempt)
			});
			if (code !== 0) await onFailure(file, attempt);
			return code;
		},
		{ countCrashes }
	);
	if (interrupted) console.error('[e2e] 中断したので、残りのテストファイルは回しません');
	else if (failed.length > 0)
		console.error(
			`[e2e] 落ちたテストファイル (${failed.length}/${files.length}): ${failed.join(', ')}`
		);
	else console.log(`[e2e] ${files.length} 個のテストファイルがすべて通りました`);
	if (crashed) console.error(CRASHED_MESSAGE);
	// 入口の後始末の出力に埋もれないよう、最後に出す
	process.once('exit', () => {
		for (const line of flakyWarnings(flaky)) console.error(line);
	});
	return interrupted || failed.length > 0 || crashed ? 1 : 0;
}

/**
 * Ctrl+C やコンソールの窓を閉じたときは、同じコンソールの子プロセス (テスト) にも届き、テスト側が後始末をして終わる。
 * 入口は先に終わらず、子プロセスを待ってから自分の後始末をする。テスト側の後始末が固まったときに抜けられるよう、
 * 2回目の Ctrl+C では待たずに終わる
 */
export function waitForChildOnInterrupt() {
	process.on('SIGINT', () => {
		if (interrupted) process.exit(130);
		interrupted = true;
	});
	process.on('SIGHUP', () => {
		interrupted = true;
	});
}

/** `action` を動かして結果を返す。投げたら、エラーの文に `[<tag>]` を付けて出し、終了コード `code` で終わる */
export async function exitOnError(tag, code, action) {
	try {
		return await action();
	} catch (error) {
		console.error(`[${tag}] ${error.message}`);
		process.exit(code);
	}
}
