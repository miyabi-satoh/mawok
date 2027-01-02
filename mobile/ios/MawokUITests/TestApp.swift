import XCTest

extension XCUIApplication {
	/// 日本語の画面で起動する。`data` は、データを置くフォルダーの名前か絶対パス（DataFolder）
	static func launched(data: String) -> XCUIApplication {
		let app = XCUIApplication()
		app.launchEnvironment["MAWOK_TEST_DATA"] = data
		app.launchArguments = ["-AppleLanguages", "(ja)", "-AppleLocale", "ja_JP"]
		app.launch()
		return app
	}

	/// 書く画面のメニューから、設定を開く
	func openSettings() {
		buttons["menu"].tap()
		buttons["設定"].tap()
	}
}
