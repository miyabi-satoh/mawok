// 日本語入力の確認で、OS によらずに見ること (Windows・Linux で共通)。
import assert from 'node:assert/strict';

/** 変換して Enter で確定した後にコピーした文字が、確定した変換の結果で、確定の Enter が改行になっていないことを見る */
export function assertCommitted(copied) {
	assert.ok(
		!/^[a-z]*$/i.test(copied) && copied.length > 0,
		`確定した文字: ${JSON.stringify(copied)}`
	);
	assert.ok(!copied.includes('\n'), `Enter で改行が入らない: ${JSON.stringify(copied)}`);
}
