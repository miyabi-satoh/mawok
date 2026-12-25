//! キーを受け取ってから、IME に渡し、入力欄に文字を入れるまでの呼び出しをログに残す。macOS の確認（e2e/）のときだけ働かせる。
//! GPUI は、変換中か・IME に渡すキーか・IME の答えで分岐し、文字が余分に入ったときに、どこを通ったかが外から分からないため
//! （e2e/README.md「キーの受け取り方の記録」）。打った文字を記録するので、ふだんの利用では働かせない。
use objc2::{
    msg_send,
    runtime::{AnyClass, AnyObject, Bool, Sel},
    sel,
};
use objc2_foundation::{NSRange, NSString};

/// `1` を入れて起動すると、記録を始める
const ENV: &str = "MAWOK_LOG_KEYS";

pub fn start_if_requested() {
    if std::env::var_os(ENV).is_none_or(|value| value != "1") {
        return;
    }
    let (Some(view), Some(context)) = (
        AnyClass::get(c"GPUIView"),
        AnyClass::get(c"NSTextInputContext"),
    ) else {
        log::warn!("couldn't log keys: a class is missing");
        return;
    };
    let methods = install(view, context, |entry| log::info!("{entry}"));
    log::info!("logging keys ({methods} methods)");
}

/// メソッドを、呼ばれたことと戻ったことを記録してから元の実装を呼ぶものに差し替え、差し替えた数（0 か 1）を返す。
/// 引数と戻り値の型は、元のメソッドの宣言と同じにする
macro_rules! log_calls {
    ($class:expr, $record:expr, $name:expr, |$this:ident $(, $argument:ident: $type:ty)*| -> $returns:ty, $entry:expr) => {{
        let (record, name): (fn(&str), Sel) = ($record, $name);
        match $class.instance_method(name) {
            None => 0,
            Some(method) => {
                // SAFETY: 型は元のメソッドの宣言と同じ。
                let original: unsafe extern "C-unwind" fn(*mut AnyObject, Sel $(, $type)*) -> $returns =
                    unsafe { std::mem::transmute(method.implementation()) };
                let block = block2::RcBlock::new(move |$this: *mut AnyObject $(, $argument: $type)*| -> $returns {
                    record(&format!("key: {name} {}", $entry));
                    // SAFETY: 受け取った引数を、そのまま元の実装に渡す。
                    let returned = unsafe { original($this, name $(, $argument)*) };
                    record(&format!("key: {name} returned {returned:?}"));
                    returned
                });
                // SAFETY: ブロックは解放しない。引数は、セレクターを除いて元のメソッドと同じ並び。
                unsafe {
                    method.set_implementation(objc2::ffi::imp_implementationWithBlock(
                        block2::RcBlock::into_raw(block).cast(),
                    ));
                }
                1
            }
        }
    }};
}

/// ビュー（`view`）と IME の窓口（`context`）のメソッドを差し替え、差し替えた数を返す
fn install(view: &AnyClass, context: &AnyClass, record: fn(&str)) -> usize {
    // SAFETY（引数を読む所すべて）: AppKit が、呼び出しの間は生きているビュー・イベント・文字列を渡す。
    log_calls!(view, record, sel!(keyDown:), |this, event: *mut AnyObject| -> (), unsafe {
        format!("{} {}", describe_event(event), describe_view(this))
    }) + log_calls!(view, record, sel!(performKeyEquivalent:), |this, event: *mut AnyObject| -> Bool, unsafe {
        format!("{} {}", describe_event(event), describe_view(this))
    }) + log_calls!(context, record, sel!(handleEvent:), |this, event: *mut AnyObject| -> Bool, unsafe {
        describe_event(event)
    }) + log_calls!(view, record, sel!(doCommandBySelector:), |this, command: Sel| -> (), command)
        + log_calls!(view, record, sel!(unmarkText), |this| -> (), "")
        + log_calls!(
            view,
            record,
            sel!(insertText:replacementRange:),
            |this, text: *mut AnyObject, replaced: NSRange| -> (),
            unsafe { format!("{:?} replacing {replaced:?}", plain_text(text)) }
        )
        + log_calls!(
            view,
            record,
            sel!(setMarkedText:selectedRange:replacementRange:),
            |this, text: *mut AnyObject, selected: NSRange, replaced: NSRange| -> (),
            unsafe {
                format!(
                    "{:?} selecting {selected:?} replacing {replaced:?}",
                    plain_text(text)
                )
            }
        )
}

