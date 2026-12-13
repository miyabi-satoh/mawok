import { clamp } from '#lib/clamp.ts';

/** ツールチップと窓の端との間 */
const MARGIN = 4;

/**
 * ハイライトに出すツールチップの左上の位置。ハイライトの上に出し、上に余地がなければ下に出す。左右は窓に収める。
 * hover の x と y はマウスの位置、top と bottom はマウスが乗ったハイライトの行の上下
 */
export function tooltipPosition(
	hover: { x: number; y: number; top: number; bottom: number },
	size: { width: number; height: number },
	viewport: { width: number; height: number }
): { left: number; top: number } {
	const { width, height } = size;
	const above = hover.top - MARGIN - height;
	// 下に出すときは、マウスのカーソルに隠れないよう少し離す
	const below = Math.max(hover.bottom, hover.y + 16) + MARGIN;
	// 上下どちらにも入りきらないときも、窓の中に収める（大きさの上限は class で窓より小さくしてある）
	return {
		left: clamp(hover.x - width / 2, MARGIN, viewport.width - MARGIN - width),
		top: above >= MARGIN ? above : clamp(below, MARGIN, viewport.height - MARGIN - height)
	};
}
