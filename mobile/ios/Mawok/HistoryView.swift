import SwiftUI

/// 履歴のシート
struct HistoryView: View {
	@Environment(AppModel.self) private var model
	@State private var query = ""
	@State private var rows: [HistoryRow] = []

	var body: some View {
		NavigationStack {
			List {
				section(.historyPinned, rows.filter(\.pinned))
				section(.historyNewest, rows.filter { !$0.pinned })
			}
			.listStyle(.plain)
			.overlay {
				if rows.isEmpty {
					Text(model.words(query.isEmpty ? .historyEmpty : .historyNoMatch))
						.foregroundStyle(.secondary)
				}
			}
			.safeAreaInset(edge: .bottom) {
				FilterField(label: model.words(.historyFilter), query: $query)
			}
			.navigationTitle(model.words(.history))
			.navigationBarTitleDisplayMode(.inline)
			.withCloseButton()
		}
		.onChange(of: query, initial: true) { reload() }
		.failureAlert()
	}

	@ViewBuilder private func section(_ title: Wording, _ rows: [HistoryRow]) -> some View {
		if !rows.isEmpty {
			Section(model.words(title)) {
				ForEach(rows, id: \.id) { row in
					Button { model.choose(row) } label: { HistoryRowView(row: row) }
						.swipeActions(edge: .leading) { pinButton(row) }
						.swipeActions(edge: .trailing) {
							Button(model.words(.delete), systemImage: "trash", role: .destructive) {
								model.delete(row)
								reload()
							}
						}
				}
			}
		}
	}

	private func pinButton(_ row: HistoryRow) -> some View {
		Button(
			model.words(row.pinned ? .unpin : .pin), systemImage: row.pinned ? "pin.slash" : "pin"
		) {
			if !model.togglePin(row) {
				let count = ["count": String(model.settings.historySize)]
				model.failure = Failure(title: model.words(.pinsFull, count), detail: "")
			}
			reload()
		}
		.tint(Color.brand)
	}

	private func reload() { rows = model.historyRows(query) }
}

private struct HistoryRowView: View {
	@Environment(AppModel.self) private var model
	let row: HistoryRow

	var body: some View {
		HStack(alignment: .firstTextBaseline, spacing: 12) {
			VStack(alignment: .leading, spacing: 3) {
				Text(row.title).foregroundStyle(.primary)
				if !row.preview.isEmpty {
					Text(row.preview).font(.subheadline).foregroundStyle(.secondary)
				}
			}
			.lineLimit(1)
			Spacer(minLength: 0)
			Text(time).font(.subheadline).foregroundStyle(.secondary).monospacedDigit()
		}
		.padding(.vertical, 4)
		.contentShape(.rect)
	}

	/// 今日は時刻、昨日は「昨日」、それより前は日付
	private var time: String {
		let date = Date(timeIntervalSince1970: Double(row.at) / 1000)
		// 言葉は画面の表示言語に、地域と24時間表示は OS の設定に合わせる
		var components = Locale.Components(locale: .current)
		components.languageComponents = .init(identifier: model.lang == .ja ? "ja" : "en")
		let locale = Locale(components: components)
		let calendar = Calendar.current
		if calendar.isDateInToday(date) {
			return date.formatted(.dateTime.hour().minute().locale(locale))
		}
		if calendar.isDateInYesterday(date) { return model.words(.yesterday) }
		// 年は、同じ月日が2つある（1年近く前からの）ときだけ添える
		let isRecent = calendar.date(byAdding: .month, value: -11, to: .now).map { date > $0 } ?? true
		let format = Date.FormatStyle.dateTime.month(.defaultDigits).day().locale(locale)
		return date.formatted(isRecent ? format : format.year())
	}
}

/// 一覧を絞り込む欄。開いただけではキーボードを出さない
struct FilterField: View {
	let label: String
	@Binding var query: String

	var body: some View {
		HStack {
			Image(systemName: "magnifyingglass").accessibilityHidden(true)
			TextField("", text: $query)
				.accessibilityLabel(label)
				.accessibilityIdentifier("filter")
				.autocorrectionDisabled()
				.textInputAutocapitalization(.never)
				.submitLabel(.search)
		}
		.padding(.horizontal, 16)
		.frame(minHeight: 44)
		.raised()
		.padding(.horizontal, 16)
		.padding(.bottom, 8)
	}
}
