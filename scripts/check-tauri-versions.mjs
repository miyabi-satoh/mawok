// Rust の tauri・tauri-plugin-* と、npm の @tauri-apps/api・@tauri-apps/plugin-* の major・minor が揃っているかを見る (`just ci` から呼ぶ)。
// 揃っていないと `tauri build`・`tauri dev` が止まる (Tauri CLI の check_mismatched_packages。照らす組み合わせもそれに合わせ、
// @tauri-apps/cli は照らさない)。Dependabot は npm と cargo を別の PR にし、just ci はビルドまでしないので、片側だけ上がってもここでしか気づけない。
// ADR: 両側ともコミットするロックファイルから読む。node_modules を読むと、pnpm install し忘れた手元で、コミットと違う状態を見るため。
// ADR: npm のプラグインに対応する crate が無いときも止める (Tauri CLI は照らさずに通す)。JS の側から呼んでも Rust の側に無く、動かないため。

import { readFileSync } from 'node:fs';

/** Cargo.lock の [[package]] ごとの名前・版・依存。 */
const packages = readFileSync('src-tauri/Cargo.lock', 'utf8')
	.split('[[package]]')
	.map((block) => ({
		name: block.match(/^name = "([^"]+)"/m)?.[1],
		version: block.match(/^version = "([^"]+)"/m)?.[1],
		dependencies: [
			...(block.match(/^dependencies = \[\n([\s\S]*?)^\]/m)?.[1] ?? '').matchAll(/"([^"]+)"/g)
		].map((match) => match[1])
	}))
	.filter((pkg) => pkg.name && pkg.version);

/** mawok が直接使う crate の版。同じ名前が2版あると、依存の欄に「名前 版」の形で書かれる。 */
const root = packages.find((pkg) => pkg.name === 'mawok');
if (!root) {
	console.error('src-tauri/Cargo.lock に mawok が見つからない (読み方を見直す)');
	process.exit(1);
}
const crates = new Map(
	root.dependencies.map((entry) => {
		const [name, version] = entry.split(' ');
		return [name, version ?? packages.find((pkg) => pkg.name === name)?.version];
	})
);

/** pnpm-lock.yaml の importers (直接の依存) にある @tauri-apps/* の名前と版。`specifier:` の行は importers にしか無い */
const lock = readFileSync('pnpm-lock.yaml', 'utf8');
const lockfileVersions = [...lock.matchAll(/^lockfileVersion: '([^']+)'/gm)].map(
	(match) => match[1]
);
if (lockfileVersions.length === 0 || lockfileVersions.some((version) => version !== '9.0')) {
	console.error(
		`pnpm-lock.yaml の lockfileVersion が 9.0 でない (${lockfileVersions.join(', ')})。形が変わっていないか見て、読み方を直す`
	);
	process.exit(1);
}
const npm = new Map();
for (const [, name, version] of lock.matchAll(
	/^ {6}'(@tauri-apps\/[^']+)':\n {8}specifier: .*\n {8}version: ([^\s(]+)/gm
)) {
	npm.set(name, version);
}
if (!npm.has('@tauri-apps/api')) {
	console.error('pnpm-lock.yaml の importers に @tauri-apps/api が見つからない (読み方を見直す)');
	process.exit(1);
}

/** npm のパッケージの名前に対応する crate の名前。照らさないものは null。 */
function crateName(npmName) {
	if (npmName === '@tauri-apps/api') return 'tauri';
	const plugin = npmName.match(/^@tauri-apps\/plugin-(.+)$/)?.[1];
	return plugin ? `tauri-plugin-${plugin}` : null;
}

const minor = (version) => version.split('.').slice(0, 2).join('.');

// npm の側から照らす。Rust だけのプラグイン (single-instance など) は npm のパッケージが無いので照らさない
const errors = [];
for (const [name, version] of npm) {
	const crate = crateName(name);
	if (!crate) continue;
	const crateVersion = crates.get(crate);
	if (!crateVersion) {
		errors.push(`${name} ${version} に対応する ${crate} を src-tauri/Cargo.toml で使っていない`);
	} else if (minor(crateVersion) !== minor(version)) {
		errors.push(`${crate} ${crateVersion} と ${name} ${version}`);
	}
}

if (errors.length > 0) {
	console.error(
		'Tauri の Rust の crate と npm のパッケージの major・minor がずれている (両方を同じ minor に上げる):'
	);
	for (const error of errors) console.error(`  ${error}`);
	process.exit(1);
}
