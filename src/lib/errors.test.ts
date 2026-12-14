import { describe, expect, it, vi } from 'vitest';
import { error as logError } from '@tauri-apps/plugin-log';

vi.mock('@tauri-apps/plugin-log', () => ({ error: vi.fn().mockResolvedValue(undefined) }));
import { ERROR_CODES } from '#lib/bindings/constants.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	describeError,
	draftFileProblem,
	errorCode,
	settingsFailure,
	settingsFolderProblem,
	settingsProblemNotice,
	settingsSaveProblem
} from '#lib/errors.ts';

function errorWithStack(message: string, stack: string | undefined) {
	const error = new TypeError(message);
	error.stack = stack;
	return error;
}

describe('describeError', () => {
	it('先頭にメッセージを含むスタック（V8）はそのまま使う', () => {
		const stack = 'TypeError: boom\n    at f (app.js:1:1)';
		expect(describeError(errorWithStack('boom', stack))).toBe(stack);
	});

	it('メッセージを含まないスタック（WebKit）には、エラー名とメッセージを前に付ける', () => {
		expect(describeError(errorWithStack('boom', 'f@app.js:1:1'))).toBe(
			'TypeError: boom\nf@app.js:1:1'
		);
	});

	it('スタックがなければ、エラー名とメッセージだけにする', () => {
		expect(describeError(errorWithStack('boom', undefined))).toBe('TypeError: boom');
	});

	it('Error 以外の値は文字列にする', () => {
		expect(describeError('main window not found')).toBe('main window not found');
		expect(describeError(undefined)).toBe('undefined');
	});
});

describe('errorCode', () => {
	it('符号だけの文字列はそのまま返す', () => {
		expect(errorCode('keys.invalid')).toBe('keys.invalid');
	});

	it('文字列でなければ、文字列にしたものを返す', () => {
		expect(errorCode(new Error('boom'))).toBe('Error: boom');
		expect(errorCode(null)).toBe('null');
	});
});

describe('settingsSaveProblem', () => {
	it('設定のファイルを読めなかった符号だけを、その旨の文にする', () => {
		expect(settingsSaveProblem(ERROR_CODES.SETTINGS_FILE_UNREADABLE)).toBe(
			m.settings_file_unreadable()
		);
		expect(settingsSaveProblem(ERROR_CODES.KEYS_INVALID)).toBeUndefined();
	});
});

describe('settingsFailure', () => {
	it('置き場の都合で保存しなかった符号は、その理由の文にする', () => {
		expect(settingsFailure(ERROR_CODES.SETTINGS_FOLDER_UNAVAILABLE)).toBe(
			m.settings_folder_unavailable()
		);
	});

	it('ほかの失敗は、事実だけを表示しログに記録する', () => {
		expect(settingsFailure(new Error('disk full'))).toBe(m.settings_failed());
		expect(logError).toHaveBeenCalledWith(expect.stringContaining('Error: disk full'));
	});
});

describe('settingsFolderProblem', () => {
	it('置き場の都合で替えなかった符号を、それぞれの理由の文にする', () => {
		expect(settingsFolderProblem(ERROR_CODES.SETTINGS_FILE_UNREADABLE)).toBe(
			m.settings_folder_unreadable()
		);
		expect(settingsFolderProblem(ERROR_CODES.SETTINGS_FOLDER_UNAVAILABLE)).toBe(
			m.settings_folder_link_missing()
		);
		expect(settingsFolderProblem(ERROR_CODES.SETTINGS_ACCESS_DENIED)).toBe(
			m.settings_folder_access_denied()
		);
	});

	it('ほかの失敗は、事実だけを表示しログに記録する', () => {
		expect(settingsFolderProblem('disk full')).toBe(m.settings_failed());
		expect(logError).toHaveBeenCalledWith(expect.stringContaining('disk full'));
	});
});

describe('settingsProblemNotice', () => {
	const dir = '/a/Mawok';

	it('読めないファイルは、名前を並べて出す', () => {
		expect(
			settingsProblemNotice({ kind: 'unreadable', files: ['settings.toml', 'snippets.toml'] }, dir)
		).toBe(m.settings_file_unreadable_notice({ files: 'settings.toml, snippets.toml' }));
	});

	it('見つからないのが保存先そのものなら、パスを繰り返さない', () => {
		expect(settingsProblemNotice({ kind: 'folderMissing', path: dir }, dir)).toBe(
			m.settings_folder_dir_missing()
		);
	});

	it('見つからないのが symlink の先なら、そのパスを出す', () => {
		expect(
			settingsProblemNotice({ kind: 'folderMissing', path: '/a/dotfiles/settings.toml' }, dir)
		).toBe(m.settings_folder_missing({ path: '/a/dotfiles/settings.toml' }));
	});

	it('読む許可が無いときは、許可が要るパスを出す', () => {
		expect(settingsProblemNotice({ kind: 'accessNeeded', path: '/a/settings.toml' }, dir)).toBe(
			m.settings_folder_access_needed({ path: '/a/settings.toml' })
		);
	});
});

describe('draftFileProblem', () => {
	it('UTF-8 でないファイルは、その理由の文にする', () => {
		expect(draftFileProblem(ERROR_CODES.FILE_NOT_UTF8)).toBe(m.draft_file_not_utf8());
	});

	it('ほかの失敗は、本文を出さずにログに記録する', () => {
		expect(draftFileProblem(new Error('permission denied'))).toBe('');
		expect(logError).toHaveBeenCalledWith(expect.stringContaining('permission denied'));
	});
});
