import { ATTEMPT_ENV } from './failure-record.mjs';

// テストファイルごとの時間の内訳。どこを短くすればよいかを、普段の実行の出力から読めるようにする

/** 外のコマンドにかかった時間。呼んだ関数の名前ごとの { count, ms } */
const calls = new Map();
let slept = 0;

/** 今の呼び出しの元をたどり、`skip` に無い最初の関数の名前を返す。テストのファイルまで名前が無ければ `(テスト)` */
function callerName(skip) {
	for (const line of new Error().stack.split('\n').slice(2)) {
		const name = line.match(/^\s*at (?:async )?(\S+) \(/)?.[1];
		if (line.includes('.test.mjs')) return '(テスト)';
		// 待ちに渡した無名の関数は `waitFor.timeout` のように出る
		if (name !== undefined && !skip.includes(name.split('.')[0])) return name;
	}
	return '(テスト)';
}

/** `run()` の時間を、呼び出しの元の関数の名前で足す。`skip` は、元として数えない間の関数の名前 */
export async function timed(skip, run) {
	const name = callerName(['timed', 'waitFor', 'expectStays', ...skip]);
	const start = performance.now();
	try {
		return await run();
	} finally {
		const total = calls.get(name) ?? { count: 0, ms: 0 };
		calls.set(name, { count: total.count + 1, ms: total.ms + performance.now() - start });
	}
}

/** 固定の待ちと、待ちの間隔の時間を足す */
export function addSleep(ms) {
	slept += ms;
}

const seconds = (ms) => `${(ms / 1000).toFixed(1)}秒`;

/** 内訳の1行。時間の長い順に8つまで名前を出す。何も測っていなければ null */
function timingsLine() {
	const sorted = [...calls].sort(([, a], [, b]) => b.ms - a.ms);
	const total = { count: 0, ms: 0 };
	for (const [, { count, ms }] of sorted) {
		total.count += count;
		total.ms += ms;
	}
	if (slept === 0 && total.count === 0) return null;
	const line = `[e2e] 時間の内訳: 待ち ${seconds(slept)}`;
	if (total.count === 0) return line;
	const top = sorted.slice(0, 8).map(([name, c]) => `${name} ${c.count}回 ${seconds(c.ms)}`);
	return `${line}・操作と読み取り ${total.count}回 ${seconds(total.ms)}（${top.join('、')}）`;
}

// 入口のプロセスでは出さない
if (process.env[ATTEMPT_ENV] !== undefined) {
	process.once('exit', () => {
		const line = timingsLine();
		if (line !== null) console.log(line);
	});
}
