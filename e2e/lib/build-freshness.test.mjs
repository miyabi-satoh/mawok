// ビルドを飛ばす確認が、古いビルドで止まる決まり (build-freshness.mjs)。`just test` が流す
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { isAppSource, staleBuildMessage } from './build-freshness.mjs';

// 手元の git の環境に左右されず、呼び出し元のリポジトリにも触れないようにする
for (const name of Object.keys(process.env)) if (name.startsWith('GIT_')) delete process.env[name];
process.env.GIT_CONFIG_GLOBAL = '/dev/null'; // Windows でも git がこの名前を読み替える
process.env.GIT_CONFIG_NOSYSTEM = '1';

const BUILT_AT = new Date('2026-01-01T00:00:00Z');
const AFTER = new Date('2026-01-01T00:01:00Z');
const BEFORE = new Date('2025-12-31T00:00:00Z');

/** `files` ([リポジトリからのパス, 更新時刻]) と、BUILT_AT にできたビルドのあるリポジトリを作り、判定の文を返す */
async function messageFor(t, files, { built = true, tracked = false } = {}) {
	const root = await fs.mkdtemp(path.join(os.tmpdir(), 'build-freshness-'));
	t.after(() => fs.rm(root, { recursive: true, force: true, maxRetries: 5 }));
	execFileSync('git', ['init', '--quiet'], { cwd: root });
	const write = async (file, time) => {
		await fs.mkdir(path.dirname(path.join(root, file)), { recursive: true });
		await fs.writeFile(path.join(root, file), '');
		await fs.utimes(path.join(root, file), time, time);
	};
	await write('.gitignore', BEFORE);
	await fs.writeFile(path.join(root, '.gitignore'), 'target/\n');
	const binary = path.join(root, 'target/mawok');
	if (built) await write('target/mawok', BUILT_AT);
	for (const [file, time] of files) await write(file, time);
	if (tracked) execFileSync('git', ['add', '--all'], { cwd: root });
	return staleBuildMessage(root, {
		binary,
		shownAs: 'Mawok',
		hint: '作り直してください',
		isSource: isAppSource
	});
}

test('ビルドの後にアプリのソースが変わっていれば、そのファイルを知らせる', async (t) => {
	for (const file of [
		'crates/app/src/lib.rs',
		'vendor/a/src/lib.rs',
		'docs/manual/ja.md',
		'Cargo.lock'
	])
		for (const tracked of [true, false]) {
			const message = await messageFor(t, [[file, AFTER]], { tracked });
			assert.ok(message?.includes(file), `${file} (追跡: ${tracked}): ${message}`);
		}
});

test('ビルドに入らないファイルと、ビルドの前の変更では止めない', async (t) => {
	const message = await messageFor(t, [
		['crates/app/src/lib.rs', BEFORE],
		['e2e/lib/wait.mjs', AFTER],
		['docs/config.md', AFTER],
		['vendor/a/README.md', AFTER],
		['justfile', AFTER],
		// .gitignore で無視するもの
		['crates/app/target/out', AFTER]
	]);
	assert.equal(message, null);
});

test('ビルドが無ければ、無いことを知らせる', async (t) => {
	assert.match(await messageFor(t, [], { built: false }), /^Mawok がありません/);
});
