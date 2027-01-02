import SwiftUI

/// 設定の一覧に並べて編集するもの
private protocol EditableRow: Hashable {
	/// 追加したまま、何も入力していない行
	static var blank: Self { get }
	var isBlank: Bool { get }
	var enabled: Bool { get }
}

/// 行を追加・編集・削除・並べ替えできる一覧。並べ替えは行の長押し、削除は横にずらす
private struct EditableRows<Row: EditableRow, Editor: View>: View {
	@Environment(AppModel.self) private var model
	@State private var editing: Int?
	let rows: ReferenceWritableKeyPath<AppModel, [Row]>
	let title: Wording
	let empty: Wording
	let label: (Row) -> (title: String, detail: String)
	@ViewBuilder let editor: (Binding<Row>) -> Editor

	var body: some View {
		@Bindable var model = model
		List {
			ForEach(Array(model[keyPath: rows].enumerated()), id: \.offset) { index, row in
				let text = label(row)
				RowButton(title: text.title, detail: text.detail, isOn: row.enabled) {
					editing = index
				}
			}
			.onDelete { model[keyPath: rows].remove(atOffsets: $0) }
			.onMove { model[keyPath: rows].move(fromOffsets: $0, toOffset: $1) }
		}
		.overlay { if model[keyPath: rows].isEmpty { EmptyRows(empty) } }
		.navigationTitle(model.words(title))
		.toolbar {
			AddButton {
				model[keyPath: rows].append(.blank)
				editing = model[keyPath: rows].count - 1
			}
		}
		.navigationDestination(item: $editing) { index in
			if model[keyPath: rows].indices.contains(index) {
				editor($model[dynamicMember: rows][at: index, or: .blank])
			}
		}
		.onChange(of: editing) { _, editing in
			// 何も入力せずに戻った行は残さない
			if editing == nil { model[keyPath: rows].removeAll(where: \.isBlank) }
		}
	}
}

/// 定型文の一覧
struct SnippetsView: View {
	var body: some View {
		EditableRows(
			rows: \.settings.snippets, title: .snippets, empty: .snippetsEmpty,
			label: { (snippetLabel(snippet: $0), snippetPreview(snippet: $0)) },
			editor: { SnippetEditor(snippet: $0) })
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
	var body: some View {
		EditableRows(
			rows: \.settings.replacements, title: .replacements, empty: .replacementsEmpty,
			label: { ("\($0.from) → \($0.to)", "") },
			editor: { ReplacementEditor(row: $0) })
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
			RowText(title.isEmpty ? model.words(.rowEmpty) : title, detail: detail)
				.lineLimit(1)
				.opacity(isOn ? 1 : 0.45)
				.frame(maxWidth: .infinity, alignment: .leading)
				.contentShape(.rect)
		}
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

extension Snippet: EditableRow {
	fileprivate static let blank = Snippet(name: "", body: "", enabled: true)

	var isBlank: Bool { name.isEmpty && body.isEmpty }
}

extension Replacement: EditableRow {
	fileprivate static let blank = Replacement(from: "", to: "", enabled: true)

	var isBlank: Bool { from.isEmpty && to.isEmpty }
}
