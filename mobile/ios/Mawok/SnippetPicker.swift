import SwiftUI

/// 定型文を選んで挿入するシート
struct SnippetPicker: View {
	@Environment(AppModel.self) private var model
	@State private var query = ""

	var body: some View {
		let rows = model.snippetRows(query)
		NavigationStack {
			List {
				Section {
					ForEach(rows, id: \.index) { row in
						Button { model.insert(row) } label: {
							VStack(alignment: .leading, spacing: 3) {
								Text(row.label).foregroundStyle(Color.primary)
								if !row.preview.isEmpty {
									Text(row.preview).font(.subheadline).foregroundStyle(.secondary)
								}
							}
							.lineLimit(1)
							.padding(.vertical, 4)
						}
					}
					if rows.isEmpty {
						Text(model.words(query.isEmpty ? .snippetsEmpty : .snippetsNoMatch))
							.foregroundStyle(.secondary)
					}
				}
				if !model.editor.isEmpty {
					Section {
						Button(register, systemImage: "plus") { model.registerSnippet(name: query) }
							.accessibilityIdentifier("register")
					}
				}
			}
			.listStyle(.plain)
			.safeAreaInset(edge: .bottom) {
				FilterField(label: model.words(.snippetsFilter), query: $query)
			}
			.navigationTitle(model.words(.snippets))
			.navigationBarTitleDisplayMode(.inline)
			.withCloseButton()
		}
	}

	/// 絞り込みの欄に入力した文字は、登録する定型文の名前になる
	private var register: String {
		let name = query.trimmingCharacters(in: .whitespaces)
		let isSelection = model.editor.selectedText != nil
		if name.isEmpty {
			return model.words(isSelection ? .snippetsRegisterSelection : .snippetsRegister)
		}
		return model.words(
			isSelection ? .snippetsRegisterSelectionNamed : .snippetsRegisterNamed, ["name": name])
	}
}
