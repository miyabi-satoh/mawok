// Rust の tauri・tauri-plugin-* と、npm の @tauri-apps/api・@tauri-apps/plugin-* の major・minor が揃っているかを見る (`just ci` から呼ぶ)。
// 揃っていないと `tauri build`・`tauri dev` が止まる (Tauri CLI の check_mismatched_packages。照らす組み合わせもそれに合わせ、
// @tauri-apps/cli は照らさない)。Dependabot は npm と cargo を別の PR にし、just ci はビルドまでしないので、片側だけ上がってもここでしか気づけない。
// 両側ともコミットするロックファイルから読む。node_modules を読むと、pnpm install し忘れた手元で、コミットと違う状態を見るため。

import { readFileSync } from 'node:fs';

/** Cargo.lock にある crate の名前と版。同じ名前が2版あれば両方。 */
const crates = [];
for (const block of readFileSync('src-tauri/Cargo.lock', 'utf8').split('[[package]]')) {
	const name = block.match(/^name = "([^"]+)"/m)?.[1];
	const version = block.match(/^version = "([^"]+)"/m)?.[1];
	if (name && version) crates.push({ name, version });
}

/** pnpm-lock.yaml の importers (直接の依存) にある @tauri-apps/* の名前と版。`specifier:` の行は importers にしか無い */
const npm = new Map();
for (const [, name, version] of readFileSync('pnpm-lock.yaml', 'utf8').matchAll(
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
	const versions = crates.filter((pkg) => pkg.name === crate).map((pkg) => pkg.version);
	if (versions.length === 0) {
		errors.push(`${name} ${version} に対応する ${crate} が Cargo.lock に無い`);
	} else if (versions.some((crateVersion) => minor(crateVersion) !== minor(version))) {
		errors.push(`${crate} ${versions.join(', ')} と ${name} ${version}`);
	}
}

if (errors.length > 0) {
	console.error(
		'Tauri の Rust の crate と npm のパッケージの major・minor がずれている (両方を同じ minor に上げる):'
	);
	for (const error of errors) console.error(`  ${error}`);
	process.exit(1);
}
