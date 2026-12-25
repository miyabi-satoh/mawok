// テキストウィンドウの背景が、決めた濃さで背後と混ざっているかを、画面を撮った3枚 (PNG) の画素で見る。
// 3枚は、同じ画面で、不透明で出したところ・透かして出したところ・隠したところ。
// 窓の位置は使わず、不透明で出したときに変わった画素のうち、いちばん多い色 (窓の背景) の所を比べる。
// OS の API や窓の一覧では、透けて見えているかは分からないため
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { fileURLToPath } from 'node:url';
import zlib from 'node:zlib';
import { sleep } from './wait.mjs';

/** 透かすときの設定の不透明度 (%) */
export const OPACITY = 40;

/** PNG を読み、画素を RGB で返す。画面を撮る道具が書く形 (8 ビットの RGB・RGBA、インターレースなし) だけを受ける */
function readPng(file) {
	const data = fs.readFileSync(file);
	let width, height, channels;
	const parts = [];
	for (let at = 8; at < data.length;) {
		const length = data.readUInt32BE(at);
		const type = data.toString('latin1', at + 4, at + 8);
		const body = data.subarray(at + 8, at + 8 + length);
		if (type === 'IHDR') {
			width = body.readUInt32BE(0);
			height = body.readUInt32BE(4);
			channels = { 2: 3, 6: 4 }[body[9]];
			if (body[8] !== 8 || !channels || body[12] !== 0) {
				throw new Error(
					`読めない形の PNG です: ${file} (ビット ${body[8]}・色 ${body[9]}・${body[12]})`
				);
			}
		} else if (type === 'IDAT') parts.push(body);
		at += length + 12;
	}
	const raw = zlib.inflateSync(Buffer.concat(parts));
	const stride = width * channels;
	const lines = Buffer.alloc(stride * height);
	for (let y = 0; y < height; y++) {
		const filter = raw[y * (stride + 1)];
		for (let x = 0; x < stride; x++) {
			const at = y * stride + x;
			const a = x >= channels ? lines[at - channels] : 0;
			const b = y > 0 ? lines[at - stride] : 0;
			const c = x >= channels && y > 0 ? lines[at - stride - channels] : 0;
			let add = 0;
			if (filter === 1) add = a;
			else if (filter === 2) add = b;
			else if (filter === 3) add = (a + b) >> 1;
			else if (filter === 4) {
				const p = a + b - c;
				const [pa, pb, pc] = [Math.abs(p - a), Math.abs(p - b), Math.abs(p - c)];
				add = pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
			}
			lines[at] = raw[y * (stride + 1) + 1 + x] + add;
		}
	}
	return {
		width,
		height,
		rgb: (index) => [0, 1, 2].map((channel) => lines[index * channels + channel])
	};
}

/** 1色の差 (0〜255)。画面の色の変換の丸めを吸収する幅 */
const TOLERANCE = 8;
/** 背後と窓の背景が、これより近い所は、透けたかを見分けられないので数えない */
const MIN_CONTRAST = 40;
/** 見分けられる画素がこれより少なければ、窓が出ていないか、背後が窓と同じ色とみなす */
const MIN_PIXELS = 10_000;

/**
 * 背景の所の画素のうち、`opacity` (0〜1) で背後と混ざっている割合と、不透明のままの割合を返す
 * @param {{ opaque: string, transparent: string, hidden: string }} files
 */
