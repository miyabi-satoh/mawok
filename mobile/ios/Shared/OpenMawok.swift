//! コントロール・ウィジェット・App Shortcuts・アイコンの長押しから、アプリの決まった画面を開く。アプリとウィジェットの両方に入れる

import AppIntents

/// 開く画面
enum MawokScreen: String, AppEnum {
	/// 書きかけの続きを書く
	case write
	/// 書きかけを履歴に入れて、新しく書く
	case new
	case history

	static let typeDisplayRepresentation: TypeDisplayRepresentation = "Screen"
	static let caseDisplayRepresentations: [MawokScreen: DisplayRepresentation] = [
		.write: "Write",
		.new: "New",
		.history: "History",
	]
}

/// アプリが起動し終える前に届いた依頼も、起動した後に受け取れるよう預かる
@MainActor
final class ScreenRequest {
	static let shared = ScreenRequest()

	private var pending: MawokScreen?
	private var handler: ((MawokScreen) -> Void)?

	func send(_ screen: MawokScreen) {
		if let handler { handler(screen) } else { pending = screen }
	}

	func receive(_ handler: @escaping (MawokScreen) -> Void) {
		self.handler = handler
		if let pending { handler(pending) }
		pending = nil
	}
}

struct OpenMawokIntent: OpenIntent {
	static let title: LocalizedStringResource = "Open Mawok"

	@Parameter(title: "Screen")
	var target: MawokScreen

	init() {
		target = .write
	}

	init(target: MawokScreen) {
		self.target = target
	}

	@MainActor
	func perform() async throws -> some IntentResult {
		ScreenRequest.shared.send(target)
		return .result()
	}
}
