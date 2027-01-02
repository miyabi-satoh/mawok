import SwiftUI

/// 定型文の一覧。並べ替えは行の長押し、削除は横にずらす
struct SnippetsView: View {
	@Environment(AppModel.self) private var model
	@State private var editing: Int?

	var body: some View {
		@Bindable var model = model
		List {
			ForEach(Array(model.settings.snippets.enumerated()), id: \.offset) { index, snippet in
				RowButton(
					title: snippet.name.isEmpty ? snippet.body : snippet.name,
					detail: snippet.name.isEmpty ? "" : snippet.body,
					isOn: snippet.enabled
				) { editing = index }
			}
			.onDelete { model.settings.snippets.remove(atOffsets: $0) }
			.onMove { model.settings.snippets.move(fromOffsets: $0, toOffset: $1) }
		}
		.overlay { if model.settings.snippets.isEmpty { EmptyRows(.snippetsEmpty) } }
		.navigationTitle(model.words(.snippets))
		.toolbar {
			AddButton {
				model.settings.snippets.append(.blank)
				editing = model.settings.snippets.count - 1
			}
		}
		.navigationDestination(item: $editing) { index in
			if model.settings.snippets.indices.contains(index) {
				SnippetEditor(snippet: $model.settings.snippets[at: index, or: .blank])
			}
		}
		.onChange(of: editing) { _, editing in
			// 何も入力せずに戻った行は残さない
			if editing == nil {
				model.settings.snippets.removeAll(where: \.isBlank)
			}
		}
	}
}

private struct SnippetEditor: View {
	@Environment(AppModel.self) private var model
	@Binding var snippet: Snippet

	var body: some View {
		Form {
			Section(model.words(.snippetName)) {
				TextField("", text: $snippet.name)
					.accessibilityLabel(model.words(.snippetName))
					.accessibilityIdentifier("snippet-name")
			}
			Section(model.words(.snippetBody)) {
				TextField("", text: $snippet.body, axis: .vertical)
					.lineLimit(5...)
					.accessibilityLabel(model.words(.snippetBody))
					.accessibilityIdentifier("snippet-body")
			}
			Toggle(model.words(.enabled), isOn: $snippet.enabled)
		}
		.navigationTitle(model.words(.snippets))
		.navigationBarTitleDisplayMode(.inline)
	}
}

/// 置き換え辞書の一覧。上から順に当てるので、並べ替えられるようにする
struct ReplacementsView: View {
	@Environment(AppModel.self) private var model
	@State private var editing: Int?

	var body: some View {
		@Bindable var model = model
		List {
			ForEach(Array(model.settings.replacements.enumerated()), id: \.offset) { index, row in
				RowButton(title: "\(row.from) → \(row.to)", detail: "", isOn: row.enabled) {
					editing = index
				}
			}
			.onDelete { model.settings.replacements.remove(atOffsets: $0) }
			.onMove { model.settings.replacements.move(fromOffsets: $0, toOffset: $1) }
		}
		.overlay { if model.settings.replacements.isEmpty { EmptyRows(.replacementsEmpty) } }
		.navigationTitle(model.words(.replacements))
		.toolbar {
			AddButton {
				model.settings.replacements.append(.blank)
				editing = model.settings.replacements.count - 1
			}
		}
		.navigationDestination(item: $editing) { index in
			if model.settings.replacements.indices.contains(index) {
				ReplacementEditor(row: $model.settings.replacements[at: index, or: .blank])
			}
		}
		.onChange(of: editing) { _, editing in
			if editing == nil {
				model.settings.replacements.removeAll(where: \.isBlank)
			}
		}
	}
}

private struct ReplacementEditor: View {
	@Environment(AppModel.self) private var model
	@Binding var row: Replacement

	var body: some View {
		Form {
			field(.replacementFrom, $row.from, id: "replacement-from")
			field(.replacementTo, $row.to, id: "replacement-to")
			Toggle(model.words(.enabled), isOn: $row.enabled)
		}
		.navigationTitle(model.words(.replacements))
		.navigationBarTitleDisplayMode(.inline)
	}

	private func field(_ label: Wording, _ text: Binding<String>, id: String) -> some View {
		Section(model.words(label)) {
			TextField("", text: text)
				.autocorrectionDisabled()
				.textInputAutocapitalization(.never)
				.accessibilityLabel(model.words(label))
				.accessibilityIdentifier(id)
		}
	}
}

private struct RowButton: View {
	@Environment(AppModel.self) private var model
	let title: String
	let detail: String
	let isOn: Bool
	let action: () -> Void

	var body: some View {
		Button(action: action) {
			VStack(alignment: .leading, spacing: 3) {
				Text(title.isEmpty ? model.words(.rowEmpty) : title).foregroundStyle(Color.primary)
				if !detail.isEmpty {
					Text(detail).font(.subheadline).foregroundStyle(.secondary)
				}
			}
			.lineLimit(1)
			.opacity(isOn ? 1 : 0.45)
			.frame(maxWidth: .infinity, alignment: .leading)
			.contentShape(.rect)
		}
	}
}

private struct EmptyRows: View {
	@Environment(AppModel.self) private var model
	private let message: Wording

	init(_ message: Wording) { self.message = message }

	var body: some View {
		Text(model.words(message)).foregroundStyle(.secondary)
	}
}

private struct AddButton: ToolbarContent {
	@Environment(AppModel.self) private var model
	let action: () -> Void

	var body: some ToolbarContent {
		ToolbarItem(placement: .topBarTrailing) {
			Button(model.words(.add), systemImage: "plus", action: action)
				.accessibilityIdentifier("add")
		}
	}
}

extension Array {
	/// 消した行の画面が閉じる途中で、もう無い位置を読み書きしても落ちないようにする
	fileprivate subscript(at index: Int, or blank: Element) -> Element {
		get { indices.contains(index) ? self[index] : blank }
		set { if indices.contains(index) { self[index] = newValue } }
	}
}

extension Snippet {
	fileprivate static let blank = Snippet(name: "", body: "", enabled: true)

	var isBlank: Bool { name.isEmpty && body.isEmpty }
}

extension Replacement {
	fileprivate static let blank = Replacement(from: "", to: "", enabled: true)

	var isBlank: Bool { from.isEmpty && to.isEmpty }
}
