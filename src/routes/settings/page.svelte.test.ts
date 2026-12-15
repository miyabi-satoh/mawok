import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { tick } from 'svelte';
import { render } from 'vitest-browser-svelte';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { userEvent } from 'vitest/browser';
import { formatKeys } from '#lib/keys.ts';
import { CONSTANTS, EVENTS } from '#lib/bindings/constants.ts';
import { draftGuidance } from '#lib/guidance.ts';
import { m } from '#lib/paraglide/messages.js';
import {
	settings,
	type PunctuationStyle,
	type Replacement,
	type SettingsView,
	type Snippet
} from '#lib/settings.svelte.ts';
import { newSnippet } from '#lib/snippets.ts';
import { callsOf } from '#lib/test-support/calls.ts';
import { emit } from '#lib/test-support/events.ts';
import { closeRequested } from '#lib/test-support/window.ts';
import { DEFAULT_DRAFT_KEYS, settingsView } from '#lib/test-support/settings-view.ts';
import Page from './+page.svelte';
import { renderAt } from './render-at';

// 設定を変えるコマンドは Rust 側にあるので、呼ばれた内容だけを見る
vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(() => Promise.resolve(undefined)) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock(
	'@tauri-apps/api/window',
	async () => (await import('#lib/test-support/window.ts')).windowModule
);

const invoked = vi.mocked(invoke);
const listened = vi.mocked(listen);

function view(
	replacements: Replacement[] = [],
	punctuationStyle: PunctuationStyle = 'keep',
	font: { family?: string; size?: number } = {},
	guidance: string | null = null
): SettingsView {
	return settingsView({
		replacements,
		punctuationStyle,
		textFontFamily: font.family ?? '',
		textFontSize: font.size ?? 16,
		inputGuidance: guidance
	});
}

function replacement(from: string, to: string, enabled = true): Replacement {
	return { from, to, enabled };
}

/** set_replacements が呼ばれたときに渡された辞書 */
function savedReplacements(): Replacement[][] {
	return callsOf(invoked, 'set_replacements').map(
		([, args]) => (args as { replacements: Replacement[] }).replacements
	);
}

/** set_replacements に最後に渡された辞書。呼ばれていなければ null */
function lastSavedReplacements() {
	return savedReplacements().at(-1) ?? null;
}

/** キーを添える名前のうち、キーより前の部分に当たる正規表現。今のキーはテストの中で変わるため */
function labelBeforeKey(label: (key: string) => string) {
	const [before] = label('\u0000').split('\u0000');
	return new RegExp('^' + before.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'));
}

const hotkeyButtonName = labelBeforeKey((key) => m.settings_hotkey_change_label({ key }));

/** 定型文の閉じている行をすべて開く。閉じた行には、名前と本文の欄が無い */
async function openRows(screen: Awaited<ReturnType<typeof render>>) {
	// 直前に足した行が描かれてから探す
	await tick();
	for (const button of screen.container.querySelectorAll<HTMLButtonElement>(
		'button[aria-expanded="false"][aria-controls^="row-"]'
	)) {
		button.click();
	}
	await tick();
}

/** 名前が name の行の「…」メニューを開き、項目を選ぶ */
async function chooseFromRowMenu(
	screen: Awaited<ReturnType<typeof render>>,
	name: string,
	item: string
) {
	await screen.getByRole('button', { name: m.settings_row_menu({ name }) }).click();
	await screen.getByRole('menuitem', { name: item }).click();
}

/** 行の保存コマンドは、保存した行をそのまま返す */
function savedRows(command: string, args: unknown) {
	const key =
		command === 'set_replacements'
			? 'replacements'
			: command === 'set_snippets'
				? 'snippets'
				: null;
	return key ? (args as Record<string, unknown[]>)[key] : undefined;
}

/**
 * 設定のファイルがほかで変わったか、バックアップから戻したことにする。知らせは中身を持たず、画面は get_settings で読み直す
 */
async function replaceConfig(next: SettingsView) {
	const saved = invoked.getMockImplementation();
	invoked.mockImplementation((command, args) =>
		command === 'get_settings'
			? Promise.resolve(next)
			: (saved?.(command, args) ?? Promise.resolve())
	);
	emit(listened, EVENTS.CONFIG_REPLACED);
	// 読み直した設定を写し終えるまで待つ
	await new Promise((resolve) => setTimeout(resolve));
	await tick();
}

beforeEach(() => {
	invoked.mockClear();
	invoked.mockImplementation((command, args) => Promise.resolve(savedRows(command, args)));
	listened.mockReset();
	listened.mockImplementation(() => Promise.resolve(() => {}));
	settings.current = view();
});

describe('既定の値から変えた設定の印', () => {
	it('変更した行にだけ印と読み上げる文言を出す', async () => {
		settings.current = settingsView({ modifiedSettings: ['autostart'] });
		const screen = await render(Page);

		const changed = screen
			.getByLabelText(m.settings_autostart())
			.element()
			.closest<HTMLElement>('[data-settings-row]');
		const unchanged = screen
			.getByLabelText(m.settings_draft_always_on_top())
			.element()
			.closest<HTMLElement>('[data-settings-row]');
		expect(changed).not.toBeNull();
		expect(unchanged).not.toBeNull();
		expect(changed).toHaveAttribute('data-modified', 'autostart');
		expect(changed).not.toHaveAttribute('title');
		expect(changed?.querySelector('[title]')).toHaveAttribute('title', m.settings_modified());
		expect(changed?.textContent).toContain(m.settings_modified());
		expect(unchanged).not.toHaveAttribute('data-modified');
	});

	it('すべての印の名前に対応する行を出す', async () => {
		settings.current = settingsView({
			modifiedSettings: [...CONSTANTS.MODIFIED_SETTINGS]
		});
		const screen = await render(Page);
		const found = new Set<string>();
		const collect = () => {
			for (const mark of screen.container.querySelectorAll<HTMLElement>('[data-modified]')) {
				if (mark.dataset.modified) found.add(mark.dataset.modified);
			}
		};

		collect();
		for (const category of [
			m.settings_category_keys,
			m.settings_category_draft,
			m.settings_category_copy,
			m.settings_category_snippets
		]) {
			await screen.getByRole('tab', { name: category() }).click();
			collect();
		}

		expect(found.size).toBe(CONSTANTS.MODIFIED_SETTINGS.length);
		expect([...found].sort()).toEqual([...CONSTANTS.MODIFIED_SETTINGS].sort());
	});
});

describe('設定画面の置き換え辞書', () => {
	it('保存されている辞書を表に出す', async () => {
		settings.current = view([replacement('濃度', 'Node.js')]);
		const screen = await renderAt(m.settings_category_copy);

		await expect.element(screen.getByLabelText(m.settings_replacements_from())).toHaveValue('濃度');
		await expect
			.element(screen.getByLabelText(m.settings_replacements_to()))
			.toHaveValue('Node.js');
	});

	const sixReplacements = () =>
		['a', 'b', 'c', 'd', 'e', '濃度'].map((from) => replacement(from, from.toUpperCase()));

	it('絞り込んだ行の前の文字列を書き換えて当たらなくなっても、語を変えるまで出したままにする', async () => {
		settings.current = view(sixReplacements());
		const screen = await renderAt(m.settings_category_copy);
		await screen.getByRole('searchbox', { name: m.settings_replacements_filter() }).fill('濃度');

		await screen.getByLabelText(m.settings_replacements_from()).fill('x');

		await expect.element(screen.getByLabelText(m.settings_replacements_from())).toHaveValue('x');
	});

	it('絞り込んだまま件数が減っても欄を出し続け、当たる行がなければその旨を出す', async () => {
		settings.current = view(sixReplacements());
		const screen = await renderAt(m.settings_category_copy);
		const filter = screen.getByRole('searchbox', { name: m.settings_replacements_filter() });
		await filter.fill('濃度');

		await screen
			.getByRole('button', { name: m.settings_replacements_remove({ from: '濃度' }) })
			.click();

		await expect.element(screen.getByText(m.settings_filter_no_match())).toBeVisible();
		await expect.element(filter).toHaveValue('濃度');
	});

	it('置き換え元を行の操作名に含め、空白だけなら共通名を使う', async () => {
		settings.current = view([replacement(' 濃度 ', 'x'), replacement('  ', 'y')]);
		const screen = await renderAt(m.settings_category_copy);
		await expect
			.element(
				screen.getByRole('switch', { name: m.settings_replacements_enabled({ from: '濃度' }) })
			)
			.toBeVisible();
		await expect
			.element(
				screen.getByRole('button', { name: m.settings_replacements_remove({ from: '濃度' }) })
			)
			.toBeVisible();
		await expect
			.element(screen.getByRole('switch', { name: m.settings_replacements_enabled_unnamed() }))
			.toBeVisible();
		await expect
			.element(screen.getByRole('button', { name: m.settings_replacements_remove_unnamed() }))
			.toBeVisible();
	});

	it('辞書が空のときは行を出さない', async () => {
		const screen = await renderAt(m.settings_category_copy);

		await expect.element(screen.getByText(m.settings_replacements())).toBeInTheDocument();
		expect(screen.getByLabelText(m.settings_replacements_from()).elements()).toHaveLength(0);
	});

	it('追加すると、空の行のまま保存する', async () => {
		const screen = await renderAt(m.settings_category_copy);

		await screen.getByRole('button', { name: m.settings_replacements_add() }).click();

		await expect.element(screen.getByLabelText(m.settings_replacements_from())).toBeInTheDocument();
		expect(lastSavedReplacements()).toEqual([{ from: '', to: '', enabled: true }]);
	});

	it('打った内容をそのつど保存する', async () => {
		settings.current = view([replacement('滑ると', 'svelte')]);
		const screen = await renderAt(m.settings_category_copy);
		await screen.getByRole('button', { name: m.settings_replacements_add() }).click();

		// 2行目に打つ。1行目に書き込んでしまう取り違えを見つけるため
		await screen.getByLabelText(m.settings_replacements_from()).nth(1).fill('濃度');
		await screen.getByLabelText(m.settings_replacements_to()).nth(1).fill('Node.js');

		expect(lastSavedReplacements()).toEqual([
			{ from: '滑ると', to: 'svelte', enabled: true },
			{ from: '濃度', to: 'Node.js', enabled: true }
		]);
	});

	it('スイッチを切ると、その行だけを無効にして保存する', async () => {
		settings.current = view([replacement('濃度', 'Node.js'), replacement('滑ると', 'svelte')]);
		const screen = await renderAt(m.settings_category_copy);

		// 2行目を切る。1行目を切ってしまう取り違えを見つけるため
		await screen.getByLabelText(m.settings_replacements_enabled({ from: '滑ると' })).click();

		expect(lastSavedReplacements()).toEqual([
			{ from: '濃度', to: 'Node.js', enabled: true },
			{ from: '滑ると', to: 'svelte', enabled: false }
		]);
	});

	it('削除すると、その行を除いて保存する', async () => {
		settings.current = view([replacement('濃度', 'Node.js'), replacement('滑ると', 'svelte')]);
		const screen = await renderAt(m.settings_category_copy);

		// 2行目を消す。1行目を消してしまう取り違えを見つけるため
		await screen.getByLabelText(m.settings_replacements_remove({ from: '滑ると' })).click();

		expect(lastSavedReplacements()).toEqual([{ from: '濃度', to: 'Node.js', enabled: true }]);
		await expect.element(screen.getByLabelText(m.settings_replacements_from())).toHaveValue('濃度');
	});

	it('保存が終わる前に打ち足しても、保存を重ねず、終わってから最後の内容で保存し直す', async () => {
		settings.current = view([replacement('仮', '')]);
		// 最初の保存だけ、わざと終わらせずに待たせる。
		// mockImplementationOnce だと、設定ウィンドウを表示する show_settings_window に先に使われてしまう
		let finishFirst: (() => void) | undefined;
		invoked.mockImplementation((command) => {
			if (command !== 'set_replacements' || finishFirst) return Promise.resolve(undefined);
			return new Promise<undefined>((resolve) => (finishFirst = () => resolve(undefined)));
		});
		const screen = await renderAt(m.settings_category_copy);

		const from = screen.getByLabelText(m.settings_replacements_from());
		await from.fill('濃');
		await from.fill('濃度');

		// 最初の保存が終わるまでは、2回目を投げない（古い内容で上書きしないため）
		expect(savedReplacements()).toEqual([[{ from: '濃', to: '', enabled: true }]]);

		finishFirst?.();

		await vi.waitFor(() =>
			expect(savedReplacements()).toEqual([
				[{ from: '濃', to: '', enabled: true }],
				[{ from: '濃度', to: '', enabled: true }]
			])
		);
	});

	it('保存に失敗したら、その旨を表示する', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_replacements'
				? Promise.reject(new Error('disk full'))
				: Promise.resolve(undefined)
		);
		const screen = await renderAt(m.settings_category_copy);

		await screen.getByRole('button', { name: m.settings_replacements_add() }).click();

		await expect.element(screen.getByText(m.settings_failed())).toBeInTheDocument();
	});
});