/// # Safety
/// `event` は、生きているキーの `NSEvent`
unsafe fn describe_event(event: *mut AnyObject) -> String {
    let Some(event) = (unsafe { event.cast::<objc2_app_kit::NSEvent>().as_ref() }) else {
        return "no event".into();
    };
    let kind = event.r#type();
    // 文字を読めるのはキーのイベントだけで、ほかは例外になる
    if kind != objc2_app_kit::NSEventType::KeyDown && kind != objc2_app_kit::NSEventType::KeyUp {
        return format!("type {}", kind.0);
    }
    format!(
        "{:?} code {} modifiers {:#x} repeat {} at {:.3}",
        event.characters().map(|text| text.to_string()),
        event.keyCode(),
        event.modifierFlags().0,
        event.isARepeat(),
        event.timestamp()
    )
}

/// 変換中か、どの入力ソースか
///
/// # Safety
/// `view` は、`NSTextInputClient` のメソッドを持つ生きているビュー
unsafe fn describe_view(view: *mut AnyObject) -> String {
    let composing: Bool = unsafe { msg_send![view, hasMarkedText] };
    let context: *mut AnyObject = unsafe { msg_send![view, inputContext] };
    let source: Option<objc2::rc::Retained<NSString>> = if context.is_null() {
        None
    } else {
        unsafe { msg_send![context, selectedKeyboardInputSource] }
    };
    format!(
        "composing {} source {:?}",
        composing.as_bool(),
        source.map(|source| source.to_string())
    )
}

/// 渡された文字。IME は `NSString` か `NSAttributedString` を渡す
///
/// # Safety
/// `text` は、そのどちらかの生きているオブジェクト
unsafe fn plain_text(text: *mut AnyObject) -> Option<String> {
    let text = unsafe { text.as_ref() }?;
    if let Some(text) = text.downcast_ref::<NSString>() {
        return Some(text.to_string());
    }
    let text = text.downcast_ref::<objc2_foundation::NSAttributedString>()?;
    Some(text.string().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::{define_class, rc::Retained, runtime::NSObject};
    use std::cell::RefCell;

    thread_local! {
        static ENTRIES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    define_class!(
        // SAFETY: NSObject を継ぎ、Drop を持たない。
        #[unsafe(super(NSObject))]
        #[name = "MawokKeyLogTestView"]
        struct TestView;

        impl TestView {
            #[unsafe(method(insertText:replacementRange:))]
            fn insert_text(&self, _text: *mut AnyObject, _range: NSRange) {
                ENTRIES.with_borrow_mut(|entries| entries.push("inserted".into()));
            }
            #[unsafe(method(doCommandBySelector:))]
            fn do_command(&self, _command: Sel) {
                ENTRIES.with_borrow_mut(|entries| entries.push("done".into()));
            }
        }
    );

    define_class!(
        // SAFETY: NSObject を継ぎ、Drop を持たない。
        #[unsafe(super(NSObject))]
        #[name = "MawokKeyLogTestContext"]
        struct TestContext;

        impl TestContext {
            #[unsafe(method(handleEvent:))]
            fn handle_event(&self, _event: *mut AnyObject) -> Bool {
                Bool::YES
            }
        }
    );

    #[test]
    fn 呼び出しと答えを元の実装の前後に残す() {
        use objc2::ClassType;
        let methods = install(TestView::class(), TestContext::class(), |entry| {
            ENTRIES.with_borrow_mut(|entries| entries.push(entry.into()));
        });
        assert_eq!(methods, 3);
        // SAFETY: 型は、上のクラスの宣言と同じ。
        unsafe {
            let view: Retained<TestView> = msg_send![TestView::class(), new];
            let context: Retained<TestContext> = msg_send![TestContext::class(), new];
            let text = NSString::from_str("i");
            let _: () = msg_send![&*view, insertText: &*text, replacementRange: NSRange::new(3, 0)];
            let _: () = msg_send![&*view, doCommandBySelector: sel!(insertNewline:)];
            let handled: Bool =
                msg_send![&*context, handleEvent: std::ptr::null_mut::<AnyObject>()];
            assert!(handled.as_bool());
        }
        let entries = ENTRIES.take();
        assert_eq!(entries.len(), 8, "{entries:#?}");
        assert!(entries[0].starts_with("key: insertText:replacementRange: Some(\"i\")"));
        assert_eq!(entries[1], "inserted");
        assert!(entries[2].starts_with("key: insertText:replacementRange: returned"));
        assert_eq!(entries[3], "key: doCommandBySelector: insertNewline:");
        assert_eq!(entries[6], "key: handleEvent: no event");
        assert!(entries[7].starts_with("key: handleEvent: returned"));
    }
}
