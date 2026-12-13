import { invoke } from '@tauri-apps/api/core';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { closeOnKey, showWhenRendered } from '#lib/reader-window.ts';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve()) }));

afterEach(() => vi.mocked(invoke).mockClear());

function keydown(key: string, overrides: Partial<KeyboardEvent> = {}) {
	return {
		key,
		metaKey: false,
		ctrlKey: false,
		altKey: false,
		shiftKey: false,
		isComposing: false,
		keyCode: 0,
		preventDefault: vi.fn(),
		...overrides
	} as unknown as KeyboardEvent;
}

describe('closeOnKey', () => {
	it('閉じるキーなら、既定の動きを止めて閉じるコマンドを呼ぶ', () => {
		const event = keydown('w', { ctrlKey: true });
		closeOnKey(() => 'windows', 'close_manual_window')(event);
		expect(event.preventDefault).toHaveBeenCalled();
		expect(invoke).toHaveBeenCalledWith('close_manual_window');
	});

	it('ほかのキーでは何もしない', () => {
		const event = keydown('w', { ctrlKey: true });
		closeOnKey(() => 'macos', 'close_manual_window')(event);
		expect(event.preventDefault).not.toHaveBeenCalled();
		expect(invoke).not.toHaveBeenCalled();
	});
});

describe('showWhenRendered', () => {
	it('付いたときに表示のコマンドを呼び、片付けの関数は返さない', () => {
		expect(showWhenRendered('show_licenses_window')()).toBeUndefined();
		expect(invoke).toHaveBeenCalledWith('show_licenses_window');
	});
});
