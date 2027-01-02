import SwiftUI
import UniformTypeIdentifiers

/// 設定のシート。1枚に小見出しで分けて並べる
struct SettingsView: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		NavigationStack {
			Form {
				CopySection()
				SnippetsSection()
				ClipboardSection()
				HistorySection()
				TextSection()
				AppearanceSection()
				DataSection()
				AboutSection()
			}
			.navigationTitle(model.words(.settings))
			.navigationBarTitleDisplayMode(.inline)
			.withCloseButton()
		}
		.onDisappear(perform: model.closeSettings)
		.failureAlert()
	}
}

private struct CopySection: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		@Bindable var model = model
		Section(model.words(.sectionCopy)) {
			Picker(model.words(.punctuation), selection: $model.settings.punctuation) {
				Text(model.words(.widthKeep)).tag(PunctuationStyle.keep)
				Text(verbatim: "、。").tag(PunctuationStyle.kutouten)
				Text(verbatim: "，．").tag(PunctuationStyle.comma)
			}
			width(.alphabet, $model.settings.alphabet)
			width(.digit, $model.settings.digit)
			width(.space, $model.settings.space)
			width(.symbol, $model.settings.symbol)
			Picker(model.words(.katakana), selection: $model.settings.katakana) {
				Text(model.words(.widthKeep)).tag(KatakanaWidth.keep)
				Text(model.words(.widthFull)).tag(KatakanaWidth.full)
			}
			Toggle(model.words(.trimTrailing), isOn: $model.settings.trimTrailingWhitespace)
			NavigationLink {
				ReplacementsView()
			} label: {
				LabeledContent(
					model.words(.replacements), value: String(model.settings.replacements.count))
			}
			.accessibilityIdentifier("replacements")
		}
	}

	private func width(_ label: Wording, _ value: Binding<WidthStyle>) -> some View {
		Picker(model.words(label), selection: value) {
			Text(model.words(.widthKeep)).tag(WidthStyle.keep)
			Text(model.words(.widthHalf)).tag(WidthStyle.half)
			Text(model.words(.widthFull)).tag(WidthStyle.full)
		}
	}
}

private struct SnippetsSection: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		Section(model.words(.snippets)) {
			NavigationLink {
				SnippetsView()
			} label: {
				LabeledContent(model.words(.snippets), value: String(model.settings.snippets.count))
			}
			.accessibilityIdentifier("snippets-settings")
		}
	}
}

private struct ClipboardSection: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		@Bindable var model = model
		Section {
			Toggle(model.words(.keepClipboard), isOn: $model.settings.keepClipboardOnDevice)
		} header: {
			Text(model.words(.sectionClipboard))
		} footer: {
			Text(model.words(.keepClipboardDescription))
		}
	}
}

private struct HistorySection: View {
	@Environment(AppModel.self) private var model
	@State private var size = ""
	@State private var problem: String?
	@State private var isClearing = false
	@FocusState private var isEditing: Bool

	var body: some View {
		Section {
			LabeledContent(model.words(.historySize)) {
				TextField("", text: $size)
					.keyboardType(.numberPad)
					.multilineTextAlignment(.trailing)
					.focused($isEditing)
					.accessibilityLabel(model.words(.historySize))
					.accessibilityIdentifier("history-size")
					.onChange(of: model.settings.historySize, initial: true) { _, latest in
						size = String(latest)
					}
					.onChange(of: isEditing) { _, isEditing in
						if !isEditing { commit() }
					}
					.onDisappear(perform: commit)
					.toolbar {
						// 数字のキーボードには、入力を終えるキーがない
						ToolbarItemGroup(placement: .keyboard) {
							if isEditing {
								Spacer()
								Button(model.words(.close), systemImage: "checkmark") { isEditing = false }
							}
						}
					}
			}
			Button(model.words(.clearHistory), role: .destructive) { isClearing = true }
				.accessibilityIdentifier("clear-history")
				.alert(model.words(.clearHistoryTitle), isPresented: $isClearing) {
					Button(model.words(.clearHistoryConfirm), role: .destructive, action: model.clearHistory)
					Button(model.words(.cancel), role: .cancel) {}
				} message: {
					Text(model.words(.clearHistoryDescription))
				}
		} header: {
			Text(model.words(.history))
		} footer: {
			if let problem { Text(problem).foregroundStyle(.red) }
		}
	}

	private func commit() {
		// 数でないものと、大きすぎる数は、前の件数に戻す
		guard let number = UInt16(size) else {
			size = String(model.settings.historySize)
			return
		}
		guard number != model.settings.historySize else {
			problem = nil
			return
		}
		problem = model.setHistorySize(number)
		if problem != nil { size = String(model.settings.historySize) }
	}
}