describe('設定画面の下書きの履歴', () => {
	it('「履歴を削除...」で履歴を消すコマンドを呼ぶ', async () => {
		const screen = await renderAt(m.settings_category_general);

		await screen.getByRole('button', { name: m.settings_draft_history_clear() }).click();

		await screen.getByRole('button', { name: m.settings_draft_history_clear_confirm() }).click();
		expect(invoked).toHaveBeenCalledWith('clear_draft_history', undefined);
	});

	it('確認のダイアログで「キャンセル」を押すと、履歴を消さない', async () => {
		const screen = await renderAt(m.settings_category_general);

		await screen.getByRole('button', { name: m.settings_draft_history_clear() }).click();
		await screen.getByRole('button', { name: m.common_cancel() }).click();

		expect(invoked).not.toHaveBeenCalledWith('clear_draft_history', undefined);
	});
});

describe('設定画面の定型文', () => {
	type SnippetContent = Pick<Snippet, 'name' | 'body'>;
	const snippetRows = (rows: SnippetContent[]): Snippet[] =>
		rows.map((row) => newSnippet(row.name, row.body));

	/** set_snippets に最後に渡された定型文。呼ばれていなければ null */
	function lastSavedSnippets(): SnippetContent[] | null {
		const last = callsOf(invoked, 'set_snippets').at(-1);
		return last
			? (last[1] as { snippets: Snippet[] }).snippets.map((snippet) => ({
					name: snippet.name,
					body: snippet.body
				}))
			: null;
	}

	const confirm = { name: '確認', body: '一つずつ質問してください。\n以上です。' };

	it('保存されている定型文を、名前と本文の欄に出す', async () => {
		settings.current = { ...view(), snippets: snippetRows([confirm]) };
		const screen = await renderAt(m.settings_category_snippets);

		// 閉じた行には、名前と本文の1行目を出す
		await expect
			.element(screen.getByRole('button', { name: '確認 一つずつ質問してください。' }))
			.toHaveAttribute('aria-expanded', 'false');
		await openRows(screen);
		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveValue('確認');
		await expect
			.element(screen.getByLabelText(m.settings_snippets_body()))
			.toHaveValue(confirm.body);
	});

	it('追加すると、名前も本文も空の1件のまま保存し、名前の欄にフォーカスを移す', async () => {
		const screen = await renderAt(m.settings_category_snippets);

		await screen.getByRole('button', { name: m.settings_snippets_add() }).click();

		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveFocus();
		expect(lastSavedSnippets()).toEqual([{ name: '', body: '' }]);
	});

	it('空の行が残っていれば、追加しても足さずにその行へ戻り、分類を離れると捨てる', async () => {
		settings.current = { ...view(), snippets: snippetRows([confirm]) };
		const screen = await renderAt(m.settings_category_snippets);

		await screen.getByRole('button', { name: m.settings_snippets_add() }).click();
		await screen.getByRole('button', { name: m.settings_snippets_add() }).click();
		expect(lastSavedSnippets()).toEqual([confirm, { name: '', body: '' }]);

		await screen.getByRole('tab', { name: m.settings_category_general() }).click();
		await vi.waitFor(() => expect(lastSavedSnippets()).toEqual([confirm]));
	});

	it('名前と本文を打つと、そのつど保存する', async () => {
		settings.current = { ...view(), snippets: snippetRows([confirm]) };
		const screen = await renderAt(m.settings_category_snippets);

		await screen.getByRole('button', { name: m.settings_snippets_add() }).click();
		// 足した行だけが開いている
		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveValue('');
		await openRows(screen);
		await screen.getByLabelText(m.settings_snippets_name()).nth(1).fill('状態');
		expect(lastSavedSnippets()).toEqual([confirm, { name: '状態', body: '' }]);
		await screen.getByLabelText(m.settings_snippets_body()).nth(1).fill('git status\ngit diff');

		expect(lastSavedSnippets()).toEqual([confirm, { name: '状態', body: 'git status\ngit diff' }]);
	});

	it('テキストウィンドウから足した定型文を、開いている画面の並びにも足し、並び全体を保存し直す', async () => {
		settings.current = { ...view(), snippets: snippetRows([confirm]) };
		const screen = await renderAt(m.settings_category_snippets);

		const added = { name: '', body: 'よろしくお願いします' };
		emit(listened, EVENTS.SNIPPET_ADDED, snippetRows([added])[0]);
		await openRows(screen);

		await expect
			.element(screen.getByLabelText(m.settings_snippets_body()).nth(1))
			.toHaveValue(added.body);
		expect(lastSavedSnippets()).toEqual([confirm, added]);
	});

	it('設定のファイルがほかで変わって届いた定型文が一覧に出て、その後の編集の保存に含まれる', async () => {
		settings.current = { ...view(), snippets: snippetRows([confirm]) };
		const screen = await renderAt(m.settings_category_snippets);

		const received = { name: '届いた行', body: '届いた本文' };
		await replaceConfig({ ...view(), snippets: snippetRows([received, confirm]) });
		await openRows(screen);
		await expect
			.element(screen.getByLabelText(m.settings_snippets_name()).nth(0))
			.toHaveValue(received.name);

		await screen.getByLabelText(m.settings_snippets_body()).nth(1).fill('直した本文');
		expect(lastSavedSnippets()).toEqual([received, { ...confirm, body: '直した本文' }]);
	});

	it('削除すると、その1件を除いて保存する', async () => {
		settings.current = {
			...view(),
			snippets: snippetRows([confirm, { name: '状態', body: 'git status' }])
		};
		const screen = await renderAt(m.settings_category_snippets);

		// 2件目を消す。1件目を消してしまう取り違えを見つけるため
		await chooseFromRowMenu(screen, '状態', m.settings_row_remove());

		expect(lastSavedSnippets()).toEqual([confirm]);
		await openRows(screen);
		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveValue('確認');
	});

	it('下へ移動で、その1件を1つ下げて保存する', async () => {
		const a = { name: 'A', body: 'a' };
		const b = { name: 'B', body: 'b' };
		const c = { name: 'C', body: 'c' };
		settings.current = { ...view(), snippets: snippetRows([a, b, c]) };
		const screen = await renderAt(m.settings_category_snippets);

		// 1件目を1つ下げる → [B, A, C]
		await chooseFromRowMenu(screen, 'A', m.settings_reorder_down());

		expect(lastSavedSnippets()).toEqual([b, a, c]);
		await openRows(screen);
		await expect.element(screen.getByLabelText(m.settings_snippets_name()).nth(0)).toHaveValue('B');
	});

	it('上へ移動で、その1件を1つ上げて保存する', async () => {
		const a = { name: 'A', body: 'a' };
		const b = { name: 'B', body: 'b' };
		const c = { name: 'C', body: 'c' };
		settings.current = { ...view(), snippets: snippetRows([a, b, c]) };
		const screen = await renderAt(m.settings_category_snippets);

		// 3件目を1つ上げる → [A, C, B]
		await chooseFromRowMenu(screen, 'C', m.settings_reorder_up());

		expect(lastSavedSnippets()).toEqual([a, c, b]);
	});

	it('先頭へ・末尾へ移動で、その1件を端へ動かして保存する', async () => {
		const a = { name: 'A', body: 'a' };
		const b = { name: 'B', body: 'b' };
		const c = { name: 'C', body: 'c' };
		settings.current = { ...view(), snippets: snippetRows([a, b, c]) };
		const screen = await renderAt(m.settings_category_snippets);

		// 3件目を先頭へ → [C, A, B]
		await chooseFromRowMenu(screen, 'C', m.settings_reorder_top());
		expect(lastSavedSnippets()).toEqual([c, a, b]);

		// 1件目(C)を末尾へ → [A, B, C]
		await chooseFromRowMenu(screen, 'C', m.settings_reorder_bottom());
		expect(lastSavedSnippets()).toEqual([a, b, c]);
	});

	it('先頭の行では上への移動を、末尾の行では下への移動を押せなくする', async () => {
		settings.current = {
			...view(),
			snippets: snippetRows([
				{ name: 'A', body: 'a' },
				{ name: 'B', body: 'b' }
			])
		};
		const screen = await renderAt(m.settings_category_snippets);

		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_reorder_up() }))
			.toHaveAttribute('aria-disabled', 'true');
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_reorder_top() }))
			.toHaveAttribute('aria-disabled', 'true');
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_reorder_bottom() }))
			.toHaveAttribute('aria-disabled', 'false');
		await userEvent.keyboard('{Escape}');

		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'B' }) }).click();
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_reorder_down() }))
			.toHaveAttribute('aria-disabled', 'true');
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_reorder_bottom() }))
			.toHaveAttribute('aria-disabled', 'true');
	});

	it('移動したら、動かした行の「…」にフォーカスを戻す', async () => {
		settings.current = {
			...view(),
			snippets: snippetRows([
				{ name: 'A', body: 'a' },
				{ name: 'B', body: 'b' },
				{ name: 'C', body: 'c' }
			])
		};
		const screen = await renderAt(m.settings_category_snippets);

		// 1件目(A)を1つ下げる → [B, A, C]。キーボードで続けて動かせるよう、A の行の「…」に戻る
		await chooseFromRowMenu(screen, 'A', m.settings_reorder_down());

		await expect
			.element(screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }))
			.toHaveFocus();
	});

	it('メニューの中の Esc は、メニューだけを閉じ、設定ウィンドウは閉じない', async () => {
		settings.current = { ...view(), snippets: snippetRows([{ name: 'A', body: 'a' }]) };
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();
		await expect.element(screen.getByRole('menu')).toBeVisible();

		await userEvent.keyboard('{Escape}');

		await expect.element(screen.getByRole('menu')).not.toBeInTheDocument();
		expect(callsOf(invoked, 'close_settings_window')).toHaveLength(0);
	});

	it('メニューを開いた直後、フォーカスがまだメニューに移っていなくても、Esc で設定ウィンドウを閉じない', async () => {
		settings.current = { ...view(), snippets: snippetRows([{ name: 'A', body: 'a' }]) };
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();
		await expect.element(screen.getByRole('menu')).toBeVisible();
		(document.activeElement as HTMLElement | null)?.blur();

		await userEvent.keyboard('{Escape}');

		await expect.element(screen.getByRole('menu')).not.toBeInTheDocument();
		expect(callsOf(invoked, 'close_settings_window')).toHaveLength(0);
	});

	it('メニューを Esc で閉じた直後の次の Esc では、設定ウィンドウを閉じる', async () => {
		settings.current = { ...view(), snippets: snippetRows([{ name: 'A', body: 'a' }]) };
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();
		await expect.element(screen.getByRole('menu')).toBeVisible();

		await userEvent.keyboard('{Escape}');
		await userEvent.keyboard('{Escape}');

		expect(callsOf(invoked, 'close_settings_window')).toHaveLength(1);
	});

	it('メニューを開いたままでも、Cmd+W では設定ウィンドウを閉じる', async () => {
		settings.current = {
			...view(),
			platform: 'macos',
			snippets: snippetRows([{ name: 'A', body: 'a' }])
		};
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();
		await expect.element(screen.getByRole('menu')).toBeVisible();

		await userEvent.keyboard('{Meta>}w{/Meta}');

		expect(callsOf(invoked, 'close_settings_window')).toHaveLength(1);
	});

	it('削除したら、次の行の「…」に、末尾なら前の行の「…」にフォーカスを移す', async () => {
		settings.current = {
			...view(),
			snippets: snippetRows([
				{ name: 'A', body: 'a' },
				{ name: 'B', body: 'b' },
				{ name: 'C', body: 'c' }
			])
		};
		const screen = await renderAt(m.settings_category_snippets);

		await chooseFromRowMenu(screen, 'A', m.settings_row_remove());
		await expect
			.element(screen.getByRole('button', { name: m.settings_row_menu({ name: 'B' }) }))
			.toHaveFocus();

		await chooseFromRowMenu(screen, 'C', m.settings_row_remove());
		await expect
			.element(screen.getByRole('button', { name: m.settings_row_menu({ name: 'B' }) }))
			.toHaveFocus();
	});

	it('1件だけなら、メニューに移動を出さず削除だけにする', async () => {
		settings.current = { ...view(), snippets: snippetRows([{ name: 'A', body: 'a' }]) };
		const screen = await renderAt(m.settings_category_snippets);

		await screen.getByRole('button', { name: m.settings_row_menu({ name: 'A' }) }).click();

		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_row_remove() }))
			.toBeVisible();
		expect(screen.getByRole('menuitem').all()).toHaveLength(1);
	});
});

