// macOS と Linux の確かめ (macos.mjs・linux.mjs) が共通で使う、プロセスの見つけ方と、XDG のフォルダー (Linux)
import { execFile } from 'node:child_process';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

export const XDG_CONFIG_HOME = process.env.XDG_CONFIG_HOME ?? path.join(os.homedir(), '.config');
export const XDG_DATA_HOME =
	process.env.XDG_DATA_HOME ?? path.join(os.homedir(), '.local', 'share');

/** Mawok のプロセスの名前 */
export const PROCESS_NAME = 'mawok';

/** pgrep で見つかったプロセスの ID。pgrep は、見つからないと終了コード 1 で終わる */
async function pgrep(args) {
	try {
		const { stdout } = await execFileAsync('pgrep', args);
		return stdout.trim().split('\n').map(Number);
	} catch (error) {
		if (error.code === 1) return [];
		throw error;
	}
}

/** 名前のプロセスの ID */
export function processPids(name) {
	return pgrep(['-x', name]);
}

/** 動いている Mawok のプロセス ID */
export function mawokPids() {
	return processPids(PROCESS_NAME);
}

/** 今のユーザーの、名前のプロセスが動いているか */
export function isOwnProcessRunning(name) {
	return execFileAsync('pgrep', ['-u', String(process.getuid()), '-x', name]).then(
		() => true,
		() => false
	);
}

export async function isMawokRunning() {
	return (await mawokPids()).length > 0;
}
