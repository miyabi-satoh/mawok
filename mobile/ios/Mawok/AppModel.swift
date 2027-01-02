import OSLog
import SwiftUI

/// 出しているシート
enum Sheet: String, Identifiable {
	case history, snippets, settings, manual

	var id: Self { self }
}

/// 入力欄の下に短い間出す知らせ
struct Notice: Equatable {
	let id = UUID()
	var message: String

	static func == (one: Notice, other: Notice) -> Bool { one.id == other.id }
}

/// 画面に出す失敗
struct Failure {
	var title: String
	var detail: String
}

/// 画面の状態と操作。ロジックは Rust（crates/mobile）にあり、ここは OS の機能と画面をつなぐ
@MainActor @Observable
final class AppModel {
	let editor = DraftEditor()
	private(set) var browsing = Browsing(canGoOlder: false, canGoNewer: false)
	private(set) var notice: Notice?
	/// コピーした直後か。短い間、「コピー」のボタンに出す
	private(set) var isCopied = false
	var failure: Failure?
	var sheet: Sheet?
	/// 変えると、少し置いてから保存する。文字を打つたびに書かないため
	var settings: Settings {
		didSet {
			guard settings != oldValue else { return }
			applySettings()
			saveSettings.schedule(after: .milliseconds(500)) { [weak self] in self?.storeSettings() }
		}
	}

	@ObservationIgnored private let core: Mawok
	@ObservationIgnored private var saveDraft = Delayed()
	@ObservationIgnored private var saveSettings = Delayed()
	@ObservationIgnored private var hideNotice = Delayed()
	@ObservationIgnored private var hideCopied = Delayed()
	@ObservationIgnored private var isAway = false

	init(root: URL) {
		startLogging(sink: SystemLog())
		Self.removeExports()
		core = Mawok.open(root: root.path(percentEncoded: false))
		settings = core.settings()
		editor.onEdit = { [weak self] in self?.edited() }
		editor.onCopy = { [weak self] in self?.copy() }
		applySettings()
		show(core.start())
	}

	// MARK: 文言

	var lang: Lang {
		resolveLanguage(setting: settings.language, system: Locale.preferredLanguages.first ?? "en")
	}

	func words(_ key: Wording) -> String {
		wording(key: key, lang: lang)
	}

	func words(_ key: Wording, _ args: [String: String]) -> String {
		wordingWith(key: key, lang: lang, args: args)
	}

	// MARK: 書く画面

	/// 入力欄の案内。出さない設定なら nil
	var guidance: String? {
		let text = settings.guidance ?? words(.guidance)
		return text.isEmpty ? nil : text
	}

	var canStartNew: Bool { !editor.isEmpty || browsing.canGoNewer }

	func copy() {
		editor.finishComposition()
		let written = editor.text
		guard !written.isEmpty else { return }
		let formatted = core.copy(current: written)
		show("")
		guard let formatted else { return }
		Clipboard.write(formatted, keepOnDevice: settings.keepClipboardOnDevice)
		isCopied = true
		hideCopied.schedule(after: Self.copiedDuration) { [weak self] in self?.isCopied = false }
		UIAccessibility.post(notification: .announcement, argument: words(.copied))
	}

	private static var copiedDuration: Duration {
		#if DEBUG
			// マシンが混んでいると、UI テストが見る前に消える
			if DataFolder.isTest { return .seconds(60) }
		#endif
		return .seconds(2)
	}

	func startNew() {
		guard canStartNew else { return }
		core.setAside(current: editor.takeText())
		show("")
	}

	func goOlder() {
		core.older(current: editor.takeText()).map(show)
	}

	func goNewer() {
		editor.finishComposition()
		core.newer().map(show)
	}

	func insert(_ snippet: SnippetRow) {
		sheet = nil
		editor.insert(snippet.body)
	}

	func open(_ screen: MawokScreen) {
		switch screen {
		case .write:
			sheet = nil
		case .new:
			sheet = nil
			startNew()
		case .history:
			sheet = .history
		}
		if sheet == nil { editor.focus() }
	}

	func leave() {
		isAway = true
		editor.finishComposition()
		saveSettings.runNow()
		saveDraft.cancel()
		core.leave(current: editor.text)
	}

	func comeBack() {
		guard isAway else { return }
		isAway = false
		core.comeBack(current: editor.text).map(show)
		if sheet == nil { editor.focus() }
	}

	// MARK: ファイル

