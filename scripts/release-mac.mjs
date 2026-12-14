// Mac 版の配布用のビルドを作る (→ docs/platform.md「Mac 版の配布」)。
// `just release-mac`: ユニバーサル版を Developer ID で署名・公証し、DMG を src-tauri/target/release-mac/<版>/ に置く。
// `just release-mas`: ユニバーサル版を Mac App Store 向けに署名して pkg にし、App Store Connect に上げる。

import { execFileSync } from 'node:child_process';
import {
	copyFileSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { parseArgs } from 'node:util';

// 証明書とプロファイルの Team ID (developer.apple.com/account の Membership details)
const TEAM_ID = 'V6W6CVP93A';
// アプリ用パスワードはどのアプリでも使えるので、項目をアプリ間で共有する (weblav と同じ項目)
const APPLE_PASSWORD_SERVICE = 'com.amiiby.apple-app-password';
const TARGET = 'universal-apple-darwin';
const BUNDLE_DIR = `src-tauri/target/${TARGET}/release/bundle`;
// Store の外の版と Store の版を、同じ版でも互いに消さないよう分けて置く
const OUT_ROOT = 'src-tauri/target/release-mac';
const APP_STORE_OUT_ROOT = 'src-tauri/target/release-mas';

function run(command, args, options = {}) {
	execFileSync(command, args, { stdio: 'inherit', ...options });
}

function read(command, args, options = {}) {
	return execFileSync(command, args, { encoding: 'utf8', ...options }).trim();
}

function fail(message) {
	console.error(message);
	process.exit(1);
}

function tauriConfig() {
	return JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));
}

function appVersion() {
	return tauriConfig().version;
}

/**
 * 配る版の CFBundleVersion。作成した時刻 (UTC) を `<年月日>.<時分>` にする (2026-12-14 09:05 なら `20261214.905`)。
 * App Store Connect は、バージョンをまたいでも前に上げたどのビルドより大きいビルド番号しか受け付けない (Apple の TN2420)。
 * バージョンと同じ値では、main から新しいバージョンを上げた後に release/<バージョン> から直しを上げると小さくなる
 * (→ docs/platform.md「Mac 版の配布」)。
 * ADR: 1つの数にすると 32 ビットに収まらないので、Apple が認める「.」区切り (3つまで・18 字まで) で2つに分ける。weblav と同じ形
 */
function releaseBuildNumber(now = new Date()) {
	const date = now.getUTCFullYear() * 10000 + (now.getUTCMonth() + 1) * 100 + now.getUTCDate();
	const time = now.getUTCHours() * 100 + now.getUTCMinutes();
	return `${date}.${time}`;
}

// ビルドした .app の CFBundleVersion が、渡したビルド番号になっているかを確かめる
function checkBundleVersion(app, buildNumber) {
	const actual = read('/usr/libexec/PlistBuddy', [
		'-c',
		'Print :CFBundleVersion',
		join(app, 'Contents/Info.plist')
	]);
	if (actual !== buildNumber) {
		fail(`CFBundleVersion が ${actual} です (${buildNumber} のはずです)`);
	}
}

// 登録してある Apple Account (同じ service の項目のアカウント)。dump-keychain は値を出さず、属性だけを読む
function appleAccounts() {
	let dump;
	try {
		// 項目の多いキーチェーンでは、出力が既定の上限 (1 MB) を超える
		dump = read('security', ['dump-keychain'], {
			stdio: ['ignore', 'pipe', 'pipe'],
			maxBuffer: 64 * 1024 * 1024
		});
	} catch (error) {
		fail(`キーチェーンを読めません: ${String(error.stderr ?? '').trim() || error.message}`);
	}
	return dump
		.split(/^keychain: /m)
		.filter(
			(block) =>
				/^class: "genp"/m.test(block) && block.includes(`"svce"<blob>="${APPLE_PASSWORD_SERVICE}"`)
		)
		.map((block) => /^\s*"acct"<blob>="([^"]*)"/m.exec(block)?.[1])
		.filter(Boolean);
}

