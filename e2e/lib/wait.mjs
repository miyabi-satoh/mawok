import { addSleep } from './timings.mjs';

/** `ms` ミリ秒待つ。状態の変わるのを待つときは、固定の時間でなく waitFor で待つ */
export function sleep(ms) {
	addSleep(ms);
	return new Promise((resolve) => setTimeout(resolve, ms));
}

/**
 * 値が変わるまで待つ (クリップボードや window handle のように非同期に変化する状態を、
 * 固定の sleep 一発で読まずにポーリングする)。タイムアウトしたら最後に読んだ値を含めて失敗させる。
 * `onTimeout` を渡すと、失敗させる代わりに、最後に読んだ値でそれを呼んで結果を返す。
 *
 * 1回読むのに何秒もかかることがある (ホストが混んでいるときの VM など) ので、期限の前に読み始めた値では失敗させず、
 * 期限を過ぎてから読み始めた値で決める。期限の前に変わっていたのに、読み始めたときの古い値が期限の後に届いて落ちるのを防ぐ
 *
 * @param {() => Promise<unknown>} read
 * @param {(value: unknown) => boolean} predicate
 * @param {{ timeout?: number, interval?: number, label?: string, onTimeout?: (last: unknown) => unknown }} [options]
 */
export async function waitFor(
	read,
	predicate,
	{ timeout = 5000, interval = 100, label, onTimeout } = {}
) {
	const started = Date.now();
	let reads = 0;
	let slowest = 0;
	for (;;) {
		const readAt = Date.now();
		const last = await read();
		if (predicate(last)) return last;
		reads += 1;
		slowest = Math.max(slowest, Date.now() - readAt);
		if (readAt - started >= timeout) {
			if (onTimeout) return onTimeout(last);
			const what = label ? `${label} ` : '';
			throw new Error(
				`${what}がタイムアウトまでに条件を満たしませんでした (最後の値: ${JSON.stringify(last)}。${Date.now() - started}ms で ${reads}回読み、最も長い1回は ${slowest}ms)`
			);
		}
		await sleep(interval);
	}
}

/**
 * `read()` が `expected` のまま、`duration` ミリ秒のあいだ変わらないことを確かめる
 * (「押しても何も起きない」を見るときに使う)。変わったら、その場で失敗させる。
 *
 * 1回読むのにも時間がかかる (PowerShell で Win32 を読むなど) ので、期限を過ぎてからもう1回読み、
 * 期限の終わりまでの状態を取りこぼさない
 *
 * @param {() => Promise<unknown>} read
 * @param {unknown} expected
 * @param {{ label: string, duration?: number }} options
 */
export async function expectStays(read, expected, { label, duration = 1000 }) {
	const deadline = Date.now() + duration;
	for (;;) {
		const pastDeadline = Date.now() >= deadline;
		const actual = await read();
		if (actual !== expected) {
			throw new Error(
				`${label}: ${JSON.stringify(expected)} のままのはずが ${JSON.stringify(actual)} になりました`
			);
		}
		if (pastDeadline) return;
		await sleep(100);
	}
}
