// 日本語の折り返しの指定が決まり (ui-preferences の decided.md「折り返し」) から外れていないかを見る (→ AGENTS.md「画面」)。
// text-balance・text-pretty は日本語の文で語の途中で折り返すので使わず、部品が付けるものは layout.css で外す。
// auto-phrase は短い文の要素だけに当て、全体には当てない。
import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { reportViolations } from './check-report.mjs';

const root = path.join(import.meta.dirname, '..');
// URL の「https://」などを行のコメントと取り違えないよう、「スキーム://」は先に拾って残す
const stripComments = (text) =>
	text.replace(
		/([a-z][a-z0-9+.-]*:\/\/)|\/\*[\s\S]*?\*\/|<!--[\s\S]*?-->|\/\/[^\n]*/g,
		(_, url) => url ?? ''
	);

export function checkTextWrap(files) {
	const violations = [];
	const layout = stripComments(files['src/routes/layout.css'] ?? '');
	const overrides = new Set();
	for (const [, selector] of layout.matchAll(
		/([^{}]+)\{[^{}]*\btext-wrap\s*:\s*wrap\s*;?[^{}]*\}/g
	)) {
		for (const [, slot] of selector.matchAll(/\[data-slot\s*=\s*['"]([^'"]+)['"]\]/g))
			overrides.add(slot);
	}
	for (const [file, source] of Object.entries(files)) {
		const text = stripComments(source);
		if (file.startsWith('src/lib/paraglide/')) continue;
		if (file.startsWith('src/lib/components/ui/')) {
			if (/\btext-(?:balance|pretty)\b/.test(text)) {
				const slots = [...text.matchAll(/data-slot\s*=\s*['"]([^'"]+)['"]/g)].map(
					(match) => match[1]
				);
				if (!slots.length || slots.some((slot) => !overrides.has(slot)))
					violations.push(`${file}: text-wrap の上書きがありません`);
			}
		} else if (
			/\btext-(?:balance|pretty|wrap-balance|wrap-pretty)\b|\btext-wrap\s*:\s*(?:balance|pretty)\b/.test(
				text
			)
		) {
			violations.push(`${file}: text-wrap の指定`);
		}
		if (text.includes('auto-phrase')) {
			if (file !== 'src/routes/layout.css') violations.push(`${file}: auto-phrase`);
			else {
				for (const [, selector] of text.matchAll(/([^{}]+)\{[^{}]*\bauto-phrase\b[^{}]*\}/g)) {
					if (
						selector
							.split(',')
							.some((part) =>
								/^(?:html|body|:root|:lang\(ja\)|:where\(:lang\(ja\)\))$/.test(part.trim())
							)
					)
						violations.push(`${file}: 広すぎる auto-phrase のセレクター`);
				}
			}
		}
	}
	return violations;
}

const files = Object.fromEntries(
	readdirSync(path.join(root, 'src'), { recursive: true })
		.map((entry) => `src/${entry.split(path.sep).join('/')}`)
		.filter((file) => /\.(?:svelte|css|ts|js)$/.test(file))
		.map((file) => [file, readFileSync(path.join(root, file), 'utf8')])
);
reportViolations('折り返しの指定を確認してください (→ AGENTS.md「画面」):', checkTextWrap(files));
