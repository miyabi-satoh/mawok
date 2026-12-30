// 紹介とストアの画面の場面で使う設定とテキスト (DEVELOPMENT.md「紹介とストアの画面を撮る」)。Windows・Linux・macOS の
// 場面 (<OS>-scenes.mjs) が同じものを使う。テキスト・定型文・履歴は、どれもテスト用の文 (実在の人や組織・個人の情報を入れない)

/** 置き換え辞書・定型文の組を、設定のファイルの行の形にする */
export const replacementRows = (rows) => rows.map(([from, to]) => ({ enabled: true, from, to }));
export const snippetRows = (rows) => rows.map(([name, body]) => ({ body, enabled: true, name }));

/** 引数で選んだ場面の名前 (intro・store)。省くと両方 */
export function requestedScenes() {
	const known = ['intro', 'store'];
	const requested = process.argv.slice(2);
	for (const scene of requested) {
		if (!known.includes(scene))
			throw new Error(`場面がありません: ${scene} (あるもの: ${known.join('・')})`);
	}
	return requested.length > 0 ? requested : known;
}

/** ストアの画面写真で使う設定 */
export const storeSettings = (lang) => ({
	language: lang,
	theme: 'light',
	show_text_window_buttons: true,
	hide_text_window_on_blur: false
});

/** 紹介のページ (amiiby-site) の画像と動画 */
export const INTRO = {
	settings: {
		language: 'ja',
		theme: 'light',
		show_text_window_buttons: true,
		text_window_always_on_top: true,
		hide_text_window_on_blur: true,
		trim_trailing_whitespace: true,
		punctuation_style: 'kutouten',
		alphabet_width: 'half',
		digit_width: 'half'
	},
	replacements: [
		['えー、', ''],
		['あのー、', '']
	],
	draftText:
		'明日の打ち合わせの件です。\n資料は共有フォルダーに置きました。\n事前に目を通していただけると助かります。',
	flowText: '来週の打ち合わせの案内を、丁寧なメールの文にしてください。',
	cleanupText: 'えー、来週のＭＴＧは１０時からで，あのー、資料はＡ４で３部お願いします．　'
};

/** Microsoft Store の画面写真 (knowledge の microsoft-store-listing.md「スクリーンショット」の並び) */
export const STORE = {
	ja: {
		text: 'えーと、明日の打ち合わせは 10 時からに変更になりました。\n資料は共有ホルダーに置いてあります。\n確認して下さい。',
		replacements: [
			['下さい', 'ください'],
			['打ち合わせ', 'ミーティング'],
			['えーと、', ''],
			['共有ホルダー', '共有フォルダー']
		],
		snippets: [
			['あいさつ: お礼', 'ご連絡ありがとうございます。'],
			['あいさつ: 了解', '承知しました。確認して返信します。'],
			['あいさつ: 催促', '先日の件、その後いかがでしょうか。']
		],
		history: [
			'明日は在宅で作業します。',
			'資料の最新版を共有フォルダーに置きました。',
			'お疲れさまです。',
			'資料の確認をお願いできますか。',
			'了解しました。'
		],
		historyFilter: '資料',
		snippetFilter: 'あいさつ',
		categories: { copy: 'コピーの整え', general: '一般' }
	},
	en: {
		text: "Tomorrow's meeting has moved to 10 AM, um, so please check teh new invite.\nThe slides are in the shared folder.\nPlease take a look asap.",
		replacements: [
			['e.g.', 'for example'],
			['asap', 'as soon as possible'],
			['um, ', ''],
			['teh', 'the']
		],
		snippets: [
			['Reply: thanks', 'Thanks for getting back to me.'],
			['Reply: received', 'Got it, thank you. I will take a look.'],
			['Reply: follow up', 'Just following up on my previous message.']
		],
		history: [
			'I will work from home tomorrow.',
			'I put the latest slides in the shared folder.',
			'Thanks for your help.',
			'Could you review the slides by Friday?',
			'Sounds good to me.'
		],
		historyFilter: 'slides',
		snippetFilter: 'reply',
		categories: { copy: 'Copy cleanup', general: 'General' }
	}
};
