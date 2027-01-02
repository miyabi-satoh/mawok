// 配布物に入る Rust の依存のライセンス表示を、アプリが埋め込む JSON にする
// (→ docs/third-party-licenses.md)。haruka の scripts/generate-rust-licenses.mjs を写したもの。
// cargo-about で抽出し、実際にリンクされるクレートに絞って差し替えを当ててから、
// 画面に出す形に整える (scripts/license-display.mjs)。crates/app・crates/mobile の build.rs が OUTPUT を埋め込む。
// 引数は、どちらのアプリの分を作るか (app か mobile。省くと app)。
// 結果はリポジトリに入れず、配る版を作るレシピ (just bundle・just msix・just deb など) のたびにこれを流す。

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { buildLicenseDisplay } from './license-display.mjs';

// どこから呼んでも、パスはリポジトリの直下から数える。
process.chdir(join(dirname(fileURLToPath(import.meta.url)), '..'));

const APP = process.argv[2] ?? 'app';
if (!['app', 'mobile'].includes(APP)) throw new Error(`app か mobile を渡す: ${APP}`);

// ビルドの置き場は cargo の既定の target/
const OUTPUT = `target/third-party-licenses/${APP}.json`;
const TEXTS_DIR = 'crates/app/license-texts';
const MANIFEST = `crates/${APP}/Cargo.toml`;
const ABOUT_CONFIG = `crates/${APP}/about.toml`;
// 前に作ったときの入力と結果の印 (git 管理外)。
const STAMP = `target/rust-licenses-${APP}.stamp`;
/** 結果を左右するファイル。依存とその版、数え方と差し替えの設定、整える手順。 */
const INPUTS = [
	'Cargo.toml',
	'Cargo.lock',
	MANIFEST,
	'crates/core/Cargo.toml',
	ABOUT_CONFIG,
	'scripts/generate-rust-licenses.mjs',
	'scripts/license-display.mjs'
];

// 入力も結果も前に作ったときのままなら、作り直しても同じものになるので飛ばす。
// 作り直しには30秒ほどかかり、配る版を作るたびに流すため。
const aboutVersion = execFileSync('cargo', ['about', '--version'], { encoding: 'utf8' });
if (existsSync(OUTPUT) && readStamp() === computeStamp(aboutVersion)) {
	console.log(`${OUTPUT} is up to date`);
	process.exit(0);
}

// 条文のファイルを同梱していないので、cargo-about が SPDX のひな形 (著作権者が空欄) で埋めるクレートの版と、
// 代わりに出す条文 (TEXTS_DIR に置いたもの)。条文は各クレートの .cargo_vcs_info.json が指す公開時のコミットから取った。
// - objc2.txt: madsmtm/objc2 の LICENSE.md (b4167b5・8d214f5・7b1abfd・d7d2fa2 で同じ) と MIT の条文。
//   上流は MIT で提供すると書くだけで、著作権表示をどこにも掲げていないので、著作権者の行は置かない。
//   objc2-app-kit@0.3.2 は Zlib・Apache-2.0・MIT から選べるので、ほかと同じ MIT の条文を出す。
// - objc2-0.5.txt: madsmtm/objc2 の LICENSE.txt (4fc083f・5237cbf・e282618 で同じ)。LICENSE.md に替わる前の条文。
// - harfrust.txt: harfbuzz/harfrust の LICENSE (efdae31)。0.12.0 は同じ条文を同梱しているが、
//   表に名前があると版ごとに書く決まりなので、同じ条文で足す。
// - rust-i18n.txt: longbridge/rust-i18n の LICENSE (5f3ea5b)
// - seahash.txt: redox-os/seahash の LICENSE (3088c5c)。公開時のコミット (94b632a) には条文が無く、
//   その直後に上流が「足りなかった MIT の条文」として足したもの。著作権表示は上流にも無いので置かない。
// - taffy.txt: DioxusLabs/taffy の LICENSE (d0ab9cf)
// - xim-rs.txt: Riey/xim-rs の LICENSE (65f77e4) と zed-industries/xim-rs の LICENSE (79288e8)。同じ条文
// 差し替えは1つの版に本文1つ。その版が cargo-about から得た本文は全部落とすので、本文が複数要るクレート
// (`Apache-2.0 AND MIT` など) を足すときは、形を広げてから足す。
// 版まで書くのは、新しい版で上流が条文を同梱したり著作権者を変えたりしても、古い条文を黙って当てないため。
// 表に無い版が現れたら生成を止めるので、その版の条文を確かめてから版を足す。
const OVERRIDES = {
	'block2@0.6.2': { id: 'MIT', file: 'objc2.txt' },
	'objc2@0.6.5': { id: 'MIT', file: 'objc2.txt' },
	'objc2-encode@4.1.0': { id: 'MIT', file: 'objc2.txt' },
	'objc2-foundation@0.3.2': { id: 'MIT', file: 'objc2.txt' },
	'objc2-app-kit@0.3.2': { id: 'MIT', file: 'objc2.txt' },
	'objc-sys@0.3.5': { id: 'MIT', file: 'objc2-0.5.txt' },
	'objc2@0.5.3': { id: 'MIT', file: 'objc2-0.5.txt' },
	'objc2-app-kit@0.2.2': { id: 'MIT', file: 'objc2-0.5.txt' },
	'objc2-foundation@0.2.2': { id: 'MIT', file: 'objc2-0.5.txt' },
	'harfrust@0.5.2': { id: 'MIT', file: 'harfrust.txt' },
	'harfrust@0.12.0': { id: 'MIT', file: 'harfrust.txt' },
	'rust-i18n-support@4.2.4': { id: 'MIT', file: 'rust-i18n.txt' },
	'seahash@4.1.0': { id: 'MIT', file: 'seahash.txt' },
	'taffy@0.16.1': { id: 'MIT', file: 'taffy.txt' },
	'zed-xim-ctext@0.3.0': { id: 'MIT', file: 'xim-rs.txt' },
	'zed-xim-parser@0.3.0': { id: 'MIT', file: 'xim-rs.txt' }
};
const OVERRIDDEN_NAMES = new Set(Object.keys(OVERRIDES).map((key) => key.replace(/@[^@]+$/, '')));