function measureTransparency({ opaque, transparent, hidden }, opacity) {
	const [shown, seeThrough, behind] = [opaque, transparent, hidden].map(readPng);
	for (const image of [seeThrough, behind]) {
		assert.deepEqual([image.width, image.height], [shown.width, shown.height], '画面の大きさ');
	}
	const total = shown.width * shown.height;
	const far = (a, b) => a.some((value, i) => Math.abs(value - b[i]) > MIN_CONTRAST);
	const near = (a, b) => a.every((value, i) => Math.abs(value - b[i]) <= TOLERANCE);
	const counts = new Map();
	for (let i = 0; i < total; i++) {
		const color = shown.rgb(i);
		if (!far(color, behind.rgb(i))) continue;
		const key = color.join();
		counts.set(key, (counts.get(key) ?? 0) + 1);
	}
	const [background = '', pixels = 0] = [...counts].sort((a, b) => b[1] - a[1])[0] ?? [];
	assert.ok(pixels >= MIN_PIXELS, `窓の背景を背後と見分けられない (${background}: ${pixels} 画素)`);
	const color = background.split(',').map(Number);
	let blended = 0;
	let solid = 0;
	for (let i = 0; i < total; i++) {
		if (shown.rgb(i).join() !== background) continue;
		const under = behind.rgb(i);
		if (!far(color, under)) continue;
		const now = seeThrough.rgb(i);
		const expected = color.map((value, c) => value * opacity + under[c] * (1 - opacity));
		if (near(now, expected)) blended++;
		if (near(now, color)) solid++;
	}
	return { pixels, blended: blended / pixels, solid: solid / pixels };
}

/** 窓の背景が `opacity` (0〜1) で背後と混ざっていることを見る */
function assertTransparent(files, opacity) {
	const result = measureTransparency(files, opacity);
	// 文字・ボタン・点滅するカーソルの分は混ざらないが、数えているのは不透明のときに背景の色だった所だけなので、わずか
	assert.ok(
		result.blended > 0.9,
		`背景が ${opacity} の濃さで背後と混ざっていない: ${JSON.stringify(result)}`
	);
}

/** `transparent` の1枚も不透明のままであることを見る */
function assertOpaque(files) {
	const result = measureTransparency(files, 1);
	assert.ok(result.solid > 0.9, `背景が不透明でない: ${JSON.stringify(result)}`);
}

/** 窓の出し入れの動きが終わるのを待ってから `shoot` で撮る */
const settled = (shoot) => async (name) => {
	await sleep(1000);
	return shoot(name);
};

/**
 * ライトで不透明に出しているテキストウィンドウの不透明度を `OPACITY` に下げると背後が透け、100% にすると不透明に戻ることを見る。
 * `shoot(名前)` は画面を撮って PNG の場所を返し、`setTransparent(透かすか)` は不透明度の設定を替え、読み直されるまで待つ
 */
export async function checkOpacityChange({ shoot: capture, setTransparent, hideDraft }) {
	const shoot = settled(capture);
	const opaque = await shoot('light-opaque');
	await setTransparent(true);
	const transparent = await shoot('light-transparent');
	await setTransparent(false);
	const back = await shoot('light-back');
	await hideDraft();
	const hidden = await shoot('light-hidden');
	assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
	assertOpaque({ opaque, transparent: back, hidden });
}

/** 透かす設定で、ダークで出したテキストウィンドウが、初めから透けていることを見る (引数は `checkOpacityChange` と同じ) */
export async function checkInitiallyTransparent({ shoot: capture, setTransparent, hideDraft }) {
	const shoot = settled(capture);
	const transparent = await shoot('dark-transparent');
	await setTransparent(false);
	const opaque = await shoot('dark-opaque');
	await hideDraft();
	const hidden = await shoot('dark-hidden');
	assertTransparent({ opaque, transparent, hidden }, OPACITY / 100);
}

// Linux の確認は、画面を VM の外から撮るので、外のスクリプト (scripts/linux-vm-check.sh) が撮った3枚を渡して呼ぶ。
// 引数: <不透明> <透過> <隠したところ> <濃さ (%)>
if (process.argv[1] === fileURLToPath(import.meta.url)) {
	const [opaque, transparent, hidden, percent] = process.argv.slice(2);
	assertTransparent({ opaque, transparent, hidden }, Number(percent) / 100);
	console.log(`背景が ${percent}% の濃さで背後と混ざっている`);
}
