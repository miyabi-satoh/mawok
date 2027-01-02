import AppIntents

/// Siri・Spotlight・ショートカットに、設定なしで出る操作
struct MawokShortcuts: AppShortcutsProvider {
	static var appShortcuts: [AppShortcut] {
		AppShortcut(
			intent: OpenMawokIntent(target: .write),
			phrases: ["Write in \(.applicationName)"],
			shortTitle: "Write",
			systemImageName: "square.and.pencil"
		)
		AppShortcut(
			intent: OpenMawokIntent(target: .history),
			phrases: ["Open \(.applicationName) history"],
			shortTitle: "History",
			systemImageName: "clock"
		)
	}
}
