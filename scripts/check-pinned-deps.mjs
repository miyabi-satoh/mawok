// Tauri の側と型をやり取りするため、同じ版に揃えている依存が、揃っているかを見る (`just ci` から呼ぶ)。
// 版がずれても cfg(windows)・cfg(target_os = "linux") のコードはほかの OS でコンパイルされないので、1つの OS の検査だけでは気づけない。
// 揃え方は src-tauri/Cargo.toml・crates/core/Cargo.toml のコメント、Dependabot が個別に上げないことは .github/dependabot.yml。

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

// workspace のクレート (src-tauri・crates/core) が直接使う crate と、同じ版を使っているはずの相手。
const PINNED = [
	{ name: 'webview2-com', partner: 'wry' },
	{ name: 'windows', partner: 'wry' },
	{ name: 'windows-core', partner: 'wry' },
	{ name: 'webkit2gtk', partner: 'wry' },
	{ name: 'gtk', partner: 'tao' },
	{ name: 'zbus', partner: 'tauri-plugin-single-instance' },
	// ホットキーの別名を、Tauri 版が登録するのと同じ読み方で揃える (crates/core/src/draft_keys.rs の hotkey_alias)
	{ name: 'global-hotkey', partner: 'tauri-plugin-global-shortcut' },
	{ name: 'block2', partner: 'objc2-foundation' },
	{ name: 'objc2', partner: 'tray-icon' },
	{ name: 'objc2-foundation', partner: 'tray-icon' },
	{ name: 'objc2-app-kit', partner: 'tray-icon' }
];

// Dependabot が相手より先に上げると、ここで落ちる PR が毎月来る。PINNED に足した crate を ignore に足し忘れないよう見る。
// 見るのは cargo の欄だけ (次の `- package-ecosystem:` まで)。npm の欄に同じ名前があっても数えない。
// update-types・versions で絞った項目は、絞った外の版を上げてくるので、外したとは数えない。
const lines = readFileSync('.github/dependabot.yml', 'utf8')
	.split('\n')
	.filter((line) => !/^\s*#/.test(line));
const sections = [];
for (const line of lines) {
	const ecosystem = line.match(/^\s*- package-ecosystem:\s*['"]?([\w-]+)/);
	if (ecosystem) sections.push({ ecosystem: ecosystem[1], lines: [] });
	else sections.at(-1)?.lines.push(line);
}
const cargoLines = sections.find(({ ecosystem }) => ecosystem === 'cargo')?.lines;
if (!cargoLines) {
	console.error('.github/dependabot.yml に cargo の欄が見つからない');
	process.exit(1);
}
const ignored = new Set();
cargoLines.forEach((line, index) => {
	const entry = line.match(/^(\s*)- dependency-name:\s*['"]?([^'"\s]+)/);
	if (!entry) return;
	const rest = cargoLines.slice(index + 1);
	const end = rest.findIndex((next) => next.trim() && next.search(/\S/) <= entry[1].length);
	const fields = end === -1 ? rest : rest.slice(0, end);
	if (!fields.some((field) => /^\s*(update-types|versions):/.test(field))) ignored.add(entry[2]);
});
const notIgnored = PINNED.map(({ name }) => name).filter((name) => !ignored.has(name));

if (notIgnored.length > 0) {
	console.error(
		`.github/dependabot.yml の cargo の ignore に、揃えている依存が無い: ${notIgnored.join(', ')}`
	);
}

const metadata = JSON.parse(
	execFileSync(
		'cargo',
		['metadata', '--format-version', '1', '--locked', '--manifest-path', 'src-tauri/Cargo.toml'],
		{ encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 }
	)
);
const packages = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]));
const nodes = new Map(metadata.resolve.nodes.map((node) => [node.id, node]));
// 見るのは Tauri 版 (src-tauri) と、それが使う crates/core の側だけ。GPUI 版 (crates/app) は、
// 同じ名前の古い系列 (gpui が引く objc2-foundation 0.2 など) も間接に引き、Tauri と型をやり取りしないため
const GPUI_APP = 'mawok-app';
const members = new Set(
	metadata.workspace_members.filter((id) => packages.get(id).name !== GPUI_APP)
);
const tauriSide = new Set();
const stack = [...members];
while (stack.length > 0) {
	const id = stack.pop();
	if (tauriSide.has(id)) continue;
	tauriSide.add(id);
	for (const dep of nodes.get(id)?.deps ?? []) stack.push(dep.pkg);
}

/** `uses(node)` に当たる crate が依存する `name` の版 (ほかの OS 向けの依存も含む)。 */
function versionsUsedBy(uses, name) {
	const versions = new Set();
	for (const node of nodes.values()) {
		if (!uses(node)) continue;
		for (const dep of node.deps) {
			const pkg = packages.get(dep.pkg);
			if (pkg.name === name) versions.add(pkg.version);
		}
	}
	return [...versions];
}

const errors = [];
for (const { name, partner } of PINNED) {
	const ours = versionsUsedBy((node) => members.has(node.id), name);
	const theirs = versionsUsedBy(
		(node) => tauriSide.has(node.id) && packages.get(node.id).name === partner,
		name
	);
	if (ours.length !== 1 || theirs.length !== 1 || ours[0] !== theirs[0]) {
		errors.push(
			`${name}: 手元は ${ours.join(', ') || '無し'}、${partner} は ${theirs.join(', ') || '無し'}`
		);
	}
}

if (errors.length > 0) {
	console.error(
		'Tauri の側と揃えている依存の版がずれている (src-tauri/Cargo.toml・crates/core/Cargo.toml の版を相手に合わせる):'
	);
	for (const error of errors) console.error(`  ${error}`);
}
if (errors.length > 0 || notIgnored.length > 0) process.exit(1);
