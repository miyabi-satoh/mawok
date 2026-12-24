import fs from 'node:fs';
import fsp from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { waitFor } from './wait.mjs';

// OS によらないファイルの読み書き (3つの OS の確認で共通)。

const E2E_DIR = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/**
 * 中断に備えた控えの記録の置き場所。テストのプロセスの外 (e2e/ 直下。e2e/.gitignore 済み) に置き、
 * Ctrl+C などで後始末が走らなくても、次の回が読んで戻せるようにする
 */
export function recordPath(name) {
	return path.join(E2E_DIR, name);
}

/** 書きかけで止まっても壊れた記録が残らないよう、一時ファイルに書いてから置き換える */
export async function writeJsonAtomic(file, value) {
	const temporary = `${file}.tmp`;
	await fsp.writeFile(temporary, JSON.stringify(value), 'utf8');
	await fsp.rename(temporary, file);
}

/** ファイルの中身。無ければ null で、ほかの失敗は投げる */
export async function readTextIfExists(file) {
	try {
		return await fsp.readFile(file, 'utf8');
	} catch (error) {
		if (error.code === 'ENOENT') return null;
		throw error;
	}
}

/** ファイルの中身が `text` になるまで待つ。無い間・読めない間も待つ */
export function waitFileText(file, text, label) {
	return waitFor(
		() => fsp.readFile(file, 'utf8').catch(() => null),
		(value) => value === text,
		{ label }
	);
}

export async function fileExists(file) {
	return fsp.access(file).then(
		() => true,
		() => false
	);
}

/** 回って名前が変わったログ (`Mawok_<日時>.log`)。日時は年から秒までの固定の桁なので、名前の順が古い順になる */
function listRotatedLogs(file) {
	const prefix = `${path.basename(file, '.log')}_`;
	try {
		return fs
			.readdirSync(path.dirname(file))
			.filter((name) => name.startsWith(prefix) && name.endsWith('.log'))
			.sort();
	} catch (error) {
		if (error.code === 'ENOENT') return [];
		throw error;
	}
}

/** 終了まで書き切ったことを示す、アプリの終了の処理 (crates/app/src/lib.rs の on_app_quit) で書くログの行 (「exit requested」は、トレイの「終了」のときだけ出る) */
export const EXIT_LOG_LINE = /\[INFO\] exit$/m;

/** ログの今の位置。起動する前に取っておき、`readLogSince` で起動した後の分だけを読む */
export function markLog(file) {
	return {
		size: fs.existsSync(file) ? fs.statSync(file).size : 0,
		newestRotated: listRotatedLogs(file).at(-1) ?? ''
	};
}

/**
 * ログのうち、`markLog` で取った位置から後 (起動した後に書かれた分)。ログは 1 MB で回る (crates/app/src/logging.rs) ので、
 * 起動した後に回っていれば、回って名前が変わった分の続きも含める。大きさはバイト数なので、バイト列のまま切る
 */
export function readLogSince(file, mark) {
	const current = fs.existsSync(file) ? fs.readFileSync(file) : Buffer.alloc(0);
	const rotated = listRotatedLogs(file).filter((name) => name > mark.newestRotated);
	if (rotated.length === 0 && current.length >= mark.size) {
		return current.subarray(mark.size).toString('utf8');
	}
	const dir = path.dirname(file);
	const parts = rotated.map((name, index) =>
		fs.readFileSync(path.join(dir, name)).subarray(index === 0 ? mark.size : 0)
	);
	return Buffer.concat([...parts, current]).toString('utf8');
}
