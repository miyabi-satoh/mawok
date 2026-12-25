// Windows の確認を、VM の中で流す (e2e/windows/vm-guest.ps1 が呼ぶ。e2e/README.md「Windows の確認」)。
// 引数はテストファイルの名前 (省くと全部)。テストファイルは1つずつ順に流す (どれも同じ Mawok とデスクトップを使う)。
// 結果は標準出力と、OUT_DIR (MAWOK_CHECK_OUT) の results.txt に書く

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { OUT_DIR } from '../lib/windows-failure.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
// 順番に意味がある: 入れたての状態 (entry) から始め、アンインストール (uninstall) で終える
const ORDER = [
	'entry',
	'draft',
	'hotkey',
	'ime',
	'font-size',
	'window',
	'title-bar',
	'transparent',
	'settings',
	'config',
	'tray',
	'file-dialog',
	'session-end',
	'uninstall'
];
const available = fs
	.readdirSync(here)
	.filter((name) => name.endsWith('.test.mjs'))
	.map((name) => name.replace(/\.test\.mjs$/, ''));
const requested = process.argv.slice(2);
const names = (requested.length > 0 ? requested : available).sort(
	(a, b) => (ORDER.indexOf(a) + 1 || 99) - (ORDER.indexOf(b) + 1 || 99)
);
for (const name of names) {
	if (!available.includes(name)) throw new Error(`テストファイルがありません: ${name}`);
}

fs.mkdirSync(OUT_DIR, { recursive: true });
const report = path.join(OUT_DIR, 'results.txt');
fs.writeFileSync(report, '');
let failed = false;
for (const name of names) {
	console.log(`=== ${name}`);
	const result = spawnSync(
		process.execPath,
		[
			'--import',
			'./lib/windows-failure-capture.mjs',
			'--test',
			'--test-concurrency=1',
			'--test-reporter=spec',
			'--test-reporter-destination=stdout',
			path.join(here, `${name}.test.mjs`)
		],
		{ cwd: path.dirname(here), encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }
	);
	const text = `=== ${name} (exit ${result.status})\n${result.stdout}${result.stderr}\n`;
	process.stdout.write(text);
	fs.appendFileSync(report, text);
	if (result.status !== 0) failed = true;
}
process.exit(failed ? 1 : 0);
