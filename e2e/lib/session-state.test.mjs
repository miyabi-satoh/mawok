import { describe, expect, it } from 'vitest';
import { displayStateOf, judgeSession, shouldWakeDisplay } from './session-state.mjs';

/** @param {Partial<import('./session-state.mjs').SessionState>} overrides */
function state(overrides = {}) {
	return {
		inputDesktop: 'Default',
		remoteSession: false,
		consoleDisplayState: 1,
		sessionDisplayState: 1,
		...overrides
	};
}

describe('displayStateOf', () => {
	it('コンソールのセッションでは、コンソールの画面の状態を見る', () => {
		expect(displayStateOf(state({ consoleDisplayState: 0, sessionDisplayState: 1 }))).toBe(0);
	});

	it('リモートデスクトップのセッションでは、セッションの画面の状態を見る', () => {
		expect(
			displayStateOf(state({ remoteSession: true, consoleDisplayState: 0, sessionDisplayState: 1 }))
		).toBe(1);
		expect(
			displayStateOf(state({ remoteSession: true, consoleDisplayState: 1, sessionDisplayState: 0 }))
		).toBe(0);
	});
});

describe('shouldWakeDisplay', () => {
	it('ロックされておらず画面が消えているときだけ起こす', () => {
		expect(shouldWakeDisplay(state({ consoleDisplayState: 0 }))).toBe(true);
		expect(shouldWakeDisplay(state())).toBe(false);
		expect(shouldWakeDisplay(state({ inputDesktop: 'Winlogon', consoleDisplayState: 0 }))).toBe(
			false
		);
	});

	it('リモートデスクトップでつないでいる間は、コンソールの画面が消えていても起こさない', () => {
		expect(shouldWakeDisplay(state({ remoteSession: true, consoleDisplayState: 0 }))).toBe(false);
	});
});

describe('judgeSession', () => {
	it('画面が点いていれば始める', () => {
		expect(judgeSession(state())).toEqual({});
		expect(judgeSession(state({ consoleDisplayState: 2 }))).toEqual({});
	});

	it('リモートデスクトップでつないでいる間は、コンソールの画面が消えていても始める', () => {
		expect(judgeSession(state({ remoteSession: true, consoleDisplayState: 0 }))).toEqual({});
	});

	it('見ている画面が消えていれば止める', () => {
		expect(judgeSession(state({ consoleDisplayState: 0 })).error).toContain('画面が消えている');
		expect(judgeSession(state({ remoteSession: true, sessionDisplayState: 0 })).error).toContain(
			'画面が消えている'
		);
	});

	it('ロック中は、画面の状態によらず止める', () => {
		expect(judgeSession(state({ inputDesktop: 'Winlogon' })).error).toContain('Winlogon');
		expect(judgeSession(state({ inputDesktop: null })).error).toContain('開けない');
	});

	it('画面の状態が読めなければ、警告して始める', () => {
		const result = judgeSession(state({ remoteSession: true, sessionDisplayState: -1 }));
		expect(result.error).toBeUndefined();
		expect(result.warning).toContain('確かめられません');
	});
});
