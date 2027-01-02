import UIKit
import UniformTypeIdentifiers

enum Clipboard {
	/// `keepOnDevice` なら、近くにある自分のほかのデバイスのクリップボードへ渡さない
	static func write(_ text: String, keepOnDevice: Bool) {
		var options: [UIPasteboard.OptionsKey: Any] = [:]
		if keepOnDevice {
			options[.localOnly] = true
			if #available(iOS 27.3, *) { options[.concealed] = true }
		}
		UIPasteboard.general.setItems([[UTType.utf8PlainText.identifier: text]], options: options)
	}
}
