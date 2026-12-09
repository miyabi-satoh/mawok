// 確かめの入口 (run.mjs・msix-run.mjs・macos-run.mjs・linux-run.mjs・linux-vm-run.mjs) が、回す前に依存を入れる。
// 依存を読み込む前に動くので、node の組み込みと runner.mjs だけを使う
import fs from 'node:fs/promises';
import path from 'node:path';
import { run } from './runner.mjs';

/** linux-vm-run.mjs が、手元で入れた e2e/node_modules を写した VM の中で回すときに付ける (VM には pnpm が無い) */
export const DEPS_COPIED_ENV = 'MAWOK_E2E_DEPS_COPIED';

/**
 * `dir` の依存を、ロックファイルのとおりに入れる。入れられなければ投げる。
 * 依存を写した VM の中 (DEPS_COPIED_ENV) では入れず、package.json の依存が node_modules に揃っているかだけを見る
 */
export async function installDeps(dir, label = dir) {
	if (process.env[DEPS_COPIED_ENV]) {
		const manifest = JSON.parse(await fs.readFile(path.join(dir, 'package.json'), 'utf8'));
		for (const name of Object.keys({ ...manifest.dependencies, ...manifest.devDependencies })) {
			if (
				!(await fs.stat(path.join(dir, 'node_modules', name, 'package.json')).catch(() => null))
			) {
				throw new Error(`写した ${dir}/node_modules に ${name} がありません`);
			}
		}
		return;
	}
	const args = [
		'install',
		'--frozen-lockfile',
		'--prefer-offline',
		'--config.confirm-modules-purge=false'
	];
	let code;
	try {
		// ADR: node_modules があっても毎回流す。ロックファイルが変わった後の古い依存で回さないため (揃っていれば1秒ほどで終わる)。
		// 標準入力を渡さないのは、入れ直しの確認などで止まらないため
		code =
			process.platform === 'win32'
				? await run('cmd.exe', ['/c', 'pnpm', ...args], dir, {}, { stdin: 'ignore' })
				: await run('pnpm', args, dir, {}, { stdin: 'ignore' });
	} catch (error) {
		if (error.code !== 'ENOENT') throw error;
		throw new Error(
			`pnpm が見つからず、${label} の依存を入れられません。pnpm を PATH に入れてください`,
			{ cause: error }
		);
	}
	if (code !== 0)
		throw new Error(
			`${label} の依存を入れられませんでした (pnpm install が ${code} で終わりました)`
		);
}
