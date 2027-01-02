import SwiftUI

/// 書く画面の入力欄。SwiftUI の TextEditor でなく UITextView を使うのは、変換中かどうかを見て、置き換わる文字に色を付けるため
@MainActor @Observable
final class DraftEditor: NSObject, UITextViewDelegate {
	static let lineSpacing: CGFloat = 5

	private(set) var isEmpty = true
	/// 案内の書体。入力欄と大きさを揃える
	private(set) var guidanceFont = UIFont.preferredFont(forTextStyle: .body)

	@ObservationIgnored let view = DraftTextView(usingTextLayoutManager: true)
	@ObservationIgnored var onEdit: () -> Void = {}
	@ObservationIgnored var onCopy: () -> Void = {} {
		didSet { view.onCopy = onCopy }
	}

	@ObservationIgnored private var isHighlighted = false
	@ObservationIgnored private var matches: [ReplacementMatch] = []
	@ObservationIgnored private var settings: Settings?
	@ObservationIgnored private var style: [NSAttributedString.Key: Any] = [:]

	override init() {
		super.init()
		view.delegate = self
		view.backgroundColor = .clear
		view.alwaysBounceVertical = true
		view.keyboardDismissMode = .interactive
		view.textContainerInset = UIEdgeInsets(top: 8, left: 20, bottom: 8, right: 20)
		view.textContainer.lineFragmentPadding = 0
		view.accessibilityIdentifier = "draft"
		// 開いている間に OS の「文字サイズを変更」が変わったとき
		view.registerForTraitChanges([UITraitPreferredContentSizeCategory.self]) {
			[weak self] (_: DraftTextView, _) in
			guard let self, let settings else { return }
			apply(settings)
			highlight(matches)
		}
	}

	var text: String { view.text }

	/// 選んでいる文字。選んでいなければ nil
	var selectedText: String? {
		guard let range = view.selectedTextRange, !range.isEmpty else { return nil }
		return view.text(in: range)
	}

	/// 変換中の文字を確定してから、内容を返す
	func takeText() -> String {
		finishComposition()
		return text
	}

	func finishComposition() {
		if view.markedTextRange != nil { view.unmarkText() }
	}

	func replaceAll(with text: String) {
		view.text = text
		restyle()
		view.selectedRange = NSRange(location: view.textStorage.length, length: 0)
		updateEmpty()
	}

	/// カーソルの位置に入れる。選んでいれば置き換える。取り消しで戻せる
	func insert(_ text: String) {
		finishComposition()
		view.insertText(text)
	}

	func focus() { view.becomeFirstResponder() }

	func apply(_ settings: Settings) {
		self.settings = settings
		let size = CGFloat(settings.textFontSize)
		let base = fontNames(setting: settings.textFontFamily).lazy
			.compactMap { UIFont(name: $0, size: size) ?? UIFont(family: $0, size: size) }
			.first ?? .systemFont(ofSize: size)
		// OS の「文字サイズを変更」にも合わせる
		let font = UIFontMetrics(forTextStyle: .body)
			.scaledFont(for: base, compatibleWith: view.traitCollection)
		guidanceFont = font.slanted
		let defaults = draftDefaults()
		let paragraph = NSMutableParagraphStyle()
		paragraph.lineSpacing = Self.lineSpacing
		style = [
			.font: font,
			.foregroundColor: UIColor.adaptive(
				light: .text(settings.textColorLight, standard: defaults.textColorLight),
				dark: .text(settings.textColorDark, standard: defaults.textColorDark)),
			.paragraphStyle: paragraph,
		]
		restyle()
	}

	/// 今の中身と、これから打つ文字の見た目を揃える
	private func restyle() {
		finishComposition()
		view.textStorage.setAttributes(
			style, range: NSRange(location: 0, length: view.textStorage.length))
		view.typingAttributes = style
		isHighlighted = false
	}

