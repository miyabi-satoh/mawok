// Rust の依存のライセンス表示 (static/third-party-licenses/rust.json) を作る入力と、その結果から取る印。
// 入力も結果も変わっていなければ、作り直しても同じものになるので、`just licenses` は作り直しを飛ばす
// (cargo-about での作り直しは1分ほどかかり、画面のビルドのたびに流すと待ちが長くなるため)。
// 結果も印もリポジトリに入れず、手元にだけ置く。

import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

export const OUTPUT = 'static/third-party-licenses/rust.json';
// target/ は cargo が使う置き場で、もともと git の外。cargo clean で消えれば、次は作り直す
export const STAMP = 'src-tauri/target/rust-licenses.stamp';
export const TEXTS_DIR = 'src-tauri/license-texts';

/** 結果を左右するファイル。依存とその版、数え方と差し替えの設定、整える手順 */
const INPUTS = [
	'Cargo.toml',
	'Cargo.lock',
	'src-tauri/Cargo.toml',
	'crates/core/Cargo.toml',
	'src-tauri/about.toml',
	'scripts/generate-rust-licenses.mjs',
	'scripts/license-display.mjs',
	'scripts/rust-licenses-stamp.mjs'
];

/** 今の入力と結果から取った印。結果がまだ無ければ `null` */
export function computeStamp() {
	const hash = createHash('sha256');
	// cargo-about の版が変わると、同じ依存でも条文の読み取りが変わりうる
	hash.update(cargoAboutVersion());
	hash.update('\0');
	try {
		// 差し替えの本文は .txt だけ。.DS_Store のような手元にだけあるファイルで、印が機ごとに変わらないようにする
		const texts = readdirSync(TEXTS_DIR)
			.filter((name) => name.endsWith('.txt'))
			.sort()
			.map((name) => join(TEXTS_DIR, name));
		for (const file of [...INPUTS, ...texts, OUTPUT]) {
			// checkout の設定で改行が CRLF になっていても、同じ印になるようにする
			hash.update(readFileSync(file, 'utf8').replaceAll('\r\n', '\n'));
			hash.update('\0');
		}
	} catch (err) {
		if (err.code === 'ENOENT') return null;
		throw err;
	}
	return hash.digest('hex');
}

/** 入っている cargo-about の版。入っていなければ、入れ方を添えて止める */
function cargoAboutVersion() {
	try {
		return execFileSync('cargo', ['about', '--version'], { encoding: 'utf8' }).trim();
	} catch (err) {
		throw new Error(
			'cargo-about が要る (画面のビルドが Rust の依存のライセンス表示を作るのに使う。入れ方は DEVELOPMENT.md「セットアップ」)',
			{ cause: err }
		);
	}
}

/** 前に作ったときの印。無ければ `null` */
export function readStamp() {
	try {
		return readFileSync(STAMP, 'utf8').trim();
	} catch (err) {
		if (err.code === 'ENOENT') return null;
		throw err;
	}
}
