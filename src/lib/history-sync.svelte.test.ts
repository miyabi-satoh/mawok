import { describe, expect, it } from 'vitest';
import type { HistoryOp } from '#lib/bindings/HistoryOp.ts';
import { DraftHistory } from '#lib/history.svelte.ts';
import { DraftHistorySync, type DraftHistoryBackend } from '#lib/history-sync.ts';

// DraftHistory が runes を使うので、Chromium で動く client のテストに置く

function deferred<T>() {
	let resolve!: (value: T) => void;
	let reject!: (reason?: unknown) => void;
	const promise = new Promise<T>((res, rej) => {
		resolve = res;
		reject = rej;
	});
	return { promise, resolve, reject };
}

/** 読み込みは呼ぶたびに待たせ、テストから本文の一覧で解く（ピン留めはなし）。保存と削除はすぐ済み、呼ばれた内容を残す */
function fakeBackend() {
	const loads: ReturnType<typeof deferred<string[] | undefined>>[] = [];
	const saves: HistoryOp[][] = [];
	let clears = 0;
	const backend: DraftHistoryBackend = {
		load() {
			const load = deferred<string[] | undefined>();
			loads.push(load);
			return load.promise.then((texts) => texts && { texts, pinned: [] });
		},
		save(ops) {
			saves.push(ops);
			return Promise.resolve();
		},
		clear() {
			clears += 1;
			return Promise.resolve();
		}
	};
	return { backend, loads, saves, clears: () => clears };
}

/** 待っている then・finally を流しきる */
function settle() {
	return new Promise((resolve) => setTimeout(resolve));
}

function setup(size = 10) {
	const history = new DraftHistory(size);
	const fake = fakeBackend();
	const sync = new DraftHistorySync(history, fake.backend);
	return { history, sync, ...fake };
}

