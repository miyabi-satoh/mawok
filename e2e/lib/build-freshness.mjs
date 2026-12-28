import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

/**
 * ビルドの新しさの判定で見ないファイル。ビルドに入らないもの (変えても作り直さずに回せる。Markdown のうち docs/manual だけは、
 * 使い方の窓に入る) と、ほかのソースから書き出すもの
 */
function notBuilt(file) {
	if (/^(e2e|\.github|\.claude)\//.test(file)) return true;
	if (file === 'justfile' || file === 'lefthook.yml') return true;
	return file.endsWith('.md') && !file.startsWith('docs/manual/');
}

/** どの OS のビルドにも入るもの。配る形に固めるときに足すものは、呼ぶ側が OS ごとに足す */
export function isAppSource(file) {
	return (
		/^(crates|vendor|docs\/manual|\.cargo)\//.test(file) ||
		[
			'Cargo.toml',
			'Cargo.lock',
			'scripts/generate-rust-licenses.mjs',
			'scripts/license-display.mjs'
		].includes(file)
	);
}

/**
 * ビルドの後に変わった、ビルドに入るファイルのうち最も新しいものを返す (無ければ null)。コミットの時刻でなく
 * ファイルの更新時刻で見るのは、checkout や pull で入った変更は、コミットの時刻がビルドより前でも、ファイルの更新時刻が
 * 入れた時になるため
 */
async function changedSinceBuild(repoRoot, builtAt, isSource) {
	const { stdout } = await execFileAsync(
		'git',
		['ls-files', '-z', '--cached', '--others', '--exclude-standard'],
		{ cwd: repoRoot, maxBuffer: 16 * 1024 * 1024 }
	);
	let newest = null;
	for (const file of stdout.split('\0')) {
		if (!file || notBuilt(file) || !isSource(file)) continue;
		const stat = await fs.stat(path.join(repoRoot, file)).catch(() => null);
		if (stat && stat.mtimeMs > builtAt && (!newest || stat.mtimeMs > newest.mtimeMs)) {
			newest = { file, mtimeMs: stat.mtimeMs };
		}
	}
	return newest;
}

/**
 * `binary` のビルドが無いか、そのビルドの後にアプリのソースが変わっていれば、そのことを伝える文を返す。どちらでもなければ null。
 * 古い版で回さないよう、回す前に見る。`shownAs` は無いときの文で示す名前、`hint` は
 * 添える直し方。`isSource` が true を返すファイルだけを見る
 */
export async function staleBuildMessage(repoRoot, { binary, shownAs, hint, isSource }) {
	const built = await fs.stat(binary).catch(() => null);
	if (!built) return `${shownAs} がありません。${hint}`;
	const changed = await changedSinceBuild(repoRoot, built.mtimeMs, isSource);
	if (!changed) return null;
	return `ビルド (${built.mtime.toLocaleString()}) の後に ${changed.file} (${new Date(changed.mtimeMs).toLocaleString()}) が変わっています。古い版で回さないよう止めます。${hint}`;
}
