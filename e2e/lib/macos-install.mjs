// `just macos-check` (macos-run.mjs) が、今のビルドを /Applications/Mawok.app に入れ、入っている版が今のツリーのビルドかを確かめる。
// 依存 (smol-toml) を読む macos.mjs は読み込まない (macos.mjs がここの INSTALLED_APP を読む)
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { APP_IDENTIFIER } from './app-conf.mjs';
import { changedSinceBuild } from './build-freshness.mjs';

const execFileAsync = promisify(execFile);
const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const INSTALLED_APP = '/Applications/Mawok.app';
export const BUILT_APP = path.join(repoRoot, 'src-tauri/target/release/bundle/macos/Mawok.app');

/** 前に使えた、ほかの .app を指す環境変数が付いていれば投げる */
export function assertNoTestTargetOverride() {
	for (const name of ['MAWOK_APP', 'MAWOK_REGULAR_APP']) {
		if (process.env[name] !== undefined) {
			throw new Error(`${name} は使いません。Dock とログイン項目からの起動は /Applications に入れた版を開くので、just macos-check は今のビルドを /Applications/Mawok.app に入れて確かめます。${name} を外して回してください`);
		}
	}
}

/** /Applications にある、Mawok.app のほかの同じ識別子のアプリ (TestFlight から入れた「Mawok 2.app」など) */
export async function findOtherCopies() {
	const names = (await fs.readdir('/Applications')).filter((name) => name.endsWith('.app') && name !== 'Mawok.app').sort();
	const matches = [];
	for (const name of names) {
		const app = path.join('/Applications', name);
		try {
			const { stdout } = await execFileAsync('plutil', ['-extract', 'CFBundleIdentifier', 'raw', '-o', '-', path.join(app, 'Contents/Info.plist')]);
			if (stdout.trim() === APP_IDENTIFIER) matches.push(app);
		} catch (error) {
			if (error.code === 'ENOENT') throw error;
		}
	}
	return matches;
}

async function exists(file) {
	try {
		await fs.access(file);
		return true;
	} catch (error) {
		if (error.code === 'ENOENT') return false;
		throw error;
	}
}

/** 入れてある版が、手元のビルドとファイルの中身まで同じか */
async function identical() {
	try {
		await execFileAsync('diff', ['-rq', BUILT_APP, INSTALLED_APP]);
		return true;
	} catch (error) {
		if (error.code === 1) return false;
		throw error;
	}
}

/**
 * 手元のビルドを /Applications/Mawok.app に入れる (同じなら何もしない)。動いている Mawok は止め、入れた後に起動し直す。
 * 前の版は退かしてから消すので、差し替えられないときは前の版のまま止まる
 */
export async function installBuild({ quitMawok, isMawokRunning, launchRegular }) {
	if (!(await exists(BUILT_APP))) throw new Error(`${BUILT_APP} がありません。--no-build を外して just macos-check を回してください`);
	const others = await findOtherCopies();
	if (others.length) throw new Error(`/Applications に同じ識別子のアプリがほかにもあり、Dock やログイン項目からの起動でそちらが開くことがあります。Mawok を終了し、次のアプリをゴミ箱に入れてから回してください: ${others.join('、')}`);
	const installed = await exists(INSTALLED_APP);
	if (installed && await identical()) {
		console.log(`[macos-check] 今のビルドは ${INSTALLED_APP} に入っています`);
		return;
	}
	const wasRunning = await isMawokRunning();
	await quitMawok();
	const old = path.join(repoRoot, 'e2e/.macos-old-app/Mawok.app');
	if (installed) {
		await fs.mkdir(path.dirname(old), { recursive: true });
		await fs.rm(old, { recursive: true, force: true });
		try {
			await fs.rename(INSTALLED_APP, old);
		} catch (error) {
			if (wasRunning) await launchRegular().catch(() => {});
			if (error.code === 'EACCES' || error.code === 'EPERM') throw new Error('/Applications/Mawok.app は管理者の権限で入れた版 (App Store・TestFlight から入れた版など) で、差し替えられません。Finder でゴミ箱に入れる (管理者のパスワードを聞かれます) か、sudo rm -rf /Applications/Mawok.app を流してから、もう一度回してください');
			throw error;
		}
	}
	try {
		await execFileAsync('ditto', [BUILT_APP, INSTALLED_APP]);
	} catch (error) {
		if (installed) {
			await fs.rm(INSTALLED_APP, { recursive: true, force: true });
			await fs.rename(old, INSTALLED_APP);
			if (wasRunning) await launchRegular().catch(() => {});
		}
		throw error;
	}
	if (installed) await fs.rm(old, { recursive: true, force: true }).catch((error) => console.warn(`[macos-check] 古いアプリを削除できませんでした: ${old} (${error.message})`));
	if (wasRunning) await launchRegular();
	console.log('[macos-check] 今のビルドを /Applications/Mawok.app に入れました');
}

/**
 * 入れてある版が手元のビルドと同じで、そのビルドの後にアプリのソースが変わっていないことを確かめる (違えば投げる)。
 * TestFlight の版や前のビルドが入っていれば、中身の比べで止まる。ソースの新しさは linux-vm-run.mjs と同じく、ファイルの更新時刻で見る
 */
export async function assertInstalledIsCurrent(root) {
	if (!(await exists(INSTALLED_APP)) || !(await identical())) throw new Error(`${INSTALLED_APP} が手元のビルド (${BUILT_APP}) と違います`);
	const built = await fs.stat(path.join(BUILT_APP, 'Contents/MacOS/mawok'));
	const changed = await changedSinceBuild(root, built.mtimeMs);
	if (changed) throw new Error(`ビルド (${built.mtime.toLocaleString()}) の後に ${changed.file} (${new Date(changed.mtimeMs).toLocaleString()}) が変わっています。古い版で回さないよう止めます。--no-build を外して回してください`);
	console.log(`[macos-check] インストール先: ${INSTALLED_APP} (ビルド: ${built.mtime.toLocaleString()})`);
}
