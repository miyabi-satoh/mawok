// E2E を始める前に見る、Windows のセッションの状態の決まり (power.mjs の ensureSessionReady が使う)。
// PowerShell を呼ばずに確かめられるよう、読んだ値から判断する所だけをここに置く

/**
 * @typedef {object} SessionState
 * @property {string | null} inputDesktop 入力を受けているデスクトップの名前。開けなければ null
 * @property {boolean} remoteSession リモートデスクトップのセッションか (GetSystemMetrics の SM_REMOTESESSION)
 * @property {number} consoleDisplayState GUID_CONSOLE_DISPLAY_STATE。0: 消えている、1: 点いている、2: 暗くなっている、-1: 読めなかった
 * @property {number} sessionDisplayState GUID_SESSION_DISPLAY_STATUS。値の意味は consoleDisplayState と同じ
 */

/**
 * このセッションで見るべき画面の状態を返す。
 * リモートデスクトップでつないでいる間は、手元の画面 (コンソール) は消えた扱い (0) になるが、
 * テストはリモートのセッションの画面で動くので、セッションの画面の状態を見る
 *
 * @param {SessionState} state
 */
export function displayStateOf(state) {
	return state.remoteSession ? state.sessionDisplayState : state.consoleDisplayState;
}

/**
 * 画面が消えているだけで、マウスを動かせば起こせる状態か。ロック中は外から解除できないので起こさない
 *
 * @param {SessionState} state
 */
export function shouldWakeDisplay(state) {
	return state.inputDesktop === 'Default' && displayStateOf(state) === 0;
}

/**
 * E2E を始められるかを判断する。始められないときは理由の文言を `error` に、
 * 始めてよいが気になる点があるときは `warning` に入れて返す
 *
 * @param {SessionState} state
 * @returns {{ error?: string, warning?: string }}
 */
export function judgeSession(state) {
	if (state.inputDesktop !== 'Default') {
		return {
			error:
				'画面がロックされているため E2E を始められません (入力を受けているデスクトップ: ' +
				`${state.inputDesktop ?? '開けない'})。ロックを解除してから回してください。`
		};
	}
	const displayState = displayStateOf(state);
	if (displayState === 0) {
		return {
			error:
				'画面が消えているため E2E を始められません (スタンバイに入っているかもしれません)。' +
				'画面を点けてから回してください。'
		};
	}
	if (displayState === -1) {
		return {
			warning: '[e2e] 画面が点いているかを確かめられませんでした。点いているものとして続けます。'
		};
	}
	return {};
}