// cargo-about が内部で呼ぶ `cargo metadata` は、どのプラットフォーム向けの依存も手元に要求する。
// Windows でビルドしただけのレジストリには Linux 向けの ksni などが無く、`--frozen` のまま
// 取りに行って落ちる。取るのは lockfile が指すものだけなので、先に取っても結果は変わらない。
execFileSync('cargo', ['fetch', '--locked', '--manifest-path', MANIFEST], { stdio: 'inherit' });

// 生成そのものは `--frozen` (= `--locked --offline`) でネットを見ず、手元のレジストリだけから作る。
// ネットワークを見ると、結果が環境で変わりうるため。
//
// 出力は標準出力ではなく `-o` で受ける。cargo-about は先祖のプロセスに PowerShell がいると
// 標準出力への書き出しを拒み、`-o` を使うよう促して終わる (cargo-about の `is_powershell_parent`)。
// 間に node や just が挟まっていても親を遡って引っかかるので、どの OS でも `-o` を使う。
const workDir = mkdtempSync(join(tmpdir(), 'mawok-licenses-'));
let about;
try {
	const aboutJson = join(workDir, 'about.json');
	const args = ['about', 'generate', '--format', 'json', '--frozen', '-o', aboutJson];
	args.push('--manifest-path', MANIFEST, '-c', ABOUT_CONFIG);
	execFileSync('cargo', args, { stdio: 'inherit' });
	about = JSON.parse(readFileSync(aboutJson, 'utf8'));
} finally {
	// 後始末の失敗で、本来のエラーを覆い隠さない。Windows では子プロセスが書いた直後の削除が
	// EPERM・EBUSY で落ちることがある (ウイルス対策の走査やハンドルの解放待ち) ので、少し待って繰り返す。
	try {
		rmSync(workDir, {
			recursive: true,
			force: true,
			maxRetries: 3,
			retryDelay: 100
		});
	} catch {
		// 消せなくても OS の一時領域なので放っておく。
	}
}

/** @type {Map<string, import('./license-display.mjs').ExtractedPackage>} */
const extracted = new Map();
for (const { package: crate } of about.crates) {
	extracted.set(`${crate.name}@${crate.version}`, {
		name: crate.name,
		version: crate.version,
		license: crate.license ?? '',
		repository: httpOrNull(crate.repository),
		texts: []
	});
}
for (const license of about.licenses) {
	for (const { crate } of license.used_by) {
		const pkg = extracted.get(`${crate.name}@${crate.version}`);
		if (!pkg) throw new Error(`${crate.name}@${crate.version} が crates に無い`);
		pkg.texts.push({ id: license.id, name: license.name, text: license.text });
	}
}

const licenseNames = new Map(about.licenses.map((license) => [license.id, license.name]));
for (const [key, { id, file }] of Object.entries(OVERRIDES)) {
	const pkg = extracted.get(key);
	// 表は PC 版のクレートを全部挙げている。スマホ版に入らないものは飛ばす。
	if (!pkg && APP !== 'app') continue;
	// 差し替え先が一覧から消えていたら、表を古いまま残さない。
	if (!pkg) throw new Error(`OVERRIDES の ${key} が一覧に無い`);
	// Windows の checkout で CRLF になっても、生成物が OS で変わらないよう LF に揃える。
	const text = readFileSync(join(TEXTS_DIR, file), 'utf8').replace(/\r\n/g, '\n');
	pkg.texts = [{ id, name: licenseNames.get(id) ?? id, text }];
}
for (const [key, pkg] of extracted) {
	if (OVERRIDDEN_NAMES.has(pkg.name) && !(key in OVERRIDES)) {
		throw new Error(`${key} の条文を確かめて OVERRIDES に足す (表にあるのは別の版)`);
	}
}

