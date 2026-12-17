// `just macos-check` (macos-run.mjs) が、今のビルドを /Applications/Mawok.app に入れ、入っている版が今のツリーのビルドかを確かめる。
// 依存 (smol-toml) を読む macos.mjs は読み込まない (macos.mjs がここの INSTALLED_APP を読む)
import { execFile } from 'node:child_process';
import fs from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';
import { fileURLToPath } from 'node:url';
import { APP_IDENTIFIER, GPUI } from './app-conf.mjs';
import { staleBuildMessage } from './build-freshness.mjs';

const execFileAsync = promisify(execFile);
const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
export const INSTALLED_APP = '/Applications/Mawok.app';
// GPUI 版は scripts/bundle-macos-gpui.sh local (just gpui-bundle) が作るユニバーサル・サンドボックスの版
export const BUILT_APP = path.join(
	repoRoot,
	GPUI
		? 'src-tauri/target/gpui-bundle/local/Mawok.app'
		: 'src-tauri/target/release/bundle/macos/Mawok.app'
);
const BUILT_BINARY = path.join(BUILT_APP, 'Contents/MacOS/mawok');
// 差し替えの途中の置き場。/Applications と同じボリュームに置き、名前の付け替えで入れ替える
const WORK_DIR = path.join(repoRoot, 'e2e/.macos-install');
const STAGED_APP = path.join(WORK_DIR, 'new/Mawok.app');
const OLD_APP = path.join(WORK_DIR, 'old/Mawok.app');

/** ほかの .app を指す環境変数が付いていれば投げる */
export function assertNoTestTargetOverride() {
	for (const name of ['MAWOK_APP', 'MAWOK_REGULAR_APP']) {
		if (process.env[name] !== undefined) {
			throw new Error(
				`${name} が付いています。Dock とログイン項目からの起動は /Applications に入れた版を開くので、just macos-check は今のビルドを /Applications/Mawok.app に入れて確かめ、ほかの .app は指せません。${name} を外して回してください`
			);
		}
	}
}

/** /Applications にある、Mawok.app のほかの同じ識別子のアプリ (TestFlight から入れた「Mawok 2.app」など) */
async function findOtherCopies() {
	const names = (await fs.readdir('/Applications'))
		.filter((name) => name.endsWith('.app') && name !== 'Mawok.app')
		.sort();
	const matches = [];
	for (const name of names) {
		const app = path.join('/Applications', name);
		try {
			const { stdout } = await execFileAsync('plutil', [
				'-extract',
				'CFBundleIdentifier',
				'raw',
				'-o',
				'-',
				path.join(app, 'Contents/Info.plist')
			]);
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
 * 手元のビルドがあり、そのビルドの後にアプリのソースが変わっていないことを確かめる (違えば投げる)。
 * 古いビルドを常用版に入れないよう、入れる前に見る。ソースの新しさは linux-vm-run.mjs と同じく、ファイルの更新時刻で見る
 */
export async function assertBuildIsCurrent() {
	const message = await staleBuildMessage(repoRoot, {
		binary: BUILT_BINARY,
		shownAs: BUILT_APP,
		buildHint: '--no-build を外して回してください',
		rebuildHint: '--no-build を外して回してください',
		// GPUI 版の束に入るもの (crates・Cargo の設定と、束を作るスクリプトと権限・マニュアル・文言)
		isSource: GPUI
			? (file) =>
					/^(crates|packaging\/macos|docs\/manual|messages|\.cargo)\//.test(file) ||
					['Cargo.toml', 'Cargo.lock', 'scripts/bundle-macos-gpui.sh'].includes(file)
			: undefined
	});
	if (message) throw new Error(message);
}

/**
 * 前の回が差し替えの途中で止まっていれば、退かした前の版を /Applications に戻し、途中の置き場を片付ける。
 * 入れる版を置き場に写し終えてから名前の付け替えで入れ替えるので、/Applications に書きかけの版は残らない
 */
async function recoverInterruptedInstall() {
	if ((await exists(OLD_APP)) && !(await exists(INSTALLED_APP))) {
		await fs.rename(OLD_APP, INSTALLED_APP);
		console.warn(
			`[macos-check] 前の回の差し替えが途中で止まっていたので、前の版を ${INSTALLED_APP} に戻しました`
		);
	}
	await fs.rm(WORK_DIR, { recursive: true, force: true });
}

/**
 * 手元のビルドを /Applications/Mawok.app に入れる (同じなら何もしない)。動いている Mawok は止め、入れた後も起動し直さない
 * (ほかの確かめが動いている間に起動すると、ウィンドウのフォーカスを奪うため。利用者が要るときに起動する)。
 * 差し替えられないとき (管理者の権限で入れた版) は、前の版のまま止まる
 */
export async function installBuild({ quitMawok }) {
	await recoverInterruptedInstall();
	const others = await findOtherCopies();
	if (others.length) {
		throw new Error(
			`/Applications に同じ識別子のアプリがほかにもあり、Dock やログイン項目からの起動でそちらが開くことがあります。Mawok を終了し、次のアプリをゴミ箱に入れてから回してください: ${others.join('、')}`
		);
	}
	const installed = await exists(INSTALLED_APP);
	if (installed && (await identical())) {
		console.log(`[macos-check] 今のビルドは ${INSTALLED_APP} に入っています`);
		return;
	}
	await fs.mkdir(path.dirname(STAGED_APP), { recursive: true });
	await execFileAsync('ditto', [BUILT_APP, STAGED_APP]);
	await quitMawok();
	if (installed) {
		await fs.mkdir(path.dirname(OLD_APP), { recursive: true });
		try {
			await fs.rename(INSTALLED_APP, OLD_APP);
		} catch (error) {
			await fs.rm(WORK_DIR, { recursive: true, force: true });
			if (error.code === 'EACCES' || error.code === 'EPERM') {
				throw new Error(
					'/Applications/Mawok.app は管理者の権限で入れた版 (App Store・TestFlight から入れた版など) で、差し替えられません。Finder でゴミ箱に入れる (管理者のパスワードを聞かれます) か、sudo rm -rf /Applications/Mawok.app を流してから、もう一度回してください',
					{ cause: error }
				);
			}
			throw error;
		}
	}
	await fs.rename(STAGED_APP, INSTALLED_APP);
	await fs
		.rm(WORK_DIR, { recursive: true, force: true })
		.catch((error) =>
			console.warn(`[macos-check] 前の版を消せませんでした: ${OLD_APP} (${error.message})`)
		);
	console.log(`[macos-check] 今のビルドを ${INSTALLED_APP} に入れました`);
}

/** 入れてある版が手元のビルドと同じことを確かめる (違えば投げる) */
export async function assertInstalledIsBuild() {
	if (!(await exists(INSTALLED_APP)) || !(await identical())) {
		throw new Error(`${INSTALLED_APP} が手元のビルド (${BUILT_APP}) と違います`);
	}
	const built = await fs.stat(BUILT_BINARY);
	console.log(`[macos-check] 回す版: ${INSTALLED_APP} (ビルド: ${built.mtime.toLocaleString()})`);
}
