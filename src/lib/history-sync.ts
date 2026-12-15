/**
 * 下書きの履歴の読み込み・保存・読み直しの順番を決める。履歴の中身は DraftHistory が持ち、ここはディスクとのやり取りを待たせたり流したりする。
 */

import type { DraftHistoryView } from '#lib/bindings/DraftHistoryView.ts';
import type { HistoryOp } from '#lib/bindings/HistoryOp.ts';
import { coalesced } from '#lib/coalesce.ts';
import type { DraftHistory } from '#lib/history.svelte.ts';

/** 履歴を Rust 側のディスクと読み書きする口 */
export interface DraftHistoryBackend {
	load(): Promise<DraftHistoryView | undefined>;
	save(ops: HistoryOp[]): Promise<unknown>;
	clear(): Promise<unknown>;
}

export class DraftHistorySync {
	#history: DraftHistory;
	#backend: DraftHistoryBackend;
	#started = false;
	#ready = false;
	#savePending = false;
	// 「履歴を削除...」の回数。読み込みの最中に消されたら、その読み込みの結果は捨てる
	#clearedCount = 0;
	// 読み込み・読み直しの最中に、ほかのデバイスの履歴を混ぜて履歴が替わった知らせが届いた。終わってから読み直す
	#reloadPending = false;

	// 保存を待つ間に履歴が変わる（消される）ことがあるので、送る直前の中身を読む
	#saveNow = coalesced(async () => {
		// 順番を待つ間に読み直しが始まったら、終わってから保存する
		if (this.#history.isReloading) {
			this.#savePending = true;
			return;
		}
		const ops = this.#history.takeOps();
		const clearedCount = this.#clearedCount;
		// 保存を待つ間に履歴を消したら、戻さない。消す前に覚えた本文を、消した後のものとして書き直すため
		await this.#backend
			.save(ops)
			.catch(() => clearedCount === this.#clearedCount && this.#history.restoreOps(ops));
	});

	constructor(history: DraftHistory, backend: DraftHistoryBackend) {
		this.#history = history;
		this.#backend = backend;
	}

	/** 履歴を保存する。初めの読み込みや読み直しが済むまでは待たせる */
	save() {
		if (!this.#ready || this.#history.isReloading) {
			this.#savePending = true;
			return;
		}
		this.#saveNow();
	}

	#flushPendingSave() {
		if (!this.#savePending) return;
		this.#savePending = false;
		this.save();
	}

	/**
	 * ほかのデバイスの履歴を混ぜて履歴が替わったので、読み直す。読み直している間は保存を待たせ、その間に覚えた履歴を、読み直した履歴の後ろに足す
	 */
	reload() {
		if (!this.#ready || this.#history.isReloading) {
			this.#reloadPending = true;
			return;
		}
		this.#history.beginReload();
		this.#loadEntries()
			.then((entries) => {
				if (!entries) this.#history.cancelReload();
				else if (this.#history.finishReload(entries.texts, entries.pinned))
					this.#savePending = true;
			})
			.catch(() => this.#history.cancelReload())
			.finally(() => {
				this.#flushPendingSave();
				if (!this.#reloadPending) return;
				this.#reloadPending = false;
				this.reload();
			});
	}

	/** 件数を変える。初めの読み込みが済んでいて、変わったら保存する */
	resize(size: number) {
		const resized = this.#history.resize(size);
		if (this.#ready && resized) this.save();
	}

	/** 初めに一度だけ、保存した履歴を読む。件数が 0 なら、読まずに保存した履歴を消す */
	start(size: number) {
		if (this.#started) return;
		this.#started = true;
		if (size === 0) {
			this.#backend.clear().catch(() => {});
			this.#ready = true;
			this.#savePending = false;
			return;
		}
		this.#loadEntries()
			.then((entries) => {
				if (entries) this.#history.load(entries.texts, entries.pinned);
				// 読み込み前に行った操作を保存する
				if (this.#history.hasPendingOps) this.#savePending = true;
				this.#onReady();
			})
			.catch(() => this.#onReady());
	}

	/** 「履歴を削除...」で履歴が消えた */
	cleared() {
		this.#clearedCount += 1;
		this.#history.clear();
		this.#savePending = false;
		// ピン留めした履歴は残り、Rust 側で消した時刻の後へ付け直されるので、残った履歴を読み直して並びを揃える
		if (this.#ready) this.reload();
	}

	/**
	 * 保存した履歴を読む。読んでいる間に履歴を消したら、消す前の履歴を戻さないよう null を返し、読み直しを待たせる。
	 * 消してもピン留めした履歴は残るので、空の履歴とはみなさず、消した後のファイルを読み直す
	 */
	async #loadEntries(): Promise<DraftHistoryView | null> {
		const clearedCountAtStart = this.#clearedCount;
		const loaded = await this.#backend.load();
		if (clearedCountAtStart !== this.#clearedCount) {
			this.#reloadPending = true;
			return null;
		}
		return loaded ?? { texts: [], pinned: [] };
	}

	/** 初めの読み込みが済んだ。待たせていた保存と読み直しを流す */
	#onReady() {
		this.#ready = true;
		this.#flushPendingSave();
		if (!this.#reloadPending) return;
		this.#reloadPending = false;
		this.reload();
	}
}
