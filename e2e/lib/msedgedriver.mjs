// tauri-driver はドライバーの問題で起動前に終了すると原因を示さないので、先に確かめる。
// ADR: worktree にコピーすると WebView2 の更新後に古くなるため、元の clone のファイルを使う。
import { execFile } from 'node:child_process';
import { access } from 'node:fs/promises';
import path from 'node:path';
import { promisify } from 'node:util';

export const MSEDGEDRIVER_ENV = 'MAWOK_E2E_MSEDGEDRIVER';

const execFileAsync = promisify(execFile);
const client = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
const registryKeys = ['HKLM', 'HKCU'].flatMap((hive) =>
	['SOFTWARE\\WOW6432Node', 'SOFTWARE'].map(
		(software) => `${hive}\\${software}\\Microsoft\\EdgeUpdate\\Clients\\${client}`
	)
);
const versionPattern = /\d+\.\d+\.\d+\.\d+/;

async function mainCloneRoot(repoRoot) {
	try {
		const { stdout } = await execFileAsync('git', [
			'-C',
			repoRoot,
			'rev-parse',
			'--path-format=absolute',
			'--git-common-dir'
		]);
		// git は / で区切って返すので、案内に出す前に Windows の形に直す
		return path.resolve(path.dirname(stdout.trim()));
	} catch {
		return null;
	}
}

async function webviewVersion() {
	for (const key of registryKeys) {
		try {
			const { stdout } = await execFileAsync('reg', ['query', key, '/v', 'pv']);
			const match = stdout.match(/\bpv\s+REG_SZ\s+(\d+\.\d+\.\d+\.\d+)/i);
			if (match) return match[1];
		} catch {
			// キーが無ければ次を見る
		}
	}
	return null;
}

/**
 * 使う msedgedriver.exe のパスを返す。無いときと、WebView2 とメジャーバージョンが合わないときは、
 * 見た場所と直し方を書いたエラーを投げる。リポジトリ直下を見て、worktree では元の clone の直下も見る
 */
export async function resolveMsedgedriver(repoRoot) {
	const root = path.resolve(repoRoot);
	const mainRoot = await mainCloneRoot(root);
	const home = mainRoot ?? root;
	const candidates = [path.join(root, 'msedgedriver.exe')];
	const normalize = (value) => {
		const resolved = path.resolve(value);
		return process.platform === 'win32' ? resolved.toLowerCase() : resolved;
	};
	if (mainRoot && normalize(mainRoot) !== normalize(root)) {
		candidates.push(path.join(mainRoot, 'msedgedriver.exe'));
	}
	let driver;
	for (const candidate of candidates) {
		if (
			await access(candidate).then(
				() => true,
				() => false
			)
		) {
			driver = candidate;
			break;
		}
	}
	const fix = `${home} で msedgedriver-tool を流して、入れ直してください (e2e/README.md「前提 (Windows)」)。`;
	if (!driver) {
		throw new Error(
			`msedgedriver.exe がありません。見た場所: ${candidates.join('、')}\n` +
				`${home} で msedgedriver-tool を流して、入っている WebView2 に合う版を入れてください (e2e/README.md「前提 (Windows)」)。`
		);
	}
	let driverVersion;
	try {
		const { stdout } = await execFileAsync(driver, ['--version'], { timeout: 10_000 });
		driverVersion = stdout.match(versionPattern)?.[0];
	} catch {
		// 起動できない場合も版を読めない場合と同じ案内にする
	}
	if (!driverVersion) {
		throw new Error(`msedgedriver.exe の版を読めませんでした: ${driver}\n${fix}`);
	}
	const webview = await webviewVersion();
	if (!webview) {
		console.warn(
			'[e2e] WebView2 の版を読めなかったため、ドライバーの版が合うかは確認していません。'
		);
	} else if (driverVersion.split('.')[0] !== webview.split('.')[0]) {
		throw new Error(
			`msedgedriver.exe の版 (${driverVersion}) が、入っている WebView2 (${webview}) と合いません: ${driver}\n${fix}`
		);
	}
	return driver;
}
