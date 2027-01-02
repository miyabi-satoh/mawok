import SwiftUI
import WidgetKit

@main
struct MawokWidgets: WidgetBundle {
	var body: some Widget {
		WriteWidget()
		WriteControl()
	}
}

/// コントロールセンター・ロック画面・アクションボタンに置くボタン
struct WriteControl: ControlWidget {
	var body: some ControlWidgetConfiguration {
		StaticControlConfiguration(kind: "com.amiiby.mawok.write-control") {
			ControlWidgetButton(action: OpenMawokIntent(target: .write)) {
				Label("Write in Mawok", systemImage: "square.and.pencil")
			}
		}
		.displayName("Write in Mawok")
		.description("Opens Mawok with the keyboard ready.")
	}
}

/// ホーム画面とロック画面のウィジェット。押すと書く画面を開くだけで、書いた内容は出さない
struct WriteWidget: Widget {
	var body: some WidgetConfiguration {
		StaticConfiguration(kind: "com.amiiby.mawok.write-widget", provider: WriteProvider()) { _ in
			WriteWidgetView()
		}
		.configurationDisplayName("Write in Mawok")
		.description("Opens Mawok with the keyboard ready.")
		.supportedFamilies([.systemSmall, .accessoryCircular, .accessoryRectangular])
	}
}

/// 中身が変わらないので、1つだけ返す
struct WriteProvider: TimelineProvider {
	struct Entry: TimelineEntry {
		let date: Date
	}

	func placeholder(in _: Context) -> Entry { Entry(date: .now) }

	func getSnapshot(in _: Context, completion: @escaping (Entry) -> Void) {
		completion(Entry(date: .now))
	}

	func getTimeline(in _: Context, completion: @escaping (Timeline<Entry>) -> Void) {
		completion(Timeline(entries: [Entry(date: .now)], policy: .never))
	}
}

struct WriteWidgetView: View {
	@Environment(\.widgetFamily) private var family

	var body: some View {
		content
			.widgetURL(URL(string: "mawok:write"))
			.containerBackground(for: .widget) {
				LinearGradient(
					colors: [Color(red: 0.18, green: 0.29, blue: 0.37), Color(red: 0.11, green: 0.18, blue: 0.24)],
					startPoint: .top, endPoint: .bottom
				)
			}
	}

	@ViewBuilder private var content: some View {
		switch family {
		case .accessoryCircular:
			ZStack {
				AccessoryWidgetBackground()
				Image(systemName: "square.and.pencil").font(.title2)
			}
			.accessibilityLabel(Text("Write in Mawok"))
		case .accessoryRectangular:
			Label("Write in Mawok", systemImage: "square.and.pencil")
				.font(.headline)
		default:
			VStack(alignment: .leading) {
				Image(systemName: "square.and.pencil").font(.title)
				Spacer()
				Text("Write in Mawok").font(.headline)
			}
			.foregroundStyle(.white)
			.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
		}
	}
}
