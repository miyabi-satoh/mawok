/** value を min 以上 max 以下に収める。max が min より小さいときは max を返す（空の一覧の -1 など） */
export function clamp(value: number, min: number, max: number): number {
	return Math.min(Math.max(value, min), max);
}

/**
 * 数の入力欄で確定した値を、min 以上 max 以下の整数にする。空・数でない値なら null（呼ぶ側が今の値へ戻す）。
 * 整数でない値や範囲の外の値は、invoke が受け取れずに保存が落ちるので、画面側でも収める
 */
export function committedInteger(input: unknown, min: number, max: number): number | null {
	const value = Number(input);
	if (input == null || String(input) === '' || !Number.isFinite(value)) return null;
	return clamp(Math.round(value), min, max);
}