async function storeCredentials() {
	if (!process.stdin.isTTY) fail('認証情報の登録は端末から実行してください');
	const prompt = createInterface({ input: process.stdin, output: process.stdout });
	let appleId;
	try {
		appleId = (await prompt.question('Apple Account のメールアドレス: ')).trim();
	} finally {
		prompt.close();
	}
	if (!appleId) fail('Apple Account のメールアドレスを入力してください');
	// 新しい項目を入れてから古い項目を消す。パスワードの入力を取りやめても、前の登録が残るように。
	// -w を最後に置くと、security が値を伏せて聞く (コマンドラインに載せない)
	run('security', [
		'add-generic-password',
		'-U',
		'-s',
		APPLE_PASSWORD_SERVICE,
		'-a',
		appleId,
		'-w'
	]);
	for (const account of appleAccounts().filter((account) => account !== appleId)) {
		run('security', ['delete-generic-password', '-s', APPLE_PASSWORD_SERVICE, '-a', account]);
	}
}

// ADR: altool の -p @keychain: に直に読ませると、項目を作った security にだけ読む許可があるので許可のダイアログが出る。
// security で読んで、環境変数で渡す
function readCredentials() {
	const accounts = appleAccounts();
	if (accounts.length !== 1) {
		fail(
			accounts.length === 0
				? 'Apple Account の認証情報がキーチェーンにありません。just mac-credentials を実行してください'
				: 'Apple Account の認証情報がキーチェーンに複数あります。just mac-credentials で登録し直してください'
		);
	}
	const [appleId] = accounts;
	try {
		const password = read(
			'security',
			['find-generic-password', '-s', APPLE_PASSWORD_SERVICE, '-a', appleId, '-w'],
			{ stdio: ['ignore', 'pipe', 'pipe'] }
		);
		return { appleId, password };
	} catch (error) {
		// キーチェーンがロックされている・読むのを断ったときも、理由が分かるよう security の出力を添える
		fail(
			`アプリ用パスワードをキーチェーンから読めません: ${String(error.stderr ?? '').trim() || 'security が失敗しました'}`
		);
	}
}

// キーチェーンにある証明書の名前。インストーラーの証明書はコード署名の用途に出ないので、policy で分ける
function identity(prefixes, policy) {
	const identities = read('security', ['find-identity', '-v', ...(policy ? ['-p', policy] : [])]);
	for (const prefix of prefixes) {
		const match = new RegExp(`"(${prefix}: [^"]+\\(${TEAM_ID}\\))"`).exec(identities);
		if (match) {
			return match[1];
		}
	}
	fail(
		`キーチェーンに ${prefixes[0]} の証明書がありません。要るものと作り方は docs/platform.md「Mac 版の配布」にあります`
	);
}

function addRustTargets() {
	const installed = read('rustup', ['target', 'list', '--installed']).split('\n');
	const missing = ['aarch64-apple-darwin', 'x86_64-apple-darwin'].filter(
		(target) => !installed.includes(target)
	);
	if (missing.length > 0) {
		run('rustup', ['target', 'add', ...missing]);
	}
}

function checkUniversal(app) {
	const archs = read('lipo', ['-archs', join(app, 'Contents/MacOS/mawok')]).split(' ');
	if (!archs.includes('x86_64') || !archs.includes('arm64')) {
		fail(`ユニバーサル版になっていません (${archs.join(' ')})`);
	}
}

function freshOutDir(root, version) {
	const outDir = join(root, version);
	rmSync(outDir, { recursive: true, force: true });
	mkdirSync(outDir, { recursive: true });
	return outDir;
}