describe('設定画面の下書きのフォント', () => {
	it('保存されている値を出す', async () => {
		settings.current = view([], 'keep', { family: 'HackGen Console NF', size: 22 });
		const screen = await renderAt(m.settings_category_draft);

		await expect
			.element(screen.getByLabelText(m.settings_draft_font()))
			.toHaveValue('HackGen Console NF');
		await expect.element(screen.getByLabelText(m.settings_draft_font_size())).toHaveValue(22);
	});

	it('フォント名だけを保存する', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_font()).fill('Menlo');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_font_family', { family: 'Menlo' })
		);
		expect(invoked).not.toHaveBeenCalledWith('set_draft_font_size', expect.anything());
	});

	it('ほかのウィンドウから届いた文字の大きさを表示する', async () => {
		const screen = await renderAt(m.settings_category_draft);
		settings.current = view([], 'keep', { size: 24 });
		await expect.element(screen.getByLabelText(m.settings_draft_font_size())).toHaveValue(24);
	});

	it('大きさだけを保存する', async () => {
		settings.current = view([], 'keep', { family: 'Menlo', size: 16 });
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_font_size()).fill('22');
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_font_size', { size: 22 })
		);
	});

	it('1 文字ずつ打っても、打っている途中の値で欄を書き換えない', async () => {
		// 打つたびに範囲へ収めると、20 を打つ途中の 2 が 10 に替わり、続く 0 で 100 → 32 になる
		settings.current = view([], 'keep', { family: 'Menlo', size: 16 });
		const screen = await renderAt(m.settings_category_draft);
		const input = screen.getByLabelText(m.settings_draft_font_size());

		await userEvent.tripleClick(input);
		await userEvent.keyboard('20');
		await expect.element(input).toHaveValue(20);
		expect(invoked).not.toHaveBeenCalledWith('set_draft_font_size', expect.anything());
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_font_size', { size: 20 })
		);
	});

	it('範囲の外の大きさは、確定したときに範囲へ収めて保存し、欄も収めた値にする', async () => {
		settings.current = view([], 'keep', { family: 'Menlo', size: 16 });
		const screen = await renderAt(m.settings_category_draft);
		const input = screen.getByLabelText(m.settings_draft_font_size());

		await input.fill('2');
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_font_size', { size: 10 })
		);
		await expect.element(input).toHaveValue(10);
	});

	it('打った大きさを、欄から離れずに窓を閉じても保存する', async () => {
		settings.current = view([], 'keep', { family: 'Menlo', size: 16 });
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_font_size()).fill('22');
		await closeRequested();

		expect(invoked).toHaveBeenCalledWith('set_draft_font_size', { size: 22 });
	});

	it('設定のファイルがほかで変わって届いたフォント名を、その後の大きさの保存に使う', async () => {
		settings.current = view([], 'keep', { family: 'Menlo', size: 16 });
		const screen = await renderAt(m.settings_category_draft);

		await replaceConfig(view([], 'keep', { family: 'HackGen', size: 16 }));
		await expect.element(screen.getByLabelText(m.settings_draft_font())).toHaveValue('HackGen');
		await screen.getByLabelText(m.settings_draft_font_size()).fill('22');
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_font_size', { size: 22 })
		);
	});

	it('大きさを消した途中の状態では保存しない', async () => {
		// 打ち直すために消すと一瞬 0 件になる。そこで保存すると、範囲外の値が飛ぶ
		const screen = await renderAt(m.settings_category_draft);

		const input = screen.getByLabelText(m.settings_draft_font_size());

		await input.fill('');
		await userEvent.keyboard('{Tab}');

		expect(invoked).not.toHaveBeenCalledWith('set_draft_font_size', expect.anything());
		await expect.element(input).toHaveValue(16);
	});
});