describe('DraftHistorySync', () => {
	it('初めの読み込みが済むまで保存を待たせ、済んだら流す', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		history.record('a');
		sync.save();
		await settle();
		expect(saves).toEqual([]);

		loads[0].resolve([]);
		await settle();
		expect(saves).toEqual([[{ kind: 'record', text: 'a' }]]);
	});

	it('読み込み前に覚えた履歴は、読み込んだ履歴があればそれと合わせて保存する', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		history.record('new');
		loads[0].resolve(['old']);
		await settle();
		expect(saves).toEqual([[{ kind: 'record', text: 'new' }]]);
	});

	it('読み込んだ履歴がなくても読み込み前の操作を保存する', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		history.record('new');
		loads[0].resolve([]);
		await settle();
		expect(saves).toEqual([[{ kind: 'record', text: 'new' }]]);
	});

	it('保存の失敗時は後から行った操作より前に戻す', async () => {
		const history = new DraftHistory(10);
		const first = deferred<unknown>();
		const saves: HistoryOp[][] = [];
		const backend: DraftHistoryBackend = {
			load: async () => ({ texts: [], pinned: [] }),
			clear: async () => {},
			save: (ops) => {
				saves.push(ops);
				return saves.length === 1 ? first.promise : Promise.resolve();
			}
		};
		const sync = new DraftHistorySync(history, backend);
		sync.start(10);
		await settle();
		history.record('a');
		sync.save();
		history.record('b');
		first.reject(new Error('save failed'));
		await settle();
		sync.save();
		await settle();
		expect(saves[1]).toEqual([
			{ kind: 'record', text: 'a' },
			{ kind: 'record', text: 'b' }
		]);
	});

	it('消した後に同じ本文を覚える操作を順に送る', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		loads[0].resolve(['a']);
		await settle();
		history.older('');
		history.delete();
		history.record('a');
		sync.save();
		await settle();
		expect(saves).toEqual([
			[
				{ kind: 'delete', text: 'a' },
				{ kind: 'record', text: 'a' }
			]
		]);
	});

	it('始めるのは一度だけ', async () => {
		const { sync, loads } = setup();
		sync.start(10);
		sync.start(10);
		expect(loads).toHaveLength(1);
	});

	it('件数が 0 で始めると、保存した履歴を消し、読み込まない', async () => {
		const { sync, loads, clears, saves } = setup(0);
		sync.start(0);
		await settle();
		expect(clears()).toBe(1);
		expect(loads).toHaveLength(0);
		// 読み込みを待たずに保存できる
		sync.save();
		await settle();
		expect(saves).toEqual([[]]);
	});

	it('読み込みの最中に履歴が替わった知らせが届いたら、読み込んだ後に読み直す', async () => {
		const { history, sync, loads } = setup();
		sync.start(10);
		sync.reload();
		expect(loads).toHaveLength(1);

		loads[0].resolve(['a']);
		await settle();
		expect(loads).toHaveLength(2);
		expect(history.isReloading).toBe(true);

		loads[1].resolve(['a', 'b']);
		await settle();
		expect(history.isReloading).toBe(false);
		expect(history.entries).toEqual(['a', 'b']);
	});

	it('読み直しの最中に知らせが届いたら、読み直した後にもう一度読み直す', async () => {
		const { sync, loads } = setup();
		sync.start(10);
		loads[0].resolve([]);
		await settle();

		sync.reload();
		sync.reload();
		expect(loads).toHaveLength(2);
		loads[1].resolve(['a']);
		await settle();
		expect(loads).toHaveLength(3);
	});

	it('読み直しの最中に頼まれた保存は、読み直した後に、その間に覚えた履歴を足して保存する', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		loads[0].resolve([]);
		await settle();

		sync.reload();
		history.record('local');
		sync.save();
		await settle();
		expect(saves).toEqual([]);

		loads[1].resolve(['remote']);
		await settle();
		expect(saves).toEqual([[{ kind: 'record', text: 'local' }]]);
	});

	it('読み込みの最中に履歴を消したら、その読み込みの結果は捨て、消した後の履歴を読み直す', async () => {
		const { history, sync, loads, saves } = setup();
		sync.start(10);
		history.record('a');
		sync.save();
		sync.cleared();
		loads[0].resolve(['old']);
		await settle();
		expect(history.entries).toEqual([]);
		// 消す前に頼まれた保存も流さない
		expect(saves).toEqual([]);
		// 消してもピン留めは残るので、消した後のファイルを読み直す
		loads[1].resolve(['pinned']);
		await settle();
		expect(history.entries).toEqual(['pinned']);
	});

	it('保存を待つ間に履歴を消したら、失敗した保存の操作を戻さない', async () => {
		const history = new DraftHistory(10);
		const failed = deferred<unknown>();
		const saves: HistoryOp[][] = [];
		const sync = new DraftHistorySync(history, {
			load: async () => ({ texts: [], pinned: [] }),
			clear: async () => {},
			save: (ops) => {
				saves.push(ops);
				return saves.length === 1 ? failed.promise : Promise.resolve();
			}
		});
		sync.start(10);
		await settle();
		history.record('a');
		sync.save();
		await settle();
		sync.cleared();
		failed.reject(new Error('busy'));
		await settle();
		history.record('b');
		sync.save();
		await settle();
		expect(saves.at(-1)).toEqual([{ kind: 'record', text: 'b' }]);
	});

	it('件数を変えて保存するのは、初めの読み込みが済んでから', async () => {
		const { history, sync, loads, saves } = setup();
		history.record('a');
		history.record('b');
		sync.resize(1);
		sync.start(1);
		await settle();
		expect(saves).toEqual([]);

		loads[0].resolve([]);
		await settle();
		expect(saves).toEqual([
			[
				{ kind: 'record', text: 'a' },
				{ kind: 'record', text: 'b' }
			]
		]);
		saves.length = 0;

		sync.resize(1);
		await settle();
		expect(saves).toEqual([]);

		sync.resize(5);
		await settle();
		expect(saves).toEqual([[]]);
	});
});