private struct TextSection: View {
	@Environment(AppModel.self) private var model
	private let defaults = draftDefaults()

	var body: some View {
		@Bindable var model = model
		let settings = model.settings
		Section {
			Stepper(
				value: $model.settings.textFontSize, in: defaults.minFontSize...defaults.maxFontSize
			) {
				LabeledContent(model.words(.fontSize), value: String(settings.textFontSize))
			}
			NavigationLink {
				FontView()
			} label: {
				LabeledContent(model.words(.font), value: fontName(settings.textFontFamily, model))
			}
			NavigationLink {
				TextColorView()
			} label: {
				let isDefault = settings.textColorLight.isEmpty && settings.textColorDark.isEmpty
				LabeledContent(
					model.words(.textColor),
					value: model.words(isDefault ? .textColorDefault : .textColorCustom))
			}
			NavigationLink(model.words(.inputGuidance)) { GuidanceView() }
			Picker(model.words(.clearTextAfter), selection: $model.settings.clearTextAfter) {
				Text(model.words(.clearNever)).tag(ClearTextAfter.never)
				Text(model.words(.clear30s)).tag(ClearTextAfter.seconds30)
				Text(model.words(.clear1m)).tag(ClearTextAfter.minutes1)
				Text(model.words(.clear5m)).tag(ClearTextAfter.minutes5)
				Text(model.words(.clear15m)).tag(ClearTextAfter.minutes15)
				Text(model.words(.clear1h)).tag(ClearTextAfter.hours1)
			}
		} header: {
			Text(model.words(.sectionText))
		} footer: {
			Text(model.words(.clearTextAfterDescription))
		}
	}
}

/// 押すとシートが開く行。画面の中で移る行（NavigationLink）と同じ見た目にする
private struct ValueRow: View {
	let label: String
	let value: String

	var body: some View {
		LabeledContent {
			HStack(spacing: 8) {
				Text(value)
				Image(systemName: "chevron.right")
					.font(.footnote.weight(.semibold))
					.foregroundStyle(.tertiary)
					.accessibilityHidden(true)
			}
		} label: {
			Text(label).foregroundStyle(Color.primary)
		}
		.contentShape(.rect)
	}
}

/// 設定してあるフォントの名前。なければ「システム」
@MainActor
private func fontName(_ family: String, _ model: AppModel) -> String {
	fontNames(setting: family).first ?? model.words(.fontSystem)
}

/// 「システム」に戻すボタンと、OS のフォントの一覧
private struct FontView: View {
	@Environment(AppModel.self) private var model
	@State private var isPicking = false

	var body: some View {
		let family = model.settings.textFontFamily
		Form {
			Button { isPicking = true } label: {
				ValueRow(label: model.words(.font), value: fontName(family, model))
			}
			.accessibilityIdentifier("font")
			.sheet(isPresented: $isPicking) {
				FontPicker(selected: fontNames(setting: family).first) { name in
					if let name { model.settings.textFontFamily = name }
					isPicking = false
				}
				.ignoresSafeArea()
			}
			Button(model.words(.resetToDefault)) { model.settings.textFontFamily = "" }
				.disabled(family.isEmpty)
		}
		.navigationTitle(model.words(.font))
	}
}

/// OS のフォントの一覧。選ばずに閉じたら nil を渡す
private struct FontPicker: UIViewControllerRepresentable {
	let selected: String?
	let onPick: (String?) -> Void

	func makeUIViewController(context: Context) -> UIFontPickerViewController {
		let picker = UIFontPickerViewController()
		picker.delegate = context.coordinator
		picker.selectedFontDescriptor = selected.map {
			UIFontDescriptor(fontAttributes: [.family: $0])
		}
		return picker
	}

	func updateUIViewController(_: UIFontPickerViewController, context _: Context) {}

	func makeCoordinator() -> Coordinator { Coordinator(onPick: onPick) }

	final class Coordinator: NSObject, UIFontPickerViewControllerDelegate {
		let onPick: (String?) -> Void

		init(onPick: @escaping (String?) -> Void) { self.onPick = onPick }

		func fontPickerViewControllerDidPickFont(_ picker: UIFontPickerViewController) {
			guard let descriptor = picker.selectedFontDescriptor else { return }
			onPick(UIFont(descriptor: descriptor, size: 0).familyName)
		}

		func fontPickerViewControllerDidCancel(_: UIFontPickerViewController) { onPick(nil) }
	}
}

private struct TextColorView: View {
	@Environment(AppModel.self) private var model
	private let defaults = draftDefaults()

