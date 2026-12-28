// 落ちたテストファイルを実行し直す決まり (runner.mjs の runWithRetries)。`just test` が流す
import assert from 'node:assert/strict';
import test from 'node:test';
import { runWithRetries } from './runner.mjs';

/** 順に `codes` を返す `runFile`。呼ばれた回を `calls` に残す */
function runner(codes) {
	const calls = [];
	return {
		calls,
		runFile: async (file, attempt) => {
			calls.push(`${file} ${attempt}`);
			return codes.shift() ?? 0;
		}
	};
}

test.beforeEach((t) => t.mock.method(console, 'error', () => {}));

test('落ちたファイルを実行し直して通ったら、flaky に入れる', async () => {
	const { calls, runFile } = runner([1, 0, 0]);
	const result = await runWithRetries(['a', 'b'], runFile);
	assert.deepEqual(result, { failed: [], flaky: ['a'], crashed: false });
	assert.deepEqual(calls, ['a 1', 'a 2', 'b 1']);
});

test('Mawok が落ちた回のファイルは実行し直さず、続くファイルへ進む', async () => {
	const { calls, runFile } = runner([1, 1, 0]);
	// a の回・b の1回目・全体
	const counts = [1, 0, 1];
	const countCrashes = async () => counts.shift();
	const result = await runWithRetries(['a', 'b'], runFile, { countCrashes });
	assert.deepEqual(result, { failed: ['a'], flaky: ['b'], crashed: true });
	assert.deepEqual(calls, ['a 1', 'b 1', 'b 2']);
});

test('落ちたかを調べられない回は、落ちたとみて実行し直さない', async () => {
	const { calls, runFile } = runner([1]);
	const countCrashes = async () => {
		throw new Error('読めない');
	};
	const result = await runWithRetries(['a'], runFile, { countCrashes });
	assert.deepEqual(result, { failed: ['a'], flaky: [], crashed: true });
	assert.deepEqual(calls, ['a 1']);
});

test('テストが通っていても、途中で Mawok が落ちていれば crashed にする', async () => {
	const { runFile } = runner([0]);
	const result = await runWithRetries(['a'], runFile, { countCrashes: async () => 1 });
	assert.deepEqual(result, { failed: [], flaky: [], crashed: true });
});

test('実行し直しても落ちたファイルが3個になったら、続くファイルは実行し直さない', async () => {
	const { calls, runFile } = runner(Array(10).fill(1));
	const result = await runWithRetries(['a', 'b', 'c', 'd'], runFile);
	assert.deepEqual(result.failed, ['a', 'b', 'c', 'd']);
	assert.equal(calls.length, 10);
});