describe('設定画面の履歴の件数', () => {
	it('保存されている値を出す', async () => {
		settings.current = { ...view(), textHistorySize: 20 };
		const screen = await render(Page);

		await expect.element(screen.getByLabelText(m.settings_draft_history_size())).toHaveValue(20);
	});

	it('打っている途中では保存せず、欄から離れたときに保存する', async () => {
		// 打つたびに保存すると、50 を 30 に打ち直す途中の 3 で、下書きの履歴がその場で消えてしまう
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_draft_history_size()).fill('3');
		await tick();
		expect(invoked).not.toHaveBeenCalledWith('set_draft_history_size', expect.anything());

		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_history_size', { size: 3 })
		);
	});

	it('打った件数を、欄から離れずに窓を閉じても保存する', async () => {
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_draft_history_size()).fill('30');
		await closeRequested();

		expect(invoked).toHaveBeenCalledWith('set_draft_history_size', { size: 30 });
	});

	it('何も打たずに窓を閉じたら、件数も大きさも保存し直さない', async () => {
		await render(Page);

		await closeRequested();

		expect(invoked).not.toHaveBeenCalledWith('set_draft_history_size', expect.anything());
		expect(invoked).not.toHaveBeenCalledWith('set_draft_font_size', expect.anything());
	});

	it('0 は履歴を使わない値として保存する', async () => {
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_draft_history_size()).fill('0');
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_history_size', { size: 0 })
		);
	});

	it('上限を超えたら、上限に収めて保存し、欄も上限にする', async () => {
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());

		await input.fill('100000');
		await userEvent.keyboard('{Tab}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_history_size', { size: 65535 })
		);
		await expect.element(input).toHaveValue(65535);
	});

	it('ピン留めの件数より小さければ欄に理由を表示して値を戻す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_draft_history_size'
				? Promise.reject('history.size_below_pinned.2')
				: Promise.resolve(undefined)
		);
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());
		await input.fill('1');
		await userEvent.keyboard('{Tab}');
		await expect
			.element(screen.getByText(m.settings_history_size_pinned_error({ count: 2 })))
			.toBeInTheDocument();
		await expect.element(input).toHaveValue(10000);
	});

	it('保存に失敗したら、その旨を出し、欄を今の件数に戻す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_draft_history_size'
				? Promise.reject(new Error('disk full'))
				: Promise.resolve(undefined)
		);
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());

		await input.fill('10');
		await userEvent.keyboard('{Tab}');

		await expect.element(screen.getByText(m.settings_failed())).toBeInTheDocument();
		await expect.element(input).toHaveValue(10000);
	});

	it('保存を待つ間に別の値を入れたら、先の保存が失敗しても、後の値を保存し直す', async () => {
		// 最初の保存だけ、待たせてから失敗させる
		let failFirst: (() => void) | undefined;
		invoked.mockImplementation((command) => {
			if (command !== 'set_draft_history_size' || failFirst) return Promise.resolve(undefined);
			return new Promise<undefined>(
				(_, reject) => (failFirst = () => reject(new Error('disk full')))
			);
		});
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());

		await input.fill('10');
		await userEvent.keyboard('{Tab}');
		await vi.waitFor(() => expect(failFirst).toBeDefined());
		await input.fill('20');
		await userEvent.keyboard('{Tab}');
		failFirst?.();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_history_size', { size: 20 })
		);
		await expect.element(input).toHaveValue(20);
	});

	it('保存を待つ間に入れ直して同じ値に戻っても、先の保存が失敗したときに巻き戻さない', async () => {
		let failFirst: (() => void) | undefined;
		invoked.mockImplementation((command) => {
			if (command !== 'set_draft_history_size' || failFirst) return Promise.resolve(undefined);
			return new Promise<undefined>(
				(_, reject) => (failFirst = () => reject(new Error('disk full')))
			);
		});
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());

		// 10 → 20 → 10 と入れ直す。最後の 10 は、失敗した最初の 10 とは別の入力
		for (const value of ['10', '20', '10']) {
			await input.fill(value);
			await userEvent.keyboard('{Tab}');
			await vi.waitFor(() => expect(failFirst).toBeDefined());
		}
		failFirst?.();

		await vi.waitFor(() =>
			expect(callsOf(invoked, 'set_draft_history_size').map(([, args]) => args)).toEqual([
				{ size: 10 },
				{ size: 10 }
			])
		);
		await expect.element(input).toHaveValue(10);
	});

	it('空のまま離れたら保存せず、今の件数に戻す', async () => {
		const screen = await render(Page);
		const input = screen.getByLabelText(m.settings_draft_history_size());

		await input.fill('');
		await userEvent.keyboard('{Tab}');
		await tick();

		expect(invoked).not.toHaveBeenCalledWith('set_draft_history_size', expect.anything());
		await expect.element(input).toHaveValue(10000);
	});
});

