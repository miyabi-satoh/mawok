// 場面の設定のファイルを書く (Linux と macOS)。書くのに smol-toml を使うので、依存を入れない Windows の VM も読む scene-data.mjs とは分ける
import { writeSettings } from '../../e2e/lib/settings-files.mjs';
import { replacementRows, snippetRows } from './scene-data.mjs';

/** 設定・置き換え辞書・定型文のファイルを、設定の保存先 `dir` に書く。ログイン時の起動はオフにする */
export async function writeSceneSettings(dir, settings, { replacements = [], snippets = [] } = {}) {
	await writeSettings(dir, {
		autostart: false,
		...settings,
		replacements: replacementRows(replacements),
		snippets: snippetRows(snippets)
	});
}
