import { invoke } from '@tauri-apps/api/core';
import { isCloseWindowKey, type Platform } from '#lib/keys.ts';

/**
 * 読むだけの窓（ライセンス・使い方）の keydown。設定ウィンドウと同じく、Esc と Cmd+W（Windows は Ctrl+W）で、
 * close のコマンドを呼んで閉じる
 */
export function closeOnKey(platform: () => Platform, close: string) {
	return (event: KeyboardEvent) => {
		if (isCloseWindowKey(event, platform())) {
			event.preventDefault();
			invoke(close);
		}
	};
}

/** 読むだけの窓に付ける attachment。窓は隠して作られるので、画面を描いてから show のコマンドで表示させる */
export function showWhenRendered(show: string) {
	return () => {
		invoke(show);
	};
}