describe('設定画面の下書きの文字色', () => {
	/** hex の欄。見出しの「ライト」「ダーク」と区別するため、完全一致で探す */
	function hexInput(screen: Awaited<ReturnType<typeof renderAt>>, label: string) {
		return screen.getByLabelText(label, { exact: true });
	}

	it('既定のままなら、欄にも色見本にも標準の色を出す', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await expect
			.element(hexInput(screen, m.settings_draft_text_color_light()))
			.toHaveValue('#222222');
		await expect
			.element(screen.getByLabelText(m.settings_draft_text_color_pick_light()))
			.toHaveValue('#222222');
		await expect
			.element(screen.getByLabelText(m.settings_draft_text_color_pick_dark()))
			.toHaveValue('#d7d7d7');
	});

	it('#rgb を書くと、#rrggbb に揃えてライトとダークを一緒に保存する', async () => {
		settings.current = { ...view(), textColorDark: '#e0e0e0' };
		const screen = await renderAt(m.settings_category_draft);

		await hexInput(screen, m.settings_draft_text_color_light()).fill('#ABC');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_text_color', {
				light: '#aabbcc',
				dark: '#e0e0e0'
			})
		);
		await expect
			.element(screen.getByLabelText(m.settings_draft_text_color_pick_light()))
			.toHaveValue('#aabbcc');
	});

	it('色として読めない値は保存せず、その旨を出す', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await hexInput(screen, m.settings_draft_text_color_light()).fill('red');

		await expect
			.element(screen.getByText(m.settings_draft_text_color_invalid({ value: 'red' })))
			.toBeInTheDocument();
		expect(invoked).not.toHaveBeenCalledWith('set_draft_text_color', expect.anything());
	});

	it('色見本で選ぶと、その色を欄に入れて保存する', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_text_color_pick_dark()).fill('#123456');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_text_color', { light: '', dark: '#123456' })
		);
		await expect
			.element(hexInput(screen, m.settings_draft_text_color_dark()))
			.toHaveValue('#123456');
	});
});

describe('設定画面の入力欄の案内', () => {
	const defaultGuidance = () =>
		draftGuidance(null, 'CommandOrControl+Shift+Space', DEFAULT_DRAFT_KEYS, 'macos');

	it('既定のままなら既定の案内を出し、既定に戻すは押せない', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await expect
			.element(screen.getByLabelText(m.settings_draft_guidance()))
			.toHaveValue(defaultGuidance());
		await expect
			.element(screen.getByRole('button', { name: m.settings_draft_guidance_reset(), exact: true }))
			.toBeDisabled();
	});

	it('自分で書いた案内を出し、既定に戻せる', async () => {
		settings.current = view([], 'keep', {}, '自分用のメモ');
		const screen = await renderAt(m.settings_category_draft);

		await expect
			.element(screen.getByLabelText(m.settings_draft_guidance()))
			.toHaveValue('自分用のメモ');
		await expect
			.element(screen.getByRole('button', { name: m.settings_draft_guidance_reset(), exact: true }))
			.toBeEnabled();
	});

	it('書き換えると、その文を保存する', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_guidance()).fill('自分用のメモ');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_guidance', { guidance: '自分用のメモ' })
		);
	});

	it('空にすると、出さない設定として空文字を保存する', async () => {
		const screen = await renderAt(m.settings_category_draft);

		await screen.getByLabelText(m.settings_draft_guidance()).fill('');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_guidance', { guidance: '' })
		);
		// 空は既定ではないので、既定の案内を入れ直さない
		await expect.element(screen.getByLabelText(m.settings_draft_guidance())).toHaveValue('');
	});

	it('既定に戻すと、既定の案内に戻して保存する', async () => {
		settings.current = view([], 'keep', {}, '自分用のメモ');
		const screen = await renderAt(m.settings_category_draft);

		await screen
			.getByRole('button', { name: m.settings_draft_guidance_reset(), exact: true })
			.click();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_guidance', { guidance: null })
		);
		await expect
			.element(screen.getByLabelText(m.settings_draft_guidance()))
			.toHaveValue(defaultGuidance());
		await expect
			.element(screen.getByRole('button', { name: m.settings_draft_guidance_reset(), exact: true }))
			.toBeDisabled();
	});
});

describe('設定画面の句読点を揃える', () => {
	it('保存されている選択を選んだ状態で出す', async () => {
		settings.current = view([], 'comma');
		const screen = await renderAt(m.settings_category_copy);

		await expect
			.element(screen.getByRole('radio', { name: '，．' }))
			.toHaveAttribute('aria-checked', 'true');
		await expect
			.element(
				screen
					.getByRole('group', { name: m.settings_char_width_punctuation() })
					.getByRole('radio', { name: m.settings_char_width_keep() })
			)
			.toHaveAttribute('aria-checked', 'false');
	});

	it('選ぶと、その選択を保存する', async () => {
		const screen = await renderAt(m.settings_category_copy);

		await screen.getByRole('radio', { name: '、。' }).click();

		expect(invoked).toHaveBeenCalledWith('set_punctuation_style', { style: 'kutouten' });
	});

	it('選んでいるものをもう一度押しても、揃えないには戻さない', async () => {
		// ToggleGroup は同じものを押すと選択が外れるが、外れた状態は設定として持たない
		settings.current = view([], 'kutouten');
		const screen = await renderAt(m.settings_category_copy);

		await screen.getByRole('radio', { name: '、。' }).click();

		expect(invoked).not.toHaveBeenCalledWith('set_punctuation_style', expect.anything());
		// 押した後も、選ばれている見た目のまま (関数バインディングの getter が描き直しの拠り所になる)
		await expect
			.element(screen.getByRole('radio', { name: '、。' }))
			.toHaveAttribute('aria-checked', 'true');
		await expect
			.element(screen.getByRole('radio', { name: '、。' }))
			.toHaveAttribute('data-state', 'on');
	});
});

describe('設定画面の全角・半角を揃える', () => {
	it('種類ごとに選ぶと、ほかの種類はそのままで保存する', async () => {
		const widths = {
			alphabet: 'half',
			digit: 'keep',
			space: 'keep',
			symbol: 'keep',
			katakana: 'full'
		} as const;
		settings.current = { ...view(), charWidths: widths };
		const screen = await renderAt(m.settings_category_copy);

		await screen
			.getByRole('group', { name: m.settings_char_width_digit() })
			.getByRole('radio', { name: m.settings_char_width_full() })
			.click();

		expect(invoked).toHaveBeenCalledWith('set_char_widths', {
			widths: { ...widths, digit: 'full' }
		});
	});

	it('カタカナには半角を出さない', async () => {
		const screen = await renderAt(m.settings_category_copy);

		const katakana = screen.getByRole('group', { name: m.settings_char_width_katakana() });
		await expect
			.element(katakana.getByRole('radio', { name: m.settings_char_width_full() }))
			.toBeInTheDocument();
		await expect
			.element(katakana.getByRole('radio', { name: m.settings_char_width_half() }))
			.not.toBeInTheDocument();
	});
});

describe('設定画面のこのアプリについて', () => {
	it('Rust 側から受け取ったバージョンを出す', async () => {
		settings.current = { ...view(), version: '1.2.3' };
		const screen = await renderAt(m.settings_category_about);

		await expect
			.element(screen.getByText(m.settings_version({ version: '1.2.3' })))
			.toBeInTheDocument();
	});

	it('名前、キャッチコピー、規約・プライバシー・問い合わせのリンクを出す', async () => {
		const screen = await renderAt(m.settings_category_about);

		await expect.element(screen.getByText(m.settings_app_name_macos())).toBeInTheDocument();
		await expect.element(screen.getByText(m.settings_app_catchphrase())).toBeInTheDocument();
		await expect
			.element(screen.getByText(m.settings_version({ version: '0.1.0' })))
			.toBeInTheDocument();
		await screen.getByRole('button', { name: m.settings_terms() }).click();
		await screen.getByRole('button', { name: m.settings_privacy() }).click();
		await screen.getByRole('button', { name: m.settings_contact() }).click();

		expect(invoked).toHaveBeenCalledWith('open_terms_page', undefined);
		expect(invoked).toHaveBeenCalledWith('open_privacy_page', undefined);
		expect(invoked).toHaveBeenCalledWith('open_contact_page', undefined);
	});

	it('ログを表示する', async () => {
		const screen = await renderAt(m.settings_category_about);

		await screen.getByRole('button', { name: m.settings_reveal_log_macos() }).click();

		expect(invoked.mock.calls.map(([command]) => command)).toContain('reveal_log_file');
	});

	it('Windows ではエクスプローラーの文言にする', async () => {
		settings.current = { ...view(), platform: 'windows' };
		const screen = await renderAt(m.settings_category_about);

		await expect
			.element(screen.getByRole('button', { name: m.settings_reveal_log_windows() }))
			.toBeInTheDocument();
	});

	it('Linux では Linux の名前とファイルマネージャーの文言にする', async () => {
		settings.current = { ...view(), platform: 'linux' };
		const screen = await renderAt(m.settings_category_about);

		await expect.element(screen.getByText(m.settings_app_name_linux())).toBeInTheDocument();
		await expect
			.element(screen.getByRole('button', { name: m.settings_reveal_log_linux() }))
			.toHaveTextContent(m.settings_reveal_linux());
	});

	it('ログの表示に失敗したら、その旨を表示する', async () => {
		invoked.mockImplementation((command) =>
			command === 'reveal_log_file'
				? Promise.reject(new Error('no such folder'))
				: Promise.resolve(undefined)
		);
		const screen = await renderAt(m.settings_category_about);

		await screen.getByRole('button', { name: m.settings_reveal_log_macos() }).click();

		await expect.element(screen.getByText(m.settings_failed())).toBeInTheDocument();
	});
});