	func openFile(_ result: Result<URL, any Error>) {
		do {
			let contents = try result.get().readingWithAccess { try Data(contentsOf: $0) }
			show(try core.openFile(contents: contents, current: editor.takeText()))
		} catch MawokError.NotUtf8 {
			failure = Failure(title: words(.openFailed), detail: words(.notUtf8))
		} catch {
			fail(.openFailed, error)
		}
	}

	var fileToSave: TextFile { TextFile(contents: fileContents(current: editor.text)) }

	var suggestedFileName: String { suggestedName(current: editor.text, lang: lang) }

	func savedFile(_ result: Result<URL, any Error>) {
		switch result {
		case .success(let url):
			post(Notice(message: words(.saved, ["name": url.lastPathComponent])))
		case .failure(let error):
			fail(.saveFailed, error)
		}
	}

	// MARK: 履歴と定型文

	func historyRows(_ query: String) -> [HistoryRow] { core.historyRows(query: query) }

	func choose(_ row: HistoryRow) {
		core.chooseHistory(id: row.id, current: editor.takeText()).map(show)
		sheet = nil
	}

	func delete(_ row: HistoryRow) {
		Self.removeExports()
		showReplacement(core.deleteHistory(id: row.id))
	}

	/// 留められなければ false
	func togglePin(_ row: HistoryRow) -> Bool { core.togglePin(id: row.id) }

	func clearHistory() {
		Self.removeExports()
		showReplacement(core.clearHistory())
	}

	func snippetRows(_ query: String) -> [SnippetRow] { core.snippetRows(query: query) }

	/// 選択範囲か、選んでいなければ全体を定型文に登録する
	func registerSnippet(name: String) {
		sheet = nil
		do {
			let added = try core.registerSnippet(name: name, body: editor.selectedText ?? editor.text)
			settings = core.settings()
			post(Notice(message: words(added ? .snippetRegistered : .snippetAlreadyRegistered)))
		} catch {
			fail(.snippetRegisterFailed, error)
		}
	}

	// MARK: 設定

	func flushSettings() { saveSettings.runNow() }

	/// 設定のシートを閉じたとき。追加したまま何も入力していない行は残さない
	func closeSettings() {
		settings.snippets.removeAll(where: \.isBlank)
		settings.replacements.removeAll(where: \.isBlank)
		flushSettings()
	}

	/// 履歴の件数を変える。変えられなければ、画面に出す理由を返す
	func setHistorySize(_ size: UInt16) -> String? {
		flushSettings()
		var changed = settings
		changed.historySize = size
		do {
			let draft = try core.saveSettings(settings: changed)
			settings = changed
			Self.removeExports()
			showReplacement(draft)
			return nil
		} catch MawokError.HistorySizeBelowPinned(let pinned) {
			return words(.historySizeBelowPinned, ["count": String(pinned)])
		} catch {
			return words(.settingsFailed)
		}
	}

	private static let exports = URL.temporaryDirectory.appending(path: "exports")

	/// 渡し終えた ZIP を消す。履歴の本文が入っているため。共有シートが閉じた後も、渡した先のアプリが読んでいることがあるので、
	/// 閉じたときには消さない
	private static func removeExports() {
		try? FileManager.default.removeItem(at: exports)
	}

	/// 設定と履歴の ZIP を一時フォルダーに作る。作れなければ nil
	func makeExport() -> URL? {
		flushSettings()
		Self.removeExports()
		// 展開したフォルダーの名前にもなる。PC 版の保存先に選んだ前のフォルダーと重ならないよう、秒まで入れる
		let date = Date.now.formatted(
			Date.ISO8601FormatStyle(timeSeparator: .omitted, timeZone: .current)
				.year().month().day().time(includingFractionalSeconds: false))
		let url = Self.exports.appending(path: "Mawok-\(date).zip")
		do {
			try FileManager.default.createDirectory(at: Self.exports, withIntermediateDirectories: true)
			try core.export(path: url.path(percentEncoded: false))
			return url
		} catch {
			fail(.exportFailed, error)
			return nil
		}
	}

	/// 選んだ ZIP を読み、インポートすると変わるものと一緒に返す。読めなければ、知らせて nil
	func readImport(_ result: Result<URL, any Error>) -> (file: ImportFile, changes: [String])? {
		flushSettings()
		do {
			let file = try result.get().readingWithAccess {
				try ImportFile.read(path: $0.path(percentEncoded: false))
			}
			return (file, core.importChanges(file: file, lang: lang).lines)
		} catch {
			Logger.app.warning("couldn't read the import: \(error)")
			failure = Failure(title: words(.importFailed), detail: words(.importUnreadable))
			return nil
		}
	}

