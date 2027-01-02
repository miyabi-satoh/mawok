import SwiftUI

@main
struct MawokApp: App {
	@UIApplicationDelegateAdaptor private var delegate: AppDelegate
	@Environment(\.scenePhase) private var phase
	@State private var model = AppModel(root: DataFolder.url)

	var body: some Scene {
		WindowGroup {
			WritingView()
				.environment(model)
				.onAppear {
					model.applyTheme()
					ScreenRequest.shared.receive(model.open)
				}
				.onOpenURL { url in
					// ウィジェットの widgetURL（mawok:write）
					MawokScreen(rawValue: url.absoluteString.replacing("mawok:", with: "")).map(model.open)
				}
		}
		.onChange(of: phase) { _, phase in
			switch phase {
			case .background: model.leave()
			case .active: model.comeBack()
			default: break
			}
		}
	}
}

/// アイコンの長押しを受ける。SwiftUI には受ける口がない
final class AppDelegate: NSObject, UIApplicationDelegate {
	#if DEBUG
		func application(
			_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil
		) -> Bool {
			// FIX: UI テストでは動きを付けない。マシンが混んでいると、メニューのアニメーションが終わったと XCTest に伝わらず、
			// 操作のたびに60秒待つ
			if DataFolder.isTest { UIView.setAnimationsEnabled(false) }
			return true
		}
	#endif

	func application(
		_: UIApplication, configurationForConnecting session: UISceneSession,
		options: UIScene.ConnectionOptions
	) -> UISceneConfiguration {
		options.shortcutItem.map(SceneDelegate.open)
		let configuration = UISceneConfiguration(name: nil, sessionRole: session.role)
		configuration.delegateClass = SceneDelegate.self
		return configuration
	}
}

final class SceneDelegate: NSObject, UIWindowSceneDelegate {
	static func open(_ item: UIApplicationShortcutItem) {
		MawokScreen(rawValue: item.type).map(ScreenRequest.shared.send)
	}

	func windowScene(
		_: UIWindowScene, performActionFor item: UIApplicationShortcutItem
	) async -> Bool {
		Self.open(item)
		return true
	}
}

/// 設定と履歴を置くフォルダー
enum DataFolder {
	#if DEBUG
		static var isTest: Bool { ProcessInfo.processInfo.environment["MAWOK_TEST_DATA"] != nil }
	#endif

	static var url: URL {
		#if DEBUG
			// UI テストは、名前を付けた空のフォルダーから始める。画面の撮影は、中身を入れたフォルダーを絶対パスで渡す
			if let name = ProcessInfo.processInfo.environment["MAWOK_TEST_DATA"] {
				return name.hasPrefix("/")
					? URL(filePath: name)
					: URL.temporaryDirectory.appending(path: "mawok-test-\(name)")
			}
		#endif
		return URL.applicationSupportDirectory.appending(path: "Mawok")
	}
}
