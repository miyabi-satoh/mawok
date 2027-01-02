import XCTest

/// 画面を撮る。環境変数 `MAWOK_SHOTS`（保存先）と `MAWOK_SHOTS_DATA`（中身を入れたデータのフォルダー）があるときだけ動く
@MainActor
final class Screenshots: XCTestCase {
	func testTakesEveryScreen() throws {
		let environment = ProcessInfo.processInfo.environment
		guard let output = environment["MAWOK_SHOTS"], let data = environment["MAWOK_SHOTS_DATA"] else {
			throw XCTSkip("no MAWOK_SHOTS")
		}
		continueAfterFailure = false
		let app = XCUIApplication()
		app.launchEnvironment["MAWOK_TEST_DATA"] = data
		app.launchArguments = ["-AppleLanguages", "(ja)", "-AppleLocale", "ja_JP"]
		app.launch()
		XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 30))

		func shoot(_ name: String) throws {
			Thread.sleep(forTimeInterval: 0.7)
			try XCUIScreen.main.screenshot().pngRepresentation
				.write(to: URL(filePath: output).appending(path: "\(name).png"))
		}
		try shoot("write-empty")
		let draft = app.textViews["draft"]
		draft.typeText(environment["MAWOK_SHOTS_TEXT"] ?? "text")
		try shoot("write-text")
		app.buttons["copy"].tap()
		try shoot("copied")
		app.buttons["history"].tap()
		XCTAssertTrue(app.buttons["close"].waitForExistence(timeout: 5))
		try shoot("history")
		app.buttons["close"].tap()
		app.buttons["snippets"].tap()
		XCTAssertTrue(app.buttons["close"].waitForExistence(timeout: 5))
		try shoot("snippets")
		app.buttons["close"].tap()
		XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 10))
		app.buttons["menu"].tap()
		try shoot("menu")
		app.buttons["設定"].tap()
		XCTAssertTrue(app.buttons["replacements"].waitForExistence(timeout: 10))
		try shoot("settings-1")
		app.swipeUp(velocity: .slow)
		try shoot("settings-2")
		app.swipeUp(velocity: .slow)
		try shoot("settings-3")
		app.swipeUp()
		app.buttons["使い方"].tap()
		try shoot("manual")
	}
}