describe('設定画面のホットキー', () => {
	const commands = () => invoked.mock.calls.map(([command]) => command);

	/** 「キー操作」を開き、ホットキーの「変更」を押して、キーの記録を始める */
	async function startRecording() {
		const screen = await renderAt(m.settings_category_keys);
		await screen.getByRole('button', { name: hotkeyButtonName }).click();
		await expect.element(screen.getByText(m.settings_hotkey_recording())).toBeVisible();
		return screen;
	}

	it('ホットキーを登録できていなければ、その行に知らせる', async () => {
		settings.current = settingsView({ hotkeyUnavailable: true });
		const screen = await renderAt(m.settings_category_keys);

		await expect
			.element(screen.getByText(m.settings_hotkey_unregistered({ keys: '⇧⌘Space' })))
			.toBeVisible();
	});

	it('デスクトップのキー設定で割り当てるときは、記録の代わりに割り当てるコマンドを出す', async () => {
		settings.current = settingsView({ hotkeyByDesktop: true });
		const screen = await renderAt(m.settings_category_keys);

		await expect.element(screen.getByText(m.settings_hotkey_by_desktop())).toBeVisible();
		await expect.element(screen.getByText('mawok --toggle')).toBeVisible();
		await expect
			.element(screen.getByRole('button', { name: hotkeyButtonName }))
			.not.toBeInTheDocument();
	});

	it('デスクトップが付けたキーを読めたら、ほかのキーと同じくキーごとに出す', async () => {
		settings.current = settingsView({
			platform: 'linux',
			hotkeyByDesktop: true,
			desktopHotkey: '<Shift><Control>space を押す',
			desktopHotkeyKeys: 'CommandOrControl+Shift+Space'
		});
		const screen = await renderAt(m.settings_category_keys);

		await expect.element(screen.getByText('Space', { exact: true })).toBeVisible();
		await expect.element(screen.getByText('<Shift><Control>space を押す')).not.toBeInTheDocument();
	});

	it('デスクトップが portal で付けたキーは、そのまま出し、変更でデスクトップの割り当ての画面を開く', async () => {
		settings.current = settingsView({
			hotkeyByDesktop: true,
			desktopHotkey: 'Ctrl+Shift+Space',
			desktopHotkeyConfigurable: true
		});
		const screen = await renderAt(m.settings_category_keys);

		await expect.element(screen.getByText('Ctrl+Shift+Space')).toBeVisible();
		await expect.element(screen.getByText('mawok --toggle')).not.toBeInTheDocument();
		await screen.getByRole('button', { name: m.settings_hotkey_configure_desktop() }).click();

		expect(commands()).toContain('configure_desktop_hotkey');
	});

	it('変更を押すと記録を始め、押したキーで下書きが出ないよう今のホットキーを止める', async () => {
		await startRecording();

		expect(commands()).toContain('pause_hotkey');
	});

	it('修飾キーと組み合わせて押すと、そのキーを登録して記録を終える', async () => {
		const screen = await startRecording();

		await userEvent.keyboard('{Meta>}{Shift>}J{/Shift}{/Meta}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_hotkey', {
				accelerator: 'CommandOrControl+Shift+KeyJ'
			})
		);
		await expect.element(screen.getByRole('button', { name: hotkeyButtonName })).toBeVisible();
	});

	it('修飾キーなしのキーでは登録せず、次のキーを待つ', async () => {
		const screen = await startRecording();

		await userEvent.keyboard('j');

		expect(commands()).not.toContain('set_hotkey');
		await expect.element(screen.getByText(m.settings_hotkey_recording())).toBeVisible();
	});

	it('記録中の Esc は記録をやめてホットキーを戻すだけで、設定ウィンドウは閉じない', async () => {
		const screen = await startRecording();

		await userEvent.keyboard('{Escape}');

		await vi.waitFor(() => expect(commands()).toContain('resume_hotkey'));
		await expect.element(screen.getByRole('button', { name: hotkeyButtonName })).toBeVisible();
		expect(commands()).not.toContain('set_hotkey');
		expect(commands()).not.toContain('close_settings_window');
	});

	it('記録中でないときの Esc は、設定ウィンドウを閉じる', async () => {
		await render(Page);

		await userEvent.keyboard('{Escape}');

		expect(commands()).toContain('close_settings_window');
	});

	it('キャンセルを押すと、記録をやめてホットキーを戻す', async () => {
		const screen = await startRecording();

		await screen.getByRole('button', { name: m.common_cancel() }).click();

		await vi.waitFor(() => expect(commands()).toContain('resume_hotkey'));
		await expect.element(screen.getByRole('button', { name: hotkeyButtonName })).toBeVisible();
	});

	it('記録中にウィンドウからフォーカスが外れたら、記録をやめてホットキーを戻す', async () => {
		const screen = await startRecording();

		window.dispatchEvent(new FocusEvent('blur'));

		await vi.waitFor(() => expect(commands()).toContain('resume_hotkey'));
		await expect.element(screen.getByRole('button', { name: hotkeyButtonName })).toBeVisible();
	});

	it('登録できなければ、押したキーと今のホットキーを添えて、その旨を出す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_hotkey' ? Promise.reject(new Error('in use')) : Promise.resolve(undefined)
		);
		const screen = await startRecording();

		await userEvent.keyboard('{Meta>}J{/Meta}');

		await expect
			.element(screen.getByText(m.settings_hotkey_unavailable({ keys: '⌘J', current: '⇧⌘Space' })))
			.toBeVisible();
	});

	it('もう一度記録を始めると、前に出した登録できなかった旨を消す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_hotkey' ? Promise.reject(new Error('in use')) : Promise.resolve(undefined)
		);
		const screen = await startRecording();
		await userEvent.keyboard('{Meta>}J{/Meta}');
		const unavailable = screen.getByText(
			m.settings_hotkey_unavailable({ keys: '⌘J', current: '⇧⌘Space' })
		);
		await expect.element(unavailable).toBeVisible();

		await screen.getByRole('button', { name: hotkeyButtonName }).click();

		await expect.element(unavailable).not.toBeInTheDocument();
	});
});