	/// 入れられたかを返す
	func finishImport(_ file: ImportFile) -> Bool {
		do {
			let draft = try core.import(file: file)
			settings = core.settings()
			showReplacement(draft)
			return true
		} catch {
			fail(.importFailed, error)
			return false
		}
	}

	func applyTheme() {
		let style: UIUserInterfaceStyle =
			switch settings.theme {
			case .system: .unspecified
			case .light: .light
			case .dark: .dark
			}
		for case let scene as UIWindowScene in UIApplication.shared.connectedScenes {
			for window in scene.windows { window.overrideUserInterfaceStyle = style }
		}
	}

	// MARK: 内側

	/// 入力欄を替えて、書きかけとして残す
	private func show(_ text: String) {
		isCopied = false
		editor.replaceAll(with: text)
		highlight()
		updateBrowsing()
		saveDraft.cancel()
		core.saveDraft(current: text)
	}

	/// 履歴が変わった後。出していた履歴が無くなって、替わりに出すもの（`draft`）があれば、入力欄に出す
	private func showReplacement(_ draft: String?) {
		if let draft { show(draft) } else { updateBrowsing() }
	}

	private func edited() {
		isCopied = false
		core.edited()
		updateBrowsing()
		highlight()
		// 打ち続けている間も書く。打つたびに予定し直すと、手を止めるまで1度も書かない
		guard !saveDraft.isScheduled else { return }
		saveDraft.schedule(after: .milliseconds(300)) { [weak self] in
			guard let self else { return }
			core.saveDraft(current: editor.text)
		}
	}

	private func highlight() {
		editor.highlight(
			settings.replacements.isEmpty ? [] : core.replacementMatches(current: editor.text))
	}

	private func updateBrowsing() {
		let latest = core.browsing()
		if latest != browsing { browsing = latest }
	}

	private func applySettings() {
		editor.apply(settings)
		highlight()
		applyTheme()
	}

	private func storeSettings() {
		do {
			try core.saveSettings(settings: settings).map(show)
			// 置き換え辞書の強調は、保存した設定で決まる
			highlight()
		} catch {
			settings = core.settings()
			// 読み直した設定を、もう一度保存しない
			saveSettings.cancel()
			fail(.settingsFailed, error)
		}
	}

	private func post(_ notice: Notice) {
		self.notice = notice
		UIAccessibility.post(notification: .announcement, argument: notice.message)
		hideNotice.schedule(after: .seconds(3)) { [weak self] in self?.notice = nil }
	}

	private func fail(_ title: Wording, _ error: any Error) {
		// 理由は OS の原文なので、画面に出さずにログに残す
		Logger.app.warning("\(String(describing: title)): \(error)")
		failure = Failure(title: words(title), detail: "")
	}
}

/// 後で1回だけ行うこと。予定し直すと、前の予定は取り消す
@MainActor
final class Delayed {
	private var task: Task<Void, Never>?
	private var action: (() -> Void)?

	var isScheduled: Bool { action != nil }

	func schedule(after delay: Duration, _ action: @escaping () -> Void) {
		task?.cancel()
		self.action = action
		task = Task { [weak self] in
			try? await Task.sleep(for: delay)
			if !Task.isCancelled { self?.runNow() }
		}
	}

	/// 予定があれば、待たずに行う
	func runNow() {
		let action = action
		cancel()
		action?()
	}

	func cancel() {
		task?.cancel()
		task = nil
		action = nil
	}
}

extension Logger {
	static let app = Logger(subsystem: "com.amiiby.mawok", category: "app")
}

/// Rust のログを、OS のログへ書く
private final class SystemLog: LogSink {
	func write(isProblem: Bool, message: String) {
		if isProblem {
			Logger.app.warning("\(message, privacy: .public)")
		} else {
			Logger.app.info("\(message, privacy: .public)")
		}
	}
}

extension URL {
	/// 「ファイル」で選んだものは、許可を得ている間だけ読める
	func readingWithAccess<T>(_ read: (URL) throws -> T) rethrows -> T {
		let granted = startAccessingSecurityScopedResource()
		defer { if granted { stopAccessingSecurityScopedResource() } }
		return try read(self)
	}
}
