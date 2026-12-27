import { spawn } from 'node:child_process';

// JXA のスクリプトを、起動したままの `osascript` で動かす。
// ADR: スクリプトごとに `osascript` を起動すると、AppKit の読み込みと System Events への接続を毎回やり直し、確認の時間の多くがそれに消える

/** 起動したままの `osascript` の中身。1行に1つの依頼 (`{ script, args }`) を読み、結果を1行で返す */
const SERVER = `
ObjC.import('Foundation');
ObjC.import('AppKit');
// スクリプトに渡す ObjC。読み込み済みのフレームワークでも import は1回に 0.2 秒ほどかかるので、同じものは2回目から飛ばす
const done = new Set();
const once = (name) => (...given) => {
	const key = name + JSON.stringify(given);
	if (done.has(key)) return;
	ObjC[name](...given);
	done.add(key);
};
const bridge = { import: once('import'), bindFunction: once('bindFunction') };
for (const name of ['unwrap', 'deepUnwrap', 'wrap', 'castRefToObject', 'castObjectToRef'])
	bridge[name] = (...given) => ObjC[name](...given);
function run() {
	const input = $.NSFileHandle.fileHandleWithStandardInput;
	const output = $.NSFileHandle.fileHandleWithStandardOutput;
	let buffer = '';
	// 一度読んで、通知を受け始めさせる
	$.NSWorkspace.sharedWorkspace.frontmostApplication;
	for (;;) {
		const end = buffer.indexOf('\\n');
		if (end === -1) {
			const data = input.availableData;
			if (data.length == 0) return;
			// 依頼は ASCII だけで届くので、どこで切れて届いても1文字ずつ読める
			buffer += ObjC.unwrap($.NSString.alloc.initWithDataEncoding(data, $.NSASCIIStringEncoding));
			continue;
		}
		const line = buffer.slice(0, end);
		buffer = buffer.slice(end + 1);
		let reply;
		try {
			// NSWorkspace の前面のアプリと起動中のアプリの一覧は、run loop を回したときに新しくなる
			$.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(0.02));
			const { script, args } = JSON.parse(line);
			reply = { result: new Function('ObjC', script + '\\nreturn run;')(bridge)([args]) };
		} catch (e) {
			reply = { error: String(e) + (e.errorNumber === undefined ? '' : ' (' + e.errorNumber + ')') };
		}
		output.writeData($(JSON.stringify(reply) + '\\n').dataUsingEncoding($.NSUTF8StringEncoding));
	}
}`;

/** ASCII だけの JSON の1行にする */
function toLine(value) {
	const escaped = JSON.stringify(value).replace(
		/[\u007f-\uffff]/g,
		(c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`
	);
	return `${escaped}\n`;
}

/** 依頼を待っている `osascript` */
const idle = [];

function start() {
	const child = spawn('osascript', ['-l', 'JavaScript', '-e', SERVER], {
		stdio: ['pipe', 'pipe', 'pipe']
	});
	const started = { child, stdout: '', stderr: '', pending: null, ended: false };
	const settle = (how, value) => {
		const { pending } = started;
		started.pending = null;
		pending?.[how](value);
	};
	const fail = (error) => {
		started.ended = true;
		settle('reject', error);
	};
	child.stdout.setEncoding('utf8').on('data', (chunk) => {
		started.stdout += chunk;
		const end = started.stdout.indexOf('\n');
		if (end === -1) return;
		const line = started.stdout.slice(0, end);
		started.stdout = started.stdout.slice(end + 1);
		settle('resolve', line);
	});
	child.stderr.setEncoding('utf8').on('data', (chunk) => {
		started.stderr = (started.stderr + chunk).slice(-4000);
	});
	// 終わったプロセスへの書き込みの失敗は、close の側で伝える
	child.stdin.on('error', () => {});
	child.once('error', fail);
	child.once('close', (code, signal) =>
		fail(new Error(`osascript が終わりました (${signal ?? code}): ${started.stderr.trim()}`))
	);
	// 使い終わった後に、テストのプロセスが終わるのを止めない。標準入力が閉じると、osascript も終わる
	for (const handle of [child, child.stdin, child.stdout, child.stderr]) handle.unref();
	return started;
}

/**
 * `run(argv)` を持つ JXA のスクリプトを動かし、`run` の戻り値 (文字列) を返す。`argv` は `args` の JSON 1つ。
 * 前の依頼が終わっていなければ、待たずに別の `osascript` で動かす (ボタンを押す依頼が、開いた窓が閉じるまで戻らないことがある)。
 * `timeout` ミリ秒を過ぎたら、その `osascript` を止めて、`killed` の付いたエラーで落とす
 */
export async function runScript(script, args, timeout) {
	let server = idle.pop();
	while (server?.ended) server = idle.pop();
	server ??= start();
	let timer;
	try {
		const line = await new Promise((resolve, reject) => {
			server.pending = { resolve, reject };
			timer = setTimeout(() => {
				server.pending = null;
				server.ended = true;
				server.child.kill('SIGKILL');
				const error = new Error(`osascript が ${timeout / 1000} 秒たっても戻りません`);
				reject(Object.assign(error, { killed: true }));
			}, timeout);
			server.child.stdin.write(toLine({ script, args: JSON.stringify(args) }));
		});
		idle.push(server);
		const reply = JSON.parse(line);
		if (reply.error !== undefined) throw new Error(`osascript: ${reply.error}`);
		return reply.result ?? '';
	} finally {
		clearTimeout(timer);
	}
}
