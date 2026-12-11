// Rust の tauri・tauri-plugin-* と、npm の @tauri-apps/api・@tauri-apps/plugin-* の major・minor が揃っているかを見る (`just ci` から呼ぶ)。
// 揃っていないと `tauri build`・`tauri dev` が止まる (Tauri CLI の check_mismatched_packages。照らす組み合わせもそれに合わせる)。
// Dependabot は npm と cargo を別の PR にし、just ci はビルドまでしないので、片側だけ上がってもここでしか気づけない。

import { existsSync, readFileSync } from 'node:fs';

/** Cargo.lock にある名前と版。同じ名前が2版あれば両方。 */
const crates = [];
for (const block of readFileSync('src-tauri/Cargo.lock', 'utf8').split('[[package]]')) {
	const name = block.match(/^name = "([^"]+)"/m)?.[1];
	const version = block.match(/^version = "([^"]+)"/m)?.[1];
	if (name && version) crates.push({ name, version });
}

/** crate の名前に対応する npm のパッケージの名前。対応しないなら null。 */
function npmName(crate) {
	if (crate === 'tauri') return '@tauri-apps/api';
	const plugin = crate.match(/^tauri-plugin-(.+)$/)?.[1];
	return plugin ? `@tauri-apps/plugin-${plugin}` : null;
}

const minor = (version) => version.split('.').slice(0, 2).join('.');

const errors = [];
for (const { name, version } of crates) {
	const npm = npmName(name);
	// Rust だけのプラグイン (single-instance など) は npm のパッケージを入れていない
	const manifest = npm && `node_modules/${npm}/package.json`;
	if (!manifest) continue;
	if (!existsSync(manifest)) {
		// 入れていない npm のパッケージは照らさない。tauri の相手の @tauri-apps/api が無いのは、pnpm install の前に流したとき
		if (name === 'tauri') errors.push(`${npm} が node_modules に無い (先に pnpm install を流す)`);
		continue;
	}
	const npmVersion = JSON.parse(readFileSync(manifest, 'utf8')).version;
	if (minor(npmVersion) !== minor(version)) {
		errors.push(`${name} ${version} と ${npm} ${npmVersion}`);
	}
}

if (errors.length > 0) {
	console.error(
		'Tauri の Rust の crate と npm のパッケージの major・minor がずれている (両方を同じ minor に上げる):'
	);
	for (const error of errors) console.error(`  ${error}`);
	process.exit(1);
}