async function buildDeveloperId() {
	const { appleId, password } = readCredentials();
	const version = appVersion();
	const buildNumber = releaseBuildNumber();
	const signing = identity(['Developer ID Application'], 'codesigning');
	addRustTargets();
	// 出力先は、ビルドと確認が通ってから作り直す (失敗しても、前に作った同じ版の DMG を消さない)
	const configDir = mkdtempSync(join(tmpdir(), 'mawok-release-'));
	const config = join(configDir, 'tauri.release.conf.json');
	writeFileSync(config, JSON.stringify({ bundle: { macOS: { bundleVersion: buildNumber } } }));

	const env = {
		...process.env,
		// DMG のアイコンの並びを整える Finder の操作を飛ばす (just bundle と同じ)
		CI: 'true',
		APPLE_SIGNING_IDENTITY: signing,
		APPLE_ID: appleId,
		APPLE_TEAM_ID: TEAM_ID,
		APPLE_PASSWORD: password
	};

	console.log(`Mawok ${version} (${buildNumber}) を ${signing} で作ります`);
	try {
		run('pnpm', ['tauri', 'build', '--target', TARGET, '--config', config], { env });
	} finally {
		rmSync(configDir, { recursive: true, force: true });
	}

	const app = join(BUNDLE_DIR, 'macos', 'Mawok.app');
	checkUniversal(app);
	checkBundleVersion(app, buildNumber);
	// 公証の結果が .app に綴じてあり、Gatekeeper が通すことを確かめる。Tauri は APPLE_* が欠けると公証を飛ばすだけで止まらない
	run('xcrun', ['stapler', 'validate', app]);
	// FIX: /usr/sbin が PATH に無い端末 (hc の端末など) でも実行できるようにする
	run('/usr/sbin/spctl', ['--assess', '--type', 'execute', '--verbose=2', app]);

	const dmg = `Mawok_${version}_universal.dmg`;
	const builtDmg = join(BUNDLE_DIR, 'dmg', dmg);
	if (!existsSync(builtDmg)) fail(`${builtDmg} がありません`);
	const outDir = freshOutDir(OUT_ROOT, version);
	copyFileSync(builtDmg, join(outDir, dmg));
	console.log(`\n${join(outDir, dmg)} に置きました。`);
}

// 別の App ID やチームのプロファイルだと、上げた後に断られて版番号を1つ無駄にするので、ビルドの前に確かめる
function checkProfile(profile, bundleId) {
	const plist = execFileSync('security', ['cms', '-D', '-i', profile]);
	const appId = execFileSync(
		'/usr/libexec/PlistBuddy',
		['-c', 'Print :Entitlements:com.apple.application-identifier', '/dev/stdin'],
		{ input: plist, encoding: 'utf8' }
	).trim();
	if (appId !== `${TEAM_ID}.${bundleId}`) {
		fail(
			`プロビジョニングプロファイルの App ID が ${appId} です (${TEAM_ID}.${bundleId} のものが要ります)`
		);
	}
}

