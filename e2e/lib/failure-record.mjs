// 落ちた時点の記録 (画面と窓の一覧) を置く手順のうち、OS に依らない所。撮り方と読み方は各 OS の captureFailure が持つ。
// 記録に失敗しても、テストの失敗の上にフックのエラーを重ねないよう、どれも投げずにログに出す

import fs from 'node:fs/promises';
import path from 'node:path';

/** テストファイルの何回目の実行かを、入口 (runner.mjs の `runWithRetries`) が渡す環境変数 */
export const ATTEMPT_ENV = 'MAWOK_E2E_ATTEMPT';

/** `os` (`macos`・`linux`) の確認の、記録の置き場 (`dir`) と、テストファイルの `node` に渡して記録のフックを掛ける引数 (`args`) */
export function failureCapture(os) {
	return {
		dir: path.resolve(import.meta.dirname, '..', 'screenshots', `${os}-failures`),
		args: ['--import', `./lib/${os}-failure-capture.mjs`]
	};
}

/** 記録に書く、エラーの文 */
export const errorText = (error) => (error instanceof Error ? error.stack : String(error));

/**
 * `dir` を作り、落ちたテスト `name` の記録のパスの元 (拡張子の前まで) を返す。作れなければログに出して null。
 * `tag` はログの頭の印 (`macos-check`・`linux-check`・`windows-check`)
 */
export async function failureBase(dir, name, tag) {
	try {
		await fs.mkdir(dir, { recursive: true });
	} catch (error) {
		console.error(`[${tag}] 記録の置き場を作れませんでした: ${error.message}`);
		return null;
	}
	const stamp = new Date().toISOString().replace(/[:.]/g, '-');
	const attempt = process.env[ATTEMPT_ENV] ? `${process.env[ATTEMPT_ENV]}回目 ` : '';
	return path.join(dir, `${stamp} ${attempt}${name.replace(/[/\\:*?"<>|]/g, '_').slice(0, 80)}`);
}

/** 窓の一覧などの様子を `<base>.json` に書き、書いた先を返す */
async function writeFailureState(base, state) {
	await fs.writeFile(`${base}.json`, `${JSON.stringify(state, null, '\t')}\n`);
	return `${base}.json`;
}

/**
 * 画面を `<base>.png` に撮り (`screenshot`)、様子 (`state`) を `<base>.json` に書いて、置けた先を返す。
 * `extras` は、ほかに `<base><suffix>` に書くもの (`label` はログに出す名前)。どれかに失敗しても、ほかは残す
 *
 * @param {{ dir: string, name: string, tag: string, screenshot: (file: string) => Promise<unknown>, state: () => Promise<unknown>, extras?: { suffix: string, label: string, write: (file: string) => Promise<unknown> }[] }} options
 */
export async function recordFailure({ dir, name, tag, screenshot, state, extras = [] }) {
	const base = await failureBase(dir, name, tag);
	if (base === null) return [];
	const saved = [];
	try {
		await screenshot(`${base}.png`);
		saved.push(`${base}.png`);
	} catch (error) {
		console.error(`[${tag}] 画面を撮れませんでした: ${error.message}`);
	}
	try {
		saved.push(await writeFailureState(base, await state()));
	} catch (error) {
		console.error(`[${tag}] 窓の一覧を読めませんでした: ${error.message}`);
	}
	for (const { suffix, label, write } of extras) {
		try {
			await write(`${base}${suffix}`);
			saved.push(`${base}${suffix}`);
		} catch (error) {
			console.error(`[${tag}] ${label}を残せませんでした: ${error.message}`);
		}
	}
	return saved;
}

/**
 * `capture(name, options)` で様子を残す関数から、エラーごとに1回だけ残す `recordError` と、片付けの前に残す `recordBeforeCleanup` を作る
 *
 * @template {object} O
 * @param {(name: string, options: O & { error: unknown }) => Promise<string[]>} capture
 */
export function createFailureRecorder(capture) {
	/** 記録を残したエラーと、置いた先 */
	const recorded = new WeakMap();

	/**
	 * `error` で落ちた時点の様子を残し、置いた先を返す。同じエラーを片付けの前に残していれば、
	 * 片付けた後の様子で撮り直さず、前に置いた先を返す
	 *
	 * @param {unknown} error
	 * @param {string} name
	 * @param {O} [options]
	 */
	async function recordError(error, name, options) {
		const saved = recorded.get(error) ?? (await capture(name, { ...options, error }));
		if (error instanceof Error) recorded.set(error, saved);
		return saved;
	}

	/**
	 * `run` を動かし、落ちたら、呼んだ側の catch や finally が片付ける前に様子を残す。落ちたときに開いたものを閉じる・設定を戻す所は、
	 * これで包んだ外で片付ける
	 *
	 * @template T
	 * @param {string} name
	 * @param {() => Promise<T>} run
	 * @param {O} [options]
	 */
	async function recordBeforeCleanup(name, run, options) {
		try {
			return await run();
		} catch (error) {
			await recordError(error, name, options);
			throw error;
		}
	}

	return { recordError, recordBeforeCleanup };
}
