import { describe, expect, it } from 'vitest';
import { historyItems, historyPreview } from '#lib/history-search.ts';

describe('historyItems', () => {
	it('新しいものから並べ、同じ本文は新しい方だけを残す', () => {
		expect(historyItems(['git status', 'git diff', 'git status', 'git log'])).toEqual([
			{ name: '', body: 'git log', index: 3, pinned: false },
			{ name: '', body: 'git status', index: 2, pinned: false },
			{ name: '', body: 'git diff', index: 1, pinned: false }
		]);
	});
	it('ピン留めを先に並べる', () => {
		expect(historyItems(['P', 'A', 'B'], new Set(['P'])).map((item) => item.body)).toEqual([
			'P',
			'B',
			'A'
		]);
	});
});

describe('historyPreview', () => {
	it('見出しの行に当たらず、ほかの行に当たったときだけ、その行を添える', () => {
		const body = 'コミットして\n\n  git push origin main\nPR を作る';

		expect(historyPreview(body, '')).toBe('');
		expect(historyPreview(body, 'コミット')).toBe('');
		expect(historyPreview(body, 'PUSH')).toBe('git push origin main');
		expect(historyPreview(body, 'PR')).toBe('PR を作る');
	});
});