describe('設定画面のキー操作', () => {
	const changeButton = (screen: Awaited<ReturnType<typeof render>>, action: () => string) =>
		screen.getByRole('button', {
			name: labelBeforeKey((key) => m.settings_key_change({ action: action(), key }))
		});

	it('操作ごとに今のキーを出し、割り当てのない操作は「なし」と出す', async () => {
		settings.current = {
			...view(),
			// 既定で割り当てのない削除とピン留めにもキーを割り当て、「なし」を定型文の行だけにする
			textWindowKeys: {
				...DEFAULT_DRAFT_KEYS,
				snippets: '',
				delete: 'CommandOrControl+KeyD',
				pin: 'CommandOrControl+KeyP'
			}
		};
		const screen = await renderAt(m.settings_category_keys);

		await expect.element(screen.getByText(m.settings_key_historyOlder())).toBeVisible();
		await expect.element(screen.getByText(m.settings_key_none())).toBeVisible();
		await expect
			.element(screen.getByRole('button', { name: m.settings_key_reset_action() }))
			.not.toBeInTheDocument();
		await expect
			.element(screen.getByRole('button', { name: m.settings_key_clear_action() }))
			.not.toBeInTheDocument();
	});

	it('キーの表示のボタンの名前に、今のキーを入れる。割り当てがなければ「なし」を入れる', async () => {
		settings.current = { ...view(), textWindowKeys: { ...DEFAULT_DRAFT_KEYS, snippets: '' } };
		const screen = await renderAt(m.settings_category_keys);
		const { hotkey, platform } = settings.current;

		await expect
			.element(
				screen.getByRole('button', {
					name: m.settings_hotkey_change_label({ key: formatKeys(hotkey, platform) }),
					exact: true
				})
			)
			.toBeVisible();
		await expect
			.element(
				screen.getByRole('button', {
					name: m.settings_key_change({
						action: m.settings_key_snippets(),
						key: m.settings_key_none()
					}),
					exact: true
				})
			)
			.toBeVisible();
	});

	it('変更を押して修飾キーと組み合わせて押すと、その操作にキーを割り当て、止めていたホットキーを戻す', async () => {
		const screen = await renderAt(m.settings_category_keys);
		await changeButton(screen, m.settings_key_historyOlder).click();
		await expect.element(screen.getByText(m.settings_hotkey_recording())).toBeVisible();
		expect(invoked).toHaveBeenCalledWith('pause_hotkey');

		await userEvent.keyboard('{Meta>}{Shift>}J{/Shift}{/Meta}');

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_key', {
				action: 'historyOlder',
				key: 'CommandOrControl+Shift+KeyJ'
			})
		);
		await vi.waitFor(() => expect(invoked).toHaveBeenCalledWith('resume_hotkey'));
	});

	it('操作のキーの記録中の Esc は、記録をやめて止めていたホットキーを戻す', async () => {
		const screen = await renderAt(m.settings_category_keys);
		await changeButton(screen, m.settings_key_copy).click();
		await expect.element(screen.getByText(m.settings_hotkey_recording())).toBeVisible();

		await userEvent.keyboard('{Escape}');

		await vi.waitFor(() => expect(invoked).toHaveBeenCalledWith('resume_hotkey'));
		expect(invoked).not.toHaveBeenCalledWith('set_draft_key', expect.anything());
		await expect.element(changeButton(screen, m.settings_key_copy)).toBeVisible();
	});

	it('ほかの操作と重なって断られたら、どの操作で使っているかをその行に出す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_draft_key'
				? Promise.reject('keys.action.snippets')
				: Promise.resolve(undefined)
		);
		const screen = await renderAt(m.settings_category_keys);
		await changeButton(screen, m.settings_key_copy).click();

		await userEvent.keyboard('{Meta>}j{/Meta}');

		await expect
			.element(
				screen.getByText(
					m.settings_key_used_by_action({ keys: '⌘J', action: m.settings_key_snippets() })
				)
			)
			.toBeVisible();
	});

	it('記録中だけ既定に戻すと外すを表示し、操作できる', async () => {
		settings.current = {
			...view(),
			textWindowKeys: { ...DEFAULT_DRAFT_KEYS, copy: 'CommandOrControl+KeyJ', snippets: '' }
		};
		const screen = await renderAt(m.settings_category_keys);

		await changeButton(screen, m.settings_key_copy).click();
		await expect
			.element(screen.getByRole('button', { name: m.settings_key_reset_action() }))
			.toBeVisible();
		await expect
			.element(screen.getByRole('button', { name: m.settings_key_clear_action() }))
			.toBeVisible();
		await screen.getByRole('button', { name: m.settings_key_reset_action() }).click();
		await changeButton(screen, m.settings_key_settings).click();
		await screen.getByRole('button', { name: m.settings_key_clear_action() }).click();

		expect(invoked).toHaveBeenCalledWith('reset_draft_key', { action: 'copy' });
		expect(invoked).toHaveBeenCalledWith('set_draft_key', { action: 'settings', key: '' });
	});

	it('ホットキーも記録中だけ既定に戻すと外すを出し、既定に戻すと外すを Rust に頼む', async () => {
		settings.current = { ...view(), hotkey: 'CommandOrControl+Alt+KeyK' };
		const screen = await renderAt(m.settings_category_keys);

		await screen.getByRole('button', { name: hotkeyButtonName }).click();
		await screen.getByRole('button', { name: m.settings_key_reset_action() }).click();
		expect(invoked).toHaveBeenCalledWith('set_hotkey', {
			accelerator: 'CommandOrControl+Shift+Space'
		});

		await screen.getByRole('button', { name: hotkeyButtonName }).click();
		await screen.getByRole('button', { name: m.settings_key_clear_action() }).click();
		expect(invoked).toHaveBeenCalledWith('set_hotkey', { accelerator: '' });
	});

	it('ホットキーを外していたら「なし」と出し、外すは押せない', async () => {
		settings.current = { ...view(), hotkey: '' };
		const screen = await renderAt(m.settings_category_keys);

		const change = screen.getByRole('button', {
			name: m.settings_hotkey_change_label({ key: m.settings_key_none() })
		});
		await expect.element(change).toHaveTextContent(m.settings_key_none());
		await change.click();
		await expect
			.element(screen.getByRole('button', { name: m.settings_key_clear_action() }))
			.toBeDisabled();
	});

	it('ホットキーが下書きの操作と重なって断られたら、登録できない旨ではなく重なりを出す', async () => {
		invoked.mockImplementation((command) =>
			command === 'set_hotkey' ? Promise.reject('keys.action.snippets') : Promise.resolve(undefined)
		);
		const screen = await renderAt(m.settings_category_keys);
		await screen.getByRole('button', { name: hotkeyButtonName }).click();

		await userEvent.keyboard('{Meta>}k{/Meta}');

		await expect
			.element(
				screen.getByText(
					m.settings_key_used_by_action({ keys: '⌘K', action: m.settings_key_snippets() })
				)
			)
			.toBeVisible();
	});
});

describe('設定画面のサイドバー', () => {
	it('開くと「一般」を選んだ状態で、その分類の項目だけを出す', async () => {
		const screen = await render(Page);

		await expect
			.element(screen.getByRole('tab', { name: m.settings_category_general() }))
			.toHaveAttribute('aria-selected', 'true');
		await expect.element(screen.getByText(m.settings_autostart(), { exact: true })).toBeVisible();
		await expect
			.element(screen.getByText(m.settings_replacements(), { exact: true }))
			.not.toBeVisible();
	});

	it('分類を選ぶと、その分類の項目に切り替える', async () => {
		const screen = await render(Page);

		await screen.getByRole('tab', { name: m.settings_category_copy() }).click();

		await expect
			.element(screen.getByText(m.settings_replacements(), { exact: true }))
			.toBeVisible();
		await expect
			.element(screen.getByText(m.settings_autostart(), { exact: true }))
			.not.toBeVisible();
	});

	it('分類を切り替えても、打ちかけの内容は残る', async () => {
		settings.current = view([replacement('仮', '')]);
		const screen = await renderAt(m.settings_category_copy);
		await screen.getByLabelText(m.settings_replacements_from()).fill('濃度');

		await screen.getByRole('tab', { name: m.settings_category_general() }).click();
		await screen.getByRole('tab', { name: m.settings_category_copy() }).click();

		await expect.element(screen.getByLabelText(m.settings_replacements_from())).toHaveValue('濃度');
	});

	it('ホットキーの記録中に分類を切り替えたら、記録をやめて止めていたホットキーを戻す', async () => {
		const screen = await renderAt(m.settings_category_keys);
		await screen.getByRole('button', { name: hotkeyButtonName }).click();
		await expect.element(screen.getByText(m.settings_hotkey_recording())).toBeVisible();

		await screen.getByRole('tab', { name: m.settings_category_draft() }).click();

		await vi.waitFor(() => expect(invoked).toHaveBeenCalledWith('resume_hotkey'));
		await screen.getByRole('tab', { name: m.settings_category_keys() }).click();
		await expect.element(screen.getByRole('button', { name: hotkeyButtonName })).toBeVisible();
	});

	it('トレイの ⚠ の項目から分類を頼まれたら、その分類に切り替える', async () => {
		let requested: string | null = null;
		invoked.mockImplementation((command) =>
			Promise.resolve(command === 'take_settings_category' ? requested : undefined)
		);
		const screen = await render(Page);
		await expect
			.element(screen.getByRole('tab', { name: m.settings_category_general() }))
			.toHaveAttribute('aria-selected', 'true');

		requested = 'keys';
		emit(listened, EVENTS.SETTINGS_CATEGORY_REQUESTED);

		await expect
			.element(screen.getByRole('tab', { name: m.settings_category_keys() }))
			.toHaveAttribute('aria-selected', 'true');
	});

	it('描いたら、設定ウィンドウを1回だけ表示させる', async () => {
		await render(Page);
		await tick();

		expect(callsOf(invoked, 'show_settings_window')).toHaveLength(1);
	});
});

