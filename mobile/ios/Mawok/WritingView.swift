import SwiftUI
import UniformTypeIdentifiers

/// 書く画面
struct WritingView: View {
	@Environment(AppModel.self) private var model
	@State private var isOpening = false
	@State private var isSaving = false

	var body: some View {
		@Bindable var model = model
		NavigationStack {
			DraftTextArea(editor: model.editor, label: model.words(.textBox))
				.overlay(alignment: .topLeading) { guidance }
				.safeAreaInset(edge: .bottom, spacing: 0) { bottomBar }
				.background(Color(uiColor: .systemBackground))
				.toolbar { topBar }
				.navigationBarTitleDisplayMode(.inline)
		}
		.sheet(item: $model.sheet, onDismiss: model.editor.focus) { sheet in
			switch sheet {
			case .history: HistoryView()
			case .snippets: SnippetPicker()
			case .settings: SettingsView()
			case .manual: NavigationStack { ManualView().withCloseButton() }
			}
		}
		.fileImporter(isPresented: $isOpening, allowedContentTypes: [.data]) { model.openFile($0) }
		.fileExporter(
			isPresented: $isSaving, document: isSaving ? model.fileToSave : nil,
			contentType: .plainText, defaultFilename: model.suggestedFileName
		) { model.savedFile($0) }
		.failureAlert(isActive: model.sheet == nil)
	}

	@ViewBuilder private var guidance: some View {
		if model.editor.isEmpty, let guidance = model.guidance {
			Text(guidance)
				.font(Font(model.editor.guidanceFont))
				.lineSpacing(DraftEditor.lineSpacing)
				.foregroundStyle(Color(uiColor: .guidance))
				.padding(.horizontal, 20)
				.padding(.vertical, 8)
				.allowsHitTesting(false)
				.accessibilityIdentifier("guidance")
		}
	}

	@ToolbarContentBuilder private var topBar: some ToolbarContent {
		ToolbarItem(placement: .topBarLeading) {
			Button(model.words(.history), systemImage: "clock") { model.sheet = .history }
				.accessibilityIdentifier("history")
		}
		ToolbarItemGroup(placement: .topBarTrailing) {
			Button(model.words(.snippets), systemImage: "list.bullet.indent") { model.sheet = .snippets }
				.accessibilityIdentifier("snippets")
			Menu(model.words(.menu), systemImage: "ellipsis") {
				Section {
					Button(model.words(.open), systemImage: "folder") { isOpening = true }
					Button(model.words(.save), systemImage: "square.and.arrow.down") { isSaving = true }.disabled(model.editor.isEmpty)
				}
				Section {
					Button(model.words(.settings), systemImage: "gearshape") { model.sheet = .settings }
					Button(model.words(.manual), systemImage: "questionmark.circle") { model.sheet = .manual }
				}
			}
			.accessibilityIdentifier("menu")
		}
	}

	private var bottomBar: some View {
		VStack(spacing: 10) {
			if let notice = model.notice {
				NoticeView(notice: notice)
					.transition(.opacity)
			}
			HStack(spacing: 10) {
				BarButton(model.words(.new), icon: "square.and.pencil", action: model.startNew)
					.disabled(!model.canStartNew)
					.accessibilityIdentifier("new")
					.raised()
				HStack(spacing: 0) {
					BarButton(model.words(.historyOlder), icon: "chevron.left", action: model.goOlder)
						.disabled(!model.browsing.canGoOlder)
						.accessibilityIdentifier("older")
					BarButton(model.words(.historyNewer), icon: "chevron.right", action: model.goNewer)
						.disabled(!model.browsing.canGoNewer)
						.accessibilityIdentifier("newer")
				}
				.raised()
				Spacer()
				CopyButton()
			}
		}
		.padding(.horizontal, 16)
		.padding(.vertical, 8)
		.animation(.easeOut(duration: 0.2), value: model.notice)
	}
}

private struct BarButton: View {
	@Environment(\.isEnabled) private var isEnabled
	let label: String
	let icon: String
	let action: () -> Void

	init(_ label: String, icon: String, action: @escaping () -> Void) {
		self.label = label
		self.icon = icon
		self.action = action
	}

