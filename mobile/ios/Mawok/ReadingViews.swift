import SwiftUI

/// 使い方
struct ManualView: View {
	@Environment(AppModel.self) private var model

	var body: some View {
		List(manual(lang: model.lang).sections, id: \.title) { section in
			Section {
				ForEach(Array(section.blocks.enumerated()), id: \.offset) { _, block in
					row(block)
						.listRowSeparator(.hidden)
						.listRowInsets(EdgeInsets(top: 6, leading: 20, bottom: 6, trailing: 20))
				}
			} header: {
				Text(section.title)
					.font(.headline)
					.foregroundStyle(Color.primary)
					.textCase(nil)
			}
		}
		.environment(\.defaultMinListRowHeight, 0)
		.navigationTitle(model.words(.manual))
		.navigationBarTitleDisplayMode(.inline)
	}

	@ViewBuilder private func row(_ block: ManualBlock) -> some View {
		switch block {
		case .paragraph(let text): Text(styled(text))
		case .bullet(let text): item("•", text)
		case .step(let number, let text): item("\(number).", text)
		}
	}

	private func item(_ marker: String, _ text: String) -> some View {
		HStack(alignment: .firstTextBaseline, spacing: 8) {
			Text(verbatim: marker).foregroundStyle(.secondary).monospacedDigit()
			Text(styled(text))
		}
	}

	private func styled(_ markdown: String) -> AttributedString {
		(try? AttributedString(markdown: markdown)) ?? AttributedString(markdown)
	}
}

/// 第三者のソフトウェア
struct LicensesView: View {
	@Environment(AppModel.self) private var model
	@State private var packages: [LicensePackage]?

	var body: some View {
		List(packages ?? [], id: \.name) { package in
			NavigationLink {
				LicenseView(package: package)
			} label: {
				VStack(alignment: .leading, spacing: 3) {
					Text(verbatim: "\(package.name) \(package.version)")
					Text(verbatim: package.license).font(.subheadline).foregroundStyle(.secondary)
				}
			}
		}
		.overlay {
			if packages?.isEmpty == true {
				Text(model.words(.licensesUnavailable)).foregroundStyle(.secondary)
			}
		}
		.navigationTitle(model.words(.licenses))
		.navigationBarTitleDisplayMode(.inline)
		.task { packages = licenses() }
	}
}

private struct LicenseView: View {
	@Environment(AppModel.self) private var model
	let package: LicensePackage

	var body: some View {
		ScrollView {
			LazyVStack(alignment: .leading, spacing: 24) {
				if let url = package.repository.flatMap(URL.init(string:)) {
					Link(model.words(.licensesSource), destination: url)
				}
				ForEach(package.texts, id: \.self) { text in
					Text(verbatim: text).font(.footnote).textSelection(.enabled)
				}
			}
			.frame(maxWidth: .infinity, alignment: .leading)
			.padding()
		}
		.navigationTitle(package.name)
	}
}