describe('設定画面のログイン時に起動', () => {
	it('OS に設定できなかったら、理由を添えてその行に知らせる', async () => {
		settings.current = settingsView({ autostartFailed: '組織のポリシーで決められています。' });
		const screen = await render(Page);

		await expect
			.element(
				screen.getByText(
					m.settings_autostart_failed_reason({ reason: '組織のポリシーで決められています。' })
				)
			)
			.toBeVisible();
	});
});

describe('設定画面のクリップボードの履歴に残さない', () => {
	it('保存されている値を出す', async () => {
		settings.current = { ...view(), excludeFromClipboardHistory: false };
		const screen = await renderAt(m.settings_category_copy);

		await expect.element(screen.getByLabelText(m.settings_exclude_history())).not.toBeChecked();
	});

	it('切り替えると、その値を保存する', async () => {
		const screen = await renderAt(m.settings_category_copy);

		await screen.getByLabelText(m.settings_exclude_history()).click();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_exclude_from_clipboard_history', { enabled: false })
		);
	});
});

describe('設定画面のテキストウィンドウの「常に最前面に表示」', () => {
	it('保存されている値を出す', async () => {
		settings.current = { ...view(), textWindowAlwaysOnTop: false };
		const screen = await render(Page);

		await expect.element(screen.getByLabelText(m.settings_draft_always_on_top())).not.toBeChecked();
	});

	it('切り替えると、その値を保存する', async () => {
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_draft_always_on_top()).click();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_draft_always_on_top', { enabled: false })
		);
	});
});

describe('設定画面のテキストウィンドウの「ボタンを表示」', () => {
	it('保存されている値を出す', async () => {
		settings.current = { ...view(), showTextWindowButtons: false };
		const screen = await render(Page);

		await expect.element(screen.getByLabelText(m.settings_draft_buttons())).not.toBeChecked();
	});

	it('切り替えると、その値を保存する', async () => {
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_draft_buttons()).click();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_show_draft_buttons', { enabled: false })
		);
	});
});

describe('設定画面のテキストウィンドウの「ほかのアプリに移ったら非表示にする」', () => {
	it('保存されている値を出す', async () => {
		settings.current = { ...view(), hideTextWindowOnBlur: false };
		const screen = await render(Page);

		await expect.element(screen.getByLabelText(m.settings_hide_draft_on_blur())).not.toBeChecked();
	});

	it('切り替えると、その値を保存する', async () => {
		const screen = await render(Page);

		await screen.getByLabelText(m.settings_hide_draft_on_blur()).click();

		await vi.waitFor(() =>
			expect(invoked).toHaveBeenCalledWith('set_hide_draft_on_blur', { enabled: false })
		);
	});
});

describe('設定画面のテキストウィンドウの「表示するディスプレイ」と「非表示後に入力をクリア」', () => {
	it('選ぶと、その値を保存する', async () => {
		const screen = await render(Page);

		await screen.getByRole('radio', { name: m.settings_draft_display_pointer() }).click();
		await screen.getByLabelText(m.settings_clear_text_after()).selectOptions('5m');

		await vi.waitFor(() => {
			expect(invoked).toHaveBeenCalledWith('set_draft_display', { display: 'pointer' });
			expect(invoked).toHaveBeenCalledWith('set_clear_draft_after', { after: '5m' });
		});
	});

	it('Linux では、表示するディスプレイを選べない', async () => {
		settings.current = { ...view(), platform: 'linux' };
		const screen = await render(Page);

		await expect.element(screen.getByLabelText(m.settings_clear_text_after())).toBeVisible();
		await expect
			.element(screen.getByRole('radio', { name: m.settings_draft_display_pointer() }))
			.not.toBeInTheDocument();
	});
});

describe('設定画面の定型文の編集・絞り込み', () => {
	beforeEach(() => {
		invoked.mockImplementation((command, args) => Promise.resolve(savedRows(command, args)));
	});

	/** set_snippets に渡された定型文の並び */
	const savedSnippets = () =>
		callsOf(invoked, 'set_snippets').map(([, args]) => (args as { snippets: Snippet[] }).snippets);

	/** 絞り込みの欄が出る6件。当てる行は「要約」 */
	const sixSnippets = () => [
		...['A', 'B', 'C', 'D', 'E'].map((name) => newSnippet(name, name.toLowerCase())),
		newSnippet('要約', 'まとめて')
	];

	it('定型文を打って別の分類へ移り、戻っても、打った内容が残り、続けて打った内容で保存する', async () => {
		// 名前も本文も空の行は読み込みで捨てるので、本文を入れておく
		settings.current = { ...view(), snippets: [newSnippet('', 'x')] };
		const screen = await renderAt(m.settings_category_snippets);
		await openRows(screen);

		await screen.getByLabelText(m.settings_snippets_name()).fill('要約');
		await screen.getByRole('tab', { name: m.settings_category_general() }).click();
		await screen.getByRole('tab', { name: m.settings_category_snippets() }).click();

		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveValue('要約');
		await screen.getByLabelText(m.settings_snippets_body()).fill('要約してください。');

		const saved = savedSnippets();
		expect(saved.at(-1)).toEqual([newSnippet('要約', '要約してください。')]);
		expect(saved.every((snippets) => snippets.length === 1)).toBe(true);
	});

	it('空白だけの名前は本文を見出しと操作名に使う', async () => {
		settings.current = { ...view(), snippets: [newSnippet('   ', '本文')] };
		const screen = await renderAt(m.settings_category_snippets);
		await expect
			.element(screen.getByRole('button', { name: m.settings_row_menu({ name: '本文' }) }))
			.toBeVisible();
		expect(screen.getByText('本文').elements()).toHaveLength(1);
	});

	it('どの行にもスイッチを出し、切ると、消さずに使わない定型文として保存する', async () => {
		const a = newSnippet('A', 'a');
		const greeting = newSnippet('挨拶', 'お疲れさまです。');
		settings.current = { ...view(), snippets: [a, greeting] };
		const screen = await renderAt(m.settings_category_snippets);

		await expect
			.element(screen.getByRole('switch', { name: m.settings_snippets_enabled({ name: '挨拶' }) }))
			.toBeVisible();
		await screen.getByRole('switch', { name: m.settings_snippets_enabled({ name: 'A' }) }).click();

		expect(invoked).toHaveBeenLastCalledWith('set_snippets', {
			snippets: [{ ...a, enabled: false }, greeting]
		});
	});

	it('6件からは絞り込みの欄を出し、名前か本文で絞り込む。絞り込んでいる間は並べ替えを出さない', async () => {
		settings.current = { ...view(), snippets: sixSnippets() };
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('searchbox', { name: m.settings_snippets_filter() }).fill('まとめ');

		await expect.element(screen.getByRole('button', { name: /^要約/ })).toBeVisible();
		expect(screen.getByRole('button', { name: 'A a' }).all()).toHaveLength(0);
		expect(screen.getByLabelText(m.settings_reorder_drag()).all()).toHaveLength(0);
		// 絞り込んでいる間は、メニューに移動を出さず削除だけにする
		await screen.getByRole('button', { name: m.settings_row_menu({ name: '要約' }) }).click();
		await expect
			.element(screen.getByRole('menuitem', { name: m.settings_row_remove() }))
			.toBeVisible();
		expect(screen.getByRole('menuitem').all()).toHaveLength(1);
	});

	it('絞り込んだ行を書き換えて当たらなくなっても、語を変えるまで出したままにする', async () => {
		settings.current = { ...view(), snippets: sixSnippets() };
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('searchbox', { name: m.settings_snippets_filter() }).fill('まとめ');
		await screen.getByRole('button', { name: /^要約/ }).click();

		await screen.getByLabelText(m.settings_snippets_name()).fill('短く');
		await screen.getByLabelText(m.settings_snippets_body()).fill('短く');

		await expect.element(screen.getByLabelText(m.settings_snippets_name())).toHaveValue('短く');
	});

	it('絞り込んだまま件数が減っても欄を出し続け、当たる行がなければその旨を出す', async () => {
		settings.current = { ...view(), snippets: sixSnippets() };
		const screen = await renderAt(m.settings_category_snippets);
		const filter = screen.getByRole('searchbox', { name: m.settings_snippets_filter() });
		await filter.fill('まとめ');

		await chooseFromRowMenu(screen, '要約', m.settings_row_remove());

		await expect.element(screen.getByText(m.settings_filter_no_match())).toBeVisible();
		await expect.element(filter).toHaveValue('まとめ');
	});

	it('名前も本文も空の行は、「未入力」と出す', async () => {
		const screen = await renderAt(m.settings_category_snippets);
		await screen.getByRole('button', { name: m.settings_snippets_add() }).click();

		await expect
			.element(screen.getByRole('button', { name: m.settings_row_empty(), exact: true }))
			.toBeVisible();
	});
});
