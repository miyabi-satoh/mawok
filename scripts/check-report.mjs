// 文言・画面の検査 (scripts/check-*.mjs) が、見つけた違反を出して失敗で終わる共通の出し方。

/** 違反があれば、見出しと1件ずつ字下げした行を標準エラーに出し、終了コード 1 で終える */
export function reportViolations(header, violations) {
	if (violations.length === 0) return;
	console.error(header);
	for (const violation of violations) console.error(`  ${violation}`);
	process.exit(1);
}
