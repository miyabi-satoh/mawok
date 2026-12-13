import { describe, expect, it } from 'vitest';
import { tooltipPosition } from '#lib/tooltip-position.ts';

const viewport = { width: 400, height: 300 };
const size = { width: 100, height: 40 };

describe('tooltipPosition', () => {
	it('上に余地があれば、ハイライトの上にマウスを中心にして出す', () => {
		expect(tooltipPosition({ x: 200, y: 110, top: 100, bottom: 120 }, size, viewport)).toEqual({
			left: 150,
			top: 56
		});
	});

	it('上に余地がなければ、ハイライトの下に、マウスのカーソルから少し離して出す', () => {
		expect(tooltipPosition({ x: 200, y: 20, top: 10, bottom: 30 }, size, viewport)).toEqual({
			left: 150,
			top: 40
		});
		expect(tooltipPosition({ x: 200, y: 10, top: 10, bottom: 40 }, size, viewport)).toEqual({
			left: 150,
			top: 44
		});
	});

	it('左右は窓の中に収める', () => {
		expect(tooltipPosition({ x: 10, y: 110, top: 100, bottom: 120 }, size, viewport).left).toBe(4);
		expect(tooltipPosition({ x: 390, y: 110, top: 100, bottom: 120 }, size, viewport).left).toBe(
			296
		);
	});

	it('下にも入りきらないときは、窓の下端に収める', () => {
		const tall = { width: 100, height: 290 };
		expect(tooltipPosition({ x: 200, y: 20, top: 10, bottom: 30 }, tall, viewport).top).toBe(6);
	});
});