// upload: false は上げずに pkg までを作る (同じ版は2度上げられないので、作り方を変えたときに上げ直さずに試す)
async function buildAppStore({ upload }) {
	// ビルドの後でなく前に読む。無いと分かるのが、数分のビルドの後にならないため
	const credentials = upload ? readCredentials() : undefined;
	const version = appVersion();
	const buildNumber = releaseBuildNumber();
	const bundleId = tauriConfig().identifier;
	const signing = identity(['Apple Distribution'], 'codesigning');
	// Mac Installer Distribution は、キーチェーンでは古い名前で出ることがある
	const installer = identity(['Mac Installer Distribution', '3rd Party Mac Developer Installer']);
	const profile = process.env.APPLE_PROVISIONING_PROFILE;
	if (!profile || !existsSync(profile)) {
		fail(
			'APPLE_PROVISIONING_PROFILE に、Mac App Store Connect のプロビジョニングプロファイルのパスを入れてください'
		);
	}
	checkProfile(profile, bundleId);
	addRustTargets();
	const outDir = freshOutDir(APP_STORE_OUT_ROOT, version);

	// プロファイルと結ぶ権限は、プロファイルを埋め込まない版 (just bundle・Developer ID) に付けると起動できないので、
	// Store の版のときだけ、ほかの版と同じ権限に足して使う
	const entitlements = resolve(outDir, 'Entitlements.plist');
	copyFileSync('src-tauri/Entitlements.plist', entitlements);
	// plutil は鍵の名前の「.」を階層の区切りと読むので、「:」で区切る PlistBuddy で足す
	run('/usr/libexec/PlistBuddy', [
		'-c',
		`Add :com.apple.application-identifier string ${TEAM_ID}.${bundleId}`,
		'-c',
		`Add :com.apple.developer.team-identifier string ${TEAM_ID}`,
		entitlements
	]);

	// Store の版だけの設定。分類は Store が求める Info.plist の項目になる (ほかの版では Linux のメニューの分類なども変わる)。
	// プロファイルは公開しないリポジトリの外に置くので、パスはここで埋める
	const config = join(outDir, 'tauri.appstore.conf.json');
	writeFileSync(
		config,
		JSON.stringify({
			bundle: {
				category: 'Productivity',
				macOS: {
					bundleVersion: buildNumber,
					signingIdentity: signing,
					entitlements,
					files: { 'embedded.provisionprofile': resolve(profile) }
				}
			}
		})
	);

	// APPLE_ID・APPLE_API_KEY などで Tauri が公証を始め、APPLE_CERTIFICATE などで別の証明書を使うので、APPLE_* はビルドに渡さない
	const env = Object.fromEntries(
		Object.entries(process.env).filter(([key]) => !key.startsWith('APPLE_'))
	);
	console.log(`Mawok ${version} (${buildNumber}) を ${signing} で作ります`);
	run('pnpm', ['tauri', 'build', '--target', TARGET, '--bundles', 'app', '--config', config], {
		env
	});

	const app = join(BUNDLE_DIR, 'macos', 'Mawok.app');
	checkUniversal(app);
	checkBundleVersion(app, buildNumber);
	const signed = read('codesign', ['-d', '--entitlements', '-', '--xml', app]);
	if (
		!signed.includes('com.apple.application-identifier') ||
		!signed.includes('com.apple.developer.team-identifier')
	) {
		fail('App Store 向けの権限で署名されていません');
	}
	if (!existsSync(join(app, 'Contents/embedded.provisionprofile'))) {
		fail('プロビジョニングプロファイルが埋め込まれていません');
	}
	run('codesign', ['--verify', '--strict', '--deep', app]);

	const pkg = join(outDir, `Mawok_${version}_universal.pkg`);
	run('xcrun', ['productbuild', '--sign', installer, '--component', app, '/Applications', pkg]);
	// FIX: spctl と同じく /usr/sbin が PATH に無い端末でも実行できるようにする
	run('/usr/sbin/pkgutil', ['--check-signature', pkg]);
	if (!credentials) {
		console.log(`\n${pkg} に置きました (上げていません)。`);
		return;
	}

	run(
		'xcrun',
		[
			'altool',
			'--upload-app',
			'-f',
			pkg,
			'-t',
			'macos',
			'-u',
			credentials.appleId,
			'-p',
			'@env:APPLE_PASSWORD'
		],
		{ env: { ...process.env, APPLE_PASSWORD: credentials.password } }
	);
	console.log(`\n${pkg} を App Store Connect に上げました。処理が済むと TestFlight に出ます。`);
}

// 打ち間違えた引数を黙って捨てると、試すつもりで上げてしまうので止める
let options;
try {
	({ values: options } = parseArgs({
		options: {
			'app-store': { type: 'boolean' },
			'no-upload': { type: 'boolean' },
			'store-credentials': { type: 'boolean' }
		},
		strict: true
	}));
} catch (error) {
	fail(error.message);
}
if (options['store-credentials'] && (options['app-store'] || options['no-upload'])) {
	fail('--store-credentials はほかのオプションと一緒に使えません');
}
if (options['no-upload'] && !options['app-store']) {
	fail('--no-upload は --app-store と一緒に使います');
}
if (options['store-credentials']) {
	await storeCredentials();
} else if (options['app-store']) {
	await buildAppStore({ upload: !options['no-upload'] });
} else {
	await buildDeveloperId();
}
