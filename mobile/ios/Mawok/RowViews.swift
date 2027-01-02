import SwiftUI

/// 一覧の1行。見出しと、あればその下に添える行
struct RowText<TitleStyle: ShapeStyle>: View {
	private let title: String
	private let detail: String
	private let titleStyle: TitleStyle

	init(_ title: String, detail: String, titleStyle: TitleStyle = Color.primary) {
		self.title = title
		self.detail = detail
		self.titleStyle = titleStyle
	}

	var body: some View {
		VStack(alignment: .leading, spacing: 3) {
			Text(title).foregroundStyle(titleStyle)
			if !detail.isEmpty {
				Text(detail).font(.subheadline).foregroundStyle(.secondary)
			}
		}
	}
}

/// 一覧に出すものがないときの文
struct EmptyRows: View {
	@Environment(AppModel.self) private var model
	private let message: Wording

	init(_ message: Wording) { self.message = message }

	var body: some View {
		Text(model.words(message)).foregroundStyle(.secondary)
	}
}