// 表示するのは、配る実行ファイルに実際にリンクされるクレートだけ。cargo-about はビルドのときにだけ動く
// proc-macro とその依存 (syn・serde_derive など) も数えるが、それらは配らない。
// リンクされるのに cargo-about の一覧に無いものがあれば、数え漏れなので止める。
const linked = linkedCrates();
const missing = [...linked].filter((key) => !extracted.has(key));
if (missing.length > 0) {
	throw new Error(`リンクされるのに一覧に無いクレートがある: ${missing.join(', ')}`);
}
const display = buildLicenseDisplay(
	[...extracted.values()].filter((pkg) => linked.has(`${pkg.name}@${pkg.version}`))
);

mkdirSync(dirname(OUTPUT), { recursive: true });
writeFileSync(OUTPUT, JSON.stringify(display, null, '\t') + '\n');
mkdirSync(dirname(STAMP), { recursive: true });
writeFileSync(STAMP, computeStamp(aboutVersion) + '\n');

/**
 * 今の入力と結果から取った印。cargo-about の版も入れる (版が変わると抽出の結果が変わりうるため)。
 * @param {string} aboutVersion
 */
function computeStamp(aboutVersion) {
	const hash = createHash('sha256');
	hash.update(aboutVersion.trim());
	hash.update('\0');
	// 差し替えの本文は .txt だけ。.DS_Store のような手元にだけあるファイルで、印が変わらないようにする。
	const texts = readdirSync(TEXTS_DIR)
		.filter((name) => name.endsWith('.txt'))
		.sort()
		.map((name) => join(TEXTS_DIR, name));
	for (const file of [...INPUTS, ...texts, OUTPUT]) {
		// checkout の設定で改行が CRLF になっていても、同じ印になるようにする。
		hash.update(readFileSync(file, 'utf8').replaceAll('\r\n', '\n'));
		hash.update('\0');
	}
	return hash.digest('hex');
}

/** 前に作ったときの印。無ければ `null`。 */
function readStamp() {
	try {
		return readFileSync(STAMP, 'utf8').trim();
	} catch (err) {
		if (/** @type {NodeJS.ErrnoException} */ (err).code === 'ENOENT') return null;
		throw err;
	}
}

/**
 * about.toml の `targets` のどれかで、実際にリンクされるクレート (`名前@版`)。
 * `cargo tree` で、通常の依存だけを、proc-macro を除いて辿る。手元のレジストリだけを見る。
 */
function linkedCrates() {
	const config = readFileSync(ABOUT_CONFIG, 'utf8');
	const targets = [
		...(config.match(/^targets\s*=\s*\[([^\]]*)\]/m)?.[1] ?? '').matchAll(/"([^"]+)"/g)
	].map((m) => m[1]);
	if (targets.length === 0) throw new Error(`${ABOUT_CONFIG} の targets を読めない`);
	const keys = new Set();
	for (const target of targets) {
		const args = ['tree', '--manifest-path', MANIFEST, '--locked', '--offline', '--target', target];
		args.push('-e', 'normal,no-proc-macro', '--prefix', 'none', '--format', '{p}');
		const out = execFileSync('cargo', args, { encoding: 'utf8' });
		for (const line of out.split(/\r?\n/)) {
			const m = line.match(/^(\S+) v(\S+)(.*)$/);
			if (!m) continue;
			// Mawok 自身のようにパスで参照するパッケージ (`(/…)`・`(C:\…)`・UNC の `(\\server\…)`・`(\\?\C:\…)`) は除く。
			// vendor/ に置いた差し替え (vendor/xim-ctext/README.md) は他者のクレートなので残す。
			const isPath = /\((?:[A-Za-z]:\\|\\\\|\/)/.test(m[3]);
			if (isPath && !/[\\/]vendor[\\/]/.test(m[3])) continue;
			keys.add(`${m[1]}@${m[2]}`);
		}
	}
	return keys;
}

/** @param {unknown} url */
function httpOrNull(url) {
	// 画面はリンクにするので、URL でないものは出さない。
	// 末尾の `.git` はリポジトリの取得用の書き方なので、ブラウザーで開くページの URL にする。
	return typeof url === 'string' && /^https?:\/\//.test(url) ? url.replace(/\.git$/, '') : null;
}
