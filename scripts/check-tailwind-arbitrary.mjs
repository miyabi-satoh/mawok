// Tailwind の任意値クラスで、数値や色を直接書いたもの (`text-[13px]`・`rounded-[0.1em]`・`[margin:4px]`・
// `bg-[#fff]`)、修飾の任意値 (`bg-black/[0.5]`・`text-sm/[1.2]`) を見る (→ AGENTS.md「画面」)。
// 定義済みのクラスで表せない値 (`calc()`・`min()`・`dvh`・グリッドの型・`inherit` などのキーワード・
// `var()`。`/(--o)` のような変数も同じ) と、`data-[size=default]:` のような任意値の variant は対象外。

import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.join(import.meta.dirname, '..', 'src');

// shadcn-svelte の部品と生成物 (bindings・paraglide) は対象外。
const ignored = ['lib/components/ui/', 'lib/paraglide/', 'lib/bindings/'];

// 1つ目が任意値 (`text-[13px]`)、2つ目が任意プロパティ (`[margin:4px]`)。中身は捕まえて後で見る。
// 直後が `:` (または `/名前:`) なら variant なので除く。直前が英数字や `-` なら、より長いクラスの途中。
// 直前が `/` なら修飾の値なので、下の modifierPattern に任せる。
const pattern =
	/(?<![\w/-])!?(?:-?[a-z][\w-]*-\[([^\]\s]+)\]|\[-?[a-z-]+:([^\]\s]+)\])(?![\w:\]-])(?!\/[\w-]+:)/g;
// 修飾の任意値 (`bg-black/[0.5]`・`bg-[#fff]/[50%]` の `/` から後ろ)。クラスの途中に付くので、上とは別に探す。
// ルートのパス (`/help/[slug]`) も形が同じだが、中身が数値や色でないので下の isLiteral で外れる。
const modifierPattern = /(?<=[\w\])])\/\[([^\]\s]+)\](?![\w:\]-])/g;

// 数値 (単位つきを含む) か色の値だけのもの。定義済みのクラスの近い段階に丸められる。
// 型の指定 (`length:`・`color:`) は外し、`_` で並べた値 (`4px_8px`) はどれも数値か色なら当てる。
// 括弧の中の `_` (`oklch(0.7_0.1_200)` の空白) では分けない。
const literal =
	/^(?:-?\d*\.?\d+(?:px|rem|em|%|ch|ex|pt|ms|s|deg|rad|grad|turn)?|#[0-9a-f]{3,8}|(?:rgba?|hsla?|hwb|(?:ok)?lab|(?:ok)?lch|color)\([^)]*\))$/i;
const isLiteral = (value) =>
	value
		.replace(/^[a-z-]+:/, '')
		.split(/_(?![^(]*\))/)
		.every((part) => literal.test(part));

const violations = [];
for (const entry of readdirSync(root, { recursive: true })) {
	const relative = entry.split(path.sep).join('/');
	if (!/\.(svelte|ts|js|css)$/.test(relative)) continue;
	if (ignored.some((prefix) => relative.startsWith(prefix))) continue;

	const lines = readFileSync(path.join(root, entry), 'utf8').split('\n');
	lines.forEach((line, index) => {
		for (const match of [...line.matchAll(pattern), ...line.matchAll(modifierPattern)]) {
			const value = match[1] ?? match[2];
			if (isLiteral(value)) violations.push(`src/${relative}:${index + 1}: ${match[0]}`);
		}
	});
}

if (violations.length > 0) {
	console.error(
		'Tailwind の任意値で数値や色を直接書かず、定義済みのクラスの近い段階に丸めてください (→ AGENTS.md「画面」):'
	);
	for (const violation of violations) console.error(`  ${violation}`);
	process.exit(1);
}