	var body: some View {
		@Bindable var model = model
		Form {
			Section {
				picker(.textColorLight, $model.settings.textColorLight, defaults.textColorLight)
				picker(.textColorDark, $model.settings.textColorDark, defaults.textColorDark)
			}
			Button(model.words(.resetToDefault)) {
				model.settings.textColorLight = ""
				model.settings.textColorDark = ""
			}
			.disabled(model.settings.textColorLight.isEmpty && model.settings.textColorDark.isEmpty)
		}
		.navigationTitle(model.words(.textColor))
	}

	private func picker(
		_ label: Wording, _ hex: Binding<String>, _ standard: String
	) -> some View {
		ColorPicker(
			model.words(label),
			selection: Binding(
				get: { Color(uiColor: .text(hex.wrappedValue, standard: standard)) },
				set: { hex.wrappedValue = UIColor($0).hex }),
			supportsOpacity: false)
	}
}

private struct GuidanceView: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		@Bindable var model = model
		Form {
			Section {
				TextField(
					"",
					text: Binding(
						get: { model.settings.guidance ?? model.words(.guidance) },
						set: { model.settings.guidance = $0 }),
					axis: .vertical
				)
				.accessibilityLabel(model.words(.inputGuidance))
			}
			Button(model.words(.resetToDefault)) { model.settings.guidance = nil }
				.disabled(model.settings.guidance == nil)
		}
		.navigationTitle(model.words(.inputGuidance))
	}
}

private struct AppearanceSection: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		@Bindable var model = model
		Section(model.words(.sectionAppearance)) {
			Picker(model.words(.theme), selection: $model.settings.theme) {
				Text(model.words(.themeSystem)).tag(Theme.system)
				Text(model.words(.themeLight)).tag(Theme.light)
				Text(model.words(.themeDark)).tag(Theme.dark)
			}
			Picker(model.words(.language), selection: $model.settings.language) {
				Text(model.words(.languageSystem)).tag(Language.system)
				Text(verbatim: "日本語").tag(Language.ja)
				Text(verbatim: "English").tag(Language.en)
			}
		}
	}
}

// 画面や確認を出す指定は、Section でなく行に付ける。Section に付けると中の行の数だけ重なり、出たそばから閉じる
private struct DataSection: View {
	@Environment(AppModel.self) private var model
	@State private var exported: Exported?
	@State private var isChoosing = false
	@State private var pending: Pending?
	@State private var isImported = false

	private struct Exported: Identifiable {
		let url: URL
		var id: URL { url }
	}

	private struct Pending {
		let file: ImportFile
		let changes: [String]
	}

	var body: some View {
		Section(model.words(.sectionData)) {
			Button(model.words(.export)) { exported = model.makeExport().map(Exported.init) }
				.accessibilityIdentifier("export")
				.sheet(item: $exported) { ShareSheet(url: $0.url) }
			Button(model.words(.import)) { isChoosing = true }
				.accessibilityIdentifier("import")
				.fileImporter(isPresented: $isChoosing, allowedContentTypes: [.zip]) { result in
					pending = model.readImport(result).map { Pending(file: $0.file, changes: $0.changes) }
				}
				.alert(
					model.words(.importTitle),
					isPresented: Binding(get: { pending != nil }, set: { if !$0 { pending = nil } }),
					presenting: pending
				) { pending in
					if pending.changes.isEmpty {
						Button(model.words(.close), role: .cancel) {}
					} else {
						Button(model.words(.importConfirm)) { isImported = model.finishImport(pending.file) }
						Button(model.words(.cancel), role: .cancel) {}
					}
				} message: { pending in
					Text(
						pending.changes.isEmpty
							? model.words(.importSame) : pending.changes.joined(separator: "\n"))
				}
				.alert(model.words(.imported), isPresented: $isImported) {
					Button(model.words(.close), role: .cancel) {}
				}
		}
	}
}

private struct ShareSheet: UIViewControllerRepresentable {
	let url: URL

	func makeUIViewController(context _: Context) -> UIActivityViewController {
		UIActivityViewController(activityItems: [url], applicationActivities: nil)
	}

	func updateUIViewController(_: UIActivityViewController, context _: Context) {}
}

private struct AboutSection: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		let links = links()
		Section(model.words(.about)) {
			NavigationLink(model.words(.manual)) { ManualView() }
			link(.terms, links.terms)
			link(.privacy, links.privacy)
			link(.contact, links.contact)
			NavigationLink(model.words(.licenses)) { LicensesView() }
			LabeledContent(model.words(.version), value: version)
		}
	}

	@ViewBuilder private func link(_ label: Wording, _ address: String) -> some View {
		if let url = URL(string: address) {
			Link(destination: url) {
				HStack {
					Text(model.words(label)).foregroundStyle(Color.primary)
					Spacer()
					Image(systemName: "arrow.up.right")
						.font(.footnote)
						.foregroundStyle(.tertiary)
						.accessibilityHidden(true)
				}
			}
		}
	}

	private var version: String {
		Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
	}
}
