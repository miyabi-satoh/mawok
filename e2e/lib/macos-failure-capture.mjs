// macos-run.mjs が各テストファイルの前に `--import` で読み込む。テストが落ちたら、ファイルの後始末 (test.after) で
// Mawok やほかのアプリを閉じる前に、その時点の様子を残す (テストファイルごとに書かずに済むよう、ここで全体に掛ける)。
// 本体の中の finally や catch で閉じるものは、閉じる側が先に recordBeforeCleanup で残す
import test, { afterEach } from 'node:test';
import { recordError } from './macos.mjs';

async function record(error, name) {
	const saved = await recordError(error, name);
	if (saved.length > 0) {
		console.error(`[macos-check] 「${name}」が落ちた時点の記録: ${saved.join(', ')}`);
	}
}

afterEach(async (t) => {
	// node:test は、投げられたエラーを包んで渡す
	if (t.error) await record(t.error.cause ?? t.error, t.fullName);
});

// ADR: test.before と test.after を差し替える。before が落ちると、node:test は afterEach を呼ばずに after へ進むので、
// 上のフックでは、開いたアプリを閉じる前の様子を残せない (Node 26 で確認)
for (const hook of ['before', 'after']) {
	const original = test[hook];
	test[hook] = (run, options) =>
		original(async (context) => {
			try {
				await run(context);
			} catch (error) {
				await record(error, `${context?.fullName ?? ''} (${hook})`);
				throw error;
			}
		}, options);
}