	var body: some View {
		Button(action: action) {
			Image(systemName: icon)
				.font(.system(size: 18, weight: .medium))
				.frame(width: 46, height: 44)
				.contentShape(.rect)
		}
		.buttonStyle(.plain)
		.foregroundStyle(Color.primary.opacity(isEnabled ? 1 : 0.3))
		.accessibilityLabel(label)
	}
}

private struct CopyButton: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		Button(action: model.copy) {
			// 表示が変わっても幅が変わらないよう、両方の分の場所を取る
			ZStack {
				Label(model.words(.copy), systemImage: "square.on.square").opacity(model.isCopied ? 0 : 1)
				Label(model.words(.copiedButton), systemImage: "checkmark").opacity(model.isCopied ? 1 : 0)
			}
			.font(.headline)
			.lineLimit(1)
		}
		.buttonStyle(CopyButtonStyle(isCopied: model.isCopied))
		.disabled(model.editor.isEmpty)
		.animation(.easeOut(duration: 0.2), value: model.isCopied)
		.accessibilityLabel(model.words(model.isCopied ? .copiedButton : .copy))
		.accessibilityIdentifier("copy")
	}
}

private struct CopyButtonStyle: ButtonStyle {
	@Environment(\.isEnabled) private var isEnabled
	let isCopied: Bool

	func makeBody(configuration: Configuration) -> some View {
		configuration.label
			.padding(.horizontal, 20)
			.frame(minHeight: 44)
			.foregroundStyle(.white)
			.background(Color.brand.opacity(isEnabled || isCopied ? 1 : 0.35), in: .capsule)
			.opacity(configuration.isPressed ? 0.7 : 1)
			.contentShape(.capsule)
	}
}

private struct NoticeView: View {
	let notice: Notice

	var body: some View {
		Text(notice.message)
			.foregroundStyle(.white)
			.padding(.horizontal, 20)
			.frame(minHeight: 44)
			.background(Color(white: 0.2), in: .capsule)
	}
}

/// 保存する書きかけ
struct TextFile: FileDocument {
	static let readableContentTypes = [UTType.plainText]

	let contents: Data

	init(contents: Data) { self.contents = contents }

	init(configuration: ReadConfiguration) throws {
		contents = configuration.file.regularFileContents ?? Data()
	}

	func fileWrapper(configuration _: WriteConfiguration) throws -> FileWrapper {
		FileWrapper(regularFileWithContents: contents)
	}
}

extension Color {
	/// 「コピー」の色。アイコンの地と同じ紺
	static let brand = Color(
		uiColor: UIColor {
			$0.userInterfaceStyle == .dark
				? UIColor(red: 0.27, green: 0.44, blue: 0.56, alpha: 1)
				: UIColor(red: 0.18, green: 0.29, blue: 0.37, alpha: 1)
		})
}

extension View {
	/// 紙面から浮いたボタンの地。iOS 26 からは OS のガラス、それより前は似た見た目にする
	@ViewBuilder func raised() -> some View {
		if #available(iOS 26, *) {
			glassEffect(.regular.interactive(), in: .capsule)
		} else {
			background(.regularMaterial, in: .capsule)
				.overlay(Capsule().strokeBorder(.quaternary, lineWidth: 0.5))
				.shadow(color: .black.opacity(0.08), radius: 6, y: 2)
		}
	}

	/// シートの右上の「閉じる」
	func withCloseButton() -> some View { modifier(CloseButton()) }

	/// 失敗の知らせ。シートを出している間は、シートの側が出す
	func failureAlert(isActive: Bool = true) -> some View { modifier(FailureAlert(isActive: isActive)) }
}

private struct CloseButton: ViewModifier {
	@Environment(AppModel.self) private var model

	func body(content: Content) -> some View {
		content.toolbar {
			ToolbarItem(placement: .topBarTrailing) {
				Button(model.words(.close), systemImage: "xmark") { model.sheet = nil }
					.accessibilityIdentifier("close")
			}
		}
	}
}

private struct FailureAlert: ViewModifier {
	@Environment(AppModel.self) private var model
	let isActive: Bool

	func body(content: Content) -> some View {
		let isShown = Binding(
			get: { isActive && model.failure != nil },
			set: { if !$0 { model.failure = nil } })
		content.alert(model.failure?.title ?? "", isPresented: isShown, presenting: model.failure) { _ in
			Button(model.words(.close), role: .cancel) {}
		} message: { failure in
			if !failure.detail.isEmpty { Text(failure.detail) }
		}
	}
}
