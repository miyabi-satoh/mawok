import XCTest

/// 起動した画面を操作して、画面・Rust・OS のつながりを見る。整えや履歴の場合分けは crates のテストが見る
@MainActor
final class MawokUITests: XCTestCase {
	private var app: XCUIApplication!

	// FIX: async の setUp にすると、continueAfterFailure = false で失敗したときにテストのプロセスごと終わり、再試行されない
	nonisolated override func setUp() {
		continueAfterFailure = false
		nonisolated(unsafe) let test = self
		MainActor.assumeIsolated {
			test.app = .launched(data: UUID().uuidString)
		}
	}

	private var draft: XCUIElement { app.textViews["draft"] }

	private func write(_ text: String) {
		draft.typeText(text)
	}

	/// 起動したばかりのシミュレーターは、CI の遅いマシンだと、キーボードを出すまでに20秒を超えることがある
	private func waitForKeyboard(line: UInt = #line) {
		XCTAssertTrue(app.keyboards.firstMatch.waitForExistence(timeout: 60), line: line)
	}

	private func button(labelled format: String, _ text: String) -> XCUIElement {
		app.buttons.matching(NSPredicate(format: "label \(format) %@", text)).firstMatch
	}

	private func expect(
		_ element: XCUIElement, toRead text: String, ignoringCase: Bool = false, line: UInt = #line
	) {
		let matches = NSPredicate(format: ignoringCase ? "value ==[c] %@" : "value == %@", text)
		let result = XCTWaiter.wait(
			for: [XCTNSPredicateExpectation(predicate: matches, object: element)], timeout: 10)
		XCTAssertEqual(result, .completed, "\(String(describing: element.value))", line: line)
	}

	func testWritesAndCopiesWithoutTouchingTheTextBox() {
		// 画面を触らずにキーボードが出る
		waitForKeyboard()
		XCTAssertTrue(app.staticTexts["guidance"].exists)
		XCTAssertFalse(app.buttons["copy"].isEnabled)

		write("one")
		let copy = app.buttons["copy"]
		copy.tap()
		expect(draft, toRead: "")
		XCTAssertEqual(copy.label, "コピー済み")
		XCTAssertFalse(copy.isEnabled)
		XCTAssertTrue(app.keyboards.firstMatch.exists)

		// 続けて書いたら、すぐにコピーできる
		write("t")
		expect(draft, toRead: "t")
		XCTAssertEqual(copy.label, "コピー")
		XCTAssertTrue(copy.isEnabled)

		// コピーしたテキストは、「前の履歴」で戻る
		app.buttons["older"].tap()
		expect(draft, toRead: "one")

		// 間違えてコピーした直後も同じ
		copy.tap()
		expect(draft, toRead: "")
		app.buttons["older"].tap()
		expect(draft, toRead: "one")
		XCTAssertEqual(copy.label, "コピー")
		XCTAssertTrue(copy.isEnabled)
	}

