import { describe, expect, it } from 'vitest';
import { clamp, committedInteger } from '#lib/clamp.ts';

describe('clamp', () => {
	it('範囲の中ならそのまま返す', () => {
		expect(clamp(5, 0, 10)).toBe(5);
	});

	it('範囲の外なら端に収める', () => {
		expect(clamp(-1, 0, 10)).toBe(0);
		expect(clamp(11, 0, 10)).toBe(10);
	});

	it('max が min より小さければ max を返す', () => {
		expect(clamp(1, 0, -1)).toBe(-1);
	});
});

describe('committedInteger', () => {
	it('空・null・数でない値は null にする', () => {
		expect(committedInteger(null, 0, 10)).toBeNull();
		expect(committedInteger(undefined, 0, 10)).toBeNull();
		expect(committedInteger('', 0, 10)).toBeNull();
		expect(committedInteger('abc', 0, 10)).toBeNull();
		expect(committedInteger(Infinity, 0, 10)).toBeNull();
	});

	it('0 は空とみなさず、そのまま返す', () => {
		expect(committedInteger(0, 0, 10)).toBe(0);
	});

	it('整数に丸めてから範囲に収める', () => {
		expect(committedInteger(2.6, 0, 10)).toBe(3);
		expect(committedInteger(70_000, 0, 65_535)).toBe(65_535);
		expect(committedInteger(-3, 8, 72)).toBe(8);
	});
});