	/// コピーすると置き換わる文字に色を付ける。変換中は、変換の下線が消えるので触らない
	func highlight(_ matches: [ReplacementMatch]) {
		self.matches = matches
		guard view.markedTextRange == nil, isHighlighted || !matches.isEmpty else { return }
		let storage = view.textStorage
		storage.beginEditing()
		storage.removeAttribute(.backgroundColor, range: NSRange(location: 0, length: storage.length))
		for match in matches {
			let range = NSRange(location: Int(match.start), length: Int(match.len))
			guard NSMaxRange(range) <= storage.length else { continue }
			storage.addAttribute(.backgroundColor, value: UIColor.replaced, range: range)
		}
		storage.endEditing()
		isHighlighted = !matches.isEmpty
		// 色の付いた文字の後に続けて打った文字へ、色を引き継がせない
		view.typingAttributes = style
	}

	func textViewDidChange(_: UITextView) {
		updateEmpty()
		onEdit()
	}

	private func updateEmpty() {
		let empty = view.textStorage.length == 0
		if isEmpty != empty { isEmpty = empty }
	}
}

final class DraftTextView: UITextView {
	var onCopy: () -> Void = {}

	override var keyCommands: [UIKeyCommand]? {
		let copy = UIKeyCommand(
			input: "\r", modifierFlags: .command, action: #selector(copyDraft))
		copy.wantsPriorityOverSystemBehavior = true
		return [copy]
	}

	@objc private func copyDraft() { onCopy() }

	/// 開いたら、画面を触らずに書けるようにする
	override func didMoveToWindow() {
		super.didMoveToWindow()
		if window != nil { becomeFirstResponder() }
	}
}

struct DraftTextArea: UIViewRepresentable {
	let editor: DraftEditor
	let label: String

	func makeUIView(context _: Context) -> DraftTextView { editor.view }

	func updateUIView(_ view: DraftTextView, context _: Context) { view.accessibilityLabel = label }
}

extension UIFont {
	fileprivate convenience init?(family: String, size: CGFloat) {
		guard UIFont.familyNames.contains(family) else { return nil }
		self.init(descriptor: UIFontDescriptor(fontAttributes: [.family: family]), size: size)
	}

	/// 斜めにした書体。日本語の書体には斜体がないので、字形を傾ける
	fileprivate var slanted: UIFont {
		let lean = CGAffineTransform(a: 1, b: 0, c: tan(.pi / 15), d: 1, tx: 0, ty: 0)
		return UIFont(descriptor: fontDescriptor.withMatrix(lean), size: pointSize)
	}
}

extension UIColor {
	fileprivate static let replaced = UIColor.adaptive(
		light: UIColor(red: 1, green: 0.93, blue: 0.66, alpha: 1),
		dark: UIColor(red: 0.42, green: 0.36, blue: 0.12, alpha: 1))

	/// 入力欄の案内
	static let guidance: UIColor = {
		let defaults = draftDefaults()
		return UIColor.adaptive(
			light: UIColor(hex: defaults.guidanceColorLight) ?? .secondaryLabel,
			dark: UIColor(hex: defaults.guidanceColorDark) ?? .secondaryLabel)
	}()

	/// 画面の明暗で替わる色
	static func adaptive(light: UIColor, dark: UIColor) -> UIColor {
		UIColor { $0.userInterfaceStyle == .dark ? dark : light }
	}

	/// 設定の文字色。設定していなければ標準の色（`standard`）
	static func text(_ hex: String, standard: String) -> UIColor {
		UIColor(hex: hex) ?? UIColor(hex: standard) ?? .label
	}

	/// #rrggbb
	convenience init?(hex: String) {
		guard hex.count == 7, hex.hasPrefix("#"), let value = UInt32(hex.dropFirst(), radix: 16)
		else { return nil }
		let part = { (shift: UInt32) in CGFloat((value >> shift) & 0xff) / 255 }
		self.init(red: part(16), green: part(8), blue: part(0), alpha: 1)
	}

	var hex: String {
		var (red, green, blue): (CGFloat, CGFloat, CGFloat) = (0, 0, 0)
		getRed(&red, green: &green, blue: &blue, alpha: nil)
		let part = { (value: CGFloat) in Int((min(max(value, 0), 1) * 255).rounded()) }
		return String(format: "#%02x%02x%02x", part(red), part(green), part(blue))
	}
}
