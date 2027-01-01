// 待ちの期限の決まり (wait.mjs の waitFor)。`just test` が流す
import assert from 'node:assert/strict';
import { setTimeout as delay } from 'node:timers/promises';
import test from 'node:test';
import { waitFor } from './wait.mjs';

const gone = (pids) => pids.length === 0;

test('期限の前に読み始めた遅い1回が古い値を返しても、期限の後に読み直した値で通る', async () => {
	// 1回目は、読み始めた時点の値 (まだ残っている) を、期限を過ぎてから返す
	let reads = 0;
	const read = async () => {
		reads += 1;
		if (reads > 1) return [];
		await delay(80);
		return [1252];
	};
	assert.deepEqual(await waitFor(read, gone, { timeout: 40, interval: 5 }), []);
	assert.equal(reads, 2);
});

test('期限の後に読み始めても条件を満たさなければ、最後の値と読み取りの回数を添えて落とす', async () => {
	await assert.rejects(
		waitFor(async () => [1252], gone, { timeout: 30, interval: 5, label: '終わる' }),
		/^Error: 終わる がタイムアウトまでに条件を満たしませんでした \(最後の値: \[1252\]。\d+ms で \d+回読み、最も長い1回は \d+ms\)$/
	);
});

test('onTimeout を渡すと、落とさずに最後の値で呼ぶ', async () => {
	const result = await waitFor(async () => [1252], gone, {
		timeout: 10,
		interval: 5,
		onTimeout: (last) => ({ last })
	});
	assert.deepEqual(result, { last: [1252] });
});