	func testReusesTextFromTheHistory() {
		waitForKeyboard()
		for text in ["one", "two"] {
			write(text)
			app.buttons["copy"].tap()
			expect(draft, toRead: "")
		}
		write("unfinished")
		app.buttons["older"].tap()
		expect(draft, toRead: "two")
		app.buttons["newer"].tap()
		expect(draft, toRead: "unfinished")

		app.buttons["history"].tap()
		let row = button(labelled: "BEGINSWITH", "one")
		XCTAssertTrue(row.waitForExistence(timeout: 5))
		// 一覧を開いただけでは、キーボードを出さない
		XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 5))
		row.tap()
		expect(draft, toRead: "one")
		waitForKeyboard()
	}

	func testKeepsTheDraftAndSettingsAcrossLaunches() {
		let data = UUID().uuidString
		app.terminate()
		app = .launched(data: data)
		waitForKeyboard()
		write("unfinished")

		app.openSettings()
		button(labelled: "BEGINSWITH", "句読点").tap()
		app.buttons["，．"].tap()
		app.buttons["close"].tap()
		waitForKeyboard()
		XCUIDevice.shared.press(.home)
		// 裏に回ってすぐ OS が止めると、runningBackground を見ないまま次の状態になる
		XCTAssertTrue(
			app.wait(for: .runningBackground, timeout: 30) || app.state == .runningBackgroundSuspended,
			"state: \(app.state.rawValue)")
		app.terminate()

		app = .launched(data: data)
		expect(draft, toRead: "unfinished")
		app.openSettings()
		let punctuation = button(labelled: "BEGINSWITH", "句読点")
		XCTAssertTrue(punctuation.waitForExistence(timeout: 5))
		XCTAssertTrue("\(punctuation.label) \(punctuation.value ?? "")".contains("，．"))
	}

	func testInsertsASnippetMadeInTheSettings() {
		waitForKeyboard()
		app.openSettings()
		app.buttons["snippets-settings"].tap()
		app.buttons["add"].tap()
		let body = app.descendants(matching: .any)["snippet-body"].firstMatch
		XCTAssertTrue(body.waitForExistence(timeout: 5))
		body.tap()
		// 空行で始まる本文でも、設定の一覧の見出しは最初の空でない行になる
		body.typeText("\nregards")
		let back = app.navigationBars["定型文"].buttons.element(boundBy: 0)
		back.tap()
		XCTAssertTrue(button(labelled: "==[c]", "regards").waitForExistence(timeout: 5))
		back.tap()
		app.buttons["close"].tap()
		waitForKeyboard()

		write("best ")
		app.buttons["snippets"].tap()
		button(labelled: "BEGINSWITH[c]", "regards").tap()
		expect(draft, toRead: "best \nregards", ignoringCase: true)
	}

	/// 設定のシートの上に出す画面は、付ける場所を誤ると出たそばから閉じる
	func testExportsFromTheSettings() {
		waitForKeyboard()
		app.openSettings()
		let export = app.buttons["export"]
		XCTAssertTrue(app.buttons["replacements"].waitForExistence(timeout: 10))
		for _ in 0..<6 where !export.isHittable { app.swipeUp() }
		export.tap()
		// 共有シートの操作（コピー・“ファイル”に保存）
		let action = app.cells["actionGroupCell"].firstMatch
		XCTAssertTrue(action.waitForExistence(timeout: 20))
		XCTAssertFalse(action.waitForNonExistence(timeout: 3))
	}

	func testOpensTheHistoryFromTheHomeScreenIcon() {
		let home = XCUIApplication(bundleIdentifier: "com.apple.springboard")
		func chooseHistory() {
			XCUIDevice.shared.press(.home)
			// ウィジェットを置いてあれば、それも同じ名前のアイコンとして見つかる。アプリのアイコンには値がない
			let icon = home.icons.matching(
				NSPredicate(format: "label == 'Mawok' AND (value == nil OR value == '')")
			).firstMatch
			XCTAssertTrue(icon.waitForExistence(timeout: 10))
			_ = icon.wait(for: \.isHittable, toEqual: true, timeout: 5)
			// 最初に出るページにアイコンがあるとは限らない
			for _ in 0..<4 where !icon.isHittable { home.swipeLeft() }
			icon.press(forDuration: 1.5)
			// 項目の文言は、シミュレーターの言語で出る
			let item = home.buttons.matching(NSPredicate(format: "label IN {'履歴', 'History'}")).firstMatch
			XCTAssertTrue(item.waitForExistence(timeout: 10))
			item.tap()
			XCTAssertTrue(app.buttons["close"].waitForExistence(timeout: 20))
			XCTAssertTrue(app.navigationBars.matching(NSPredicate(format: "identifier IN {'履歴', 'History'}")).firstMatch.exists)
		}
		waitForKeyboard()
		chooseHistory()
		// 動いていないときは、起動し終えてから開く
		app.terminate()
		chooseHistory()
	}
}
