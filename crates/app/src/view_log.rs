//! ウィンドウの中のビューの子の一覧が変わるたびに、変えた所のスタックをログに残す。macOS の確認（e2e/）のときだけ働かせる。
//! AppKit がビューを順に見ている間に子の一覧が変わると例外で落ちるが、クラッシュの記録に出るのは見ていた側だけで、
//! 変えた側が残らないため（e2e/README.md「落ちたときの記録」）。
use objc2::{
    ClassType,
    ffi::NSInteger,
    msg_send,
    runtime::{AnyClass, AnyObject, Imp, Method, Sel},
    sel,
};
use objc2_app_kit::NSView;
use objc2_foundation::NSThread;
use std::{cell::Cell, ffi::c_void, fmt::Write};

/// `1` を入れて起動すると、記録を始める
const ENV: &str = "MAWOK_LOG_SUBVIEWS";
/// 記録する間に残す、名前を変えたログの数。1つのウィンドウを開け閉めするだけで数百 KB になり、ふだんの数では、
/// 落ちる直前の行が、集める前に消える
pub const KEEP_LOGS: usize = 200;
/// 1回の変更で残すスタックの深さ。AppKit の表示の処理の中から GPUI の描画まで入る
const FRAMES: usize = 40;

unsafe extern "C" {
    /// 実行ファイルの先頭。アドレスから関数と行を引く（`atos -l`）ときに要る
    static _mh_execute_header: c_void;
}

thread_local! {
    /// 今呼んでいる元の実装の、メソッド・親・子。サブクラスの実装が super を呼んだとき、同じ変更を2回書かないため
    static CURRENT: Cell<(Option<Sel>, usize, usize)> = const { Cell::new((None, 0, 0)) };
}

pub fn requested() -> bool {
    std::env::var_os(ENV).is_some_and(|value| value == "1")
}

pub fn start_if_requested() {
    if !requested() {
        return;
    }
    let methods = install(|entry| log::info!("{entry}"));
    log::info!(
        "logging subview changes ({methods} methods); mawok is loaded at {:p}",
        &raw const _mh_execute_header
    );
}

/// 子の一覧を変えるメソッドを差し替え、差し替えた数を返す。
/// `didAddSubview:`・`willRemoveSubview:` は、並べ替えただけでは呼ばれないので、並べ替えるメソッドも見る。
/// AppKit のサブクラスには super を呼ばずに上書きするものがあるので、NSView のほかに、上書きしているクラスの実装もすべて替える
fn install(record: fn(&str)) -> usize {
    let mut methods = 0;
    for class in AnyClass::classes().iter() {
        let is_view = std::iter::successors(Some(*class), |class| class.superclass())
            .any(|class| class == NSView::class());
        if !is_view {
            continue;
        }
        for method in class.instance_methods().iter() {
            if let Some(imp) = replacement(method, record) {
                // SAFETY: 引数と戻り値の型は元のメソッドと同じで、元の実装を必ず呼ぶ。
                unsafe { method.set_implementation(imp) };
                methods += 1;
            }
        }
    }
    methods
}

/// `method` が子の一覧を変えるものなら、記録してから元の実装を呼ぶ実装を返す
fn replacement(method: &Method, record: fn(&str)) -> Option<Imp> {
    let name = method.name();
    let original = method.implementation();
    let block: *mut AnyObject = if [
        sel!(didAddSubview:),
        sel!(willRemoveSubview:),
        sel!(setSubviews:),
    ]
    .contains(&name)
    {
        // SAFETY: 3つとも、オブジェクトを1つ受けて何も返さない。
        let original: unsafe extern "C-unwind" fn(*mut NSView, Sel, *mut AnyObject) =
            unsafe { std::mem::transmute(original) };
        leak(block2::RcBlock::new(
            move |view: *mut NSView, argument: *mut AnyObject| {
                // setSubviews: の引数は子でなく配列
                let child = if name == sel!(setSubviews:) {
                    std::ptr::null_mut()
                } else {
                    argument
                };
                recorded(record, name, view, child, || unsafe {
                    original(view, name, argument)
                });
            },
        ))
    } else if name == sel!(addSubview:positioned:relativeTo:) {
        // SAFETY: NSView の宣言と同じ型。
        let original: unsafe extern "C-unwind" fn(
            *mut NSView,
            Sel,
            *mut AnyObject,
            NSInteger,
            *mut AnyObject,
        ) = unsafe { std::mem::transmute(original) };
        leak(block2::RcBlock::new(
            move |view: *mut NSView,
                  child: *mut AnyObject,
                  place: NSInteger,
                  other: *mut AnyObject| {
                recorded(record, name, view, child, || unsafe {
                    original(view, name, child, place, other)
                });
            },
        ))
    } else if name == sel!(sortSubviewsUsingFunction:context:) {
        // SAFETY: NSView の宣言と同じ型。比べる関数は、呼ばずにそのまま渡す。
        let original: unsafe extern "C-unwind" fn(*mut NSView, Sel, *mut c_void, *mut c_void) =
            unsafe { std::mem::transmute(original) };
        leak(block2::RcBlock::new(
            move |view: *mut NSView, compare: *mut c_void, context: *mut c_void| {
                recorded(record, name, view, std::ptr::null_mut(), || unsafe {
                    original(view, name, compare, context)
                });
            },
        ))
    } else {
        return None;
    };
    // SAFETY: ブロックは解放しない。引数は、セレクターを除いて元のメソッドと同じ並び。
    Some(unsafe { objc2::ffi::imp_implementationWithBlock(block) })
}

/// ブロックを、アプリの終了まで持ち続ける
fn leak<F: ?Sized>(block: block2::RcBlock<F>) -> *mut AnyObject {
    block2::RcBlock::into_raw(block).cast()
}

/// 変更を記録してから、元の実装を呼ぶ。落ちるのは元の実装の後なので、先に書く
fn recorded(
    record: fn(&str),
    name: Sel,
    view: *mut NSView,
    child: *mut AnyObject,
    original: impl FnOnce(),
) {
    let change = (Some(name), view as usize, child as usize);
    let outer = CURRENT.replace(change);
    if outer != change {
        // SAFETY: AppKit が、呼び出しの間は生きているビューを渡す。
        record(&unsafe { describe(name, &*view, child.as_ref()) });
    }
    // リリースのビルド（`panic = "abort"`）では、元の実装が投げた例外はここを通れず、AppKit が受け止めるはずのものでも落ちる。
    // そのときも、上で書いた行がログの最後に残る
    original();
    CURRENT.set(outer);
}

/// 記録の1件。親からウィンドウの枠までのクラスを並べるのは、枠から何段目のビューかを、落ちた所のスタックと比べるため
fn describe(name: Sel, view: &NSView, child: Option<&AnyObject>) -> String {
    let mut entry = format!("subview change: {name}");
    if let Some(child) = child {
        let _ = write!(
            entry,
            " {} {child:p}",
            child.class().name().to_string_lossy()
        );
    }
    let _ = write!(entry, " in {} {view:p}", class_name(view));
    // SAFETY: 主スレッドで、AppKit がビューを変えている所から呼ばれる。
    let mut parent = unsafe { view.superview() };
    while let Some(view) = parent {
        let _ = write!(entry, " < {}", class_name(&view));
        parent = unsafe { view.superview() };
    }
    for frame in NSThread::callStackSymbols().iter().take(FRAMES) {
        entry.push_str("\n\t");
        let frame = frame.to_string();
        entry.push_str(&frame.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    entry
}

fn class_name(view: &NSView) -> String {
    // SAFETY: どのオブジェクトも class を答える。
    let class: &AnyClass = unsafe { msg_send![view, class] };
    class.name().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSStackView, NSWindowOrderingMode};
    use objc2_foundation::{NSArray, NSComparisonResult};
    use std::{
        ptr::NonNull,
        sync::{Mutex, PoisonError},
    };

    static ENTRIES: Mutex<Vec<String>> = Mutex::new(Vec::new());

    fn record(entry: &str) {
        ENTRIES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(entry.into());
    }

    /// `parent` の子の一覧の変更として残った記録の、メソッドの名前とスタックの有無を取り出して空にする。ほかのテストのビューの分は除く
    fn take(parent: &NSView) -> Vec<(String, bool)> {
        let address = format!(" {parent:p}");
        std::mem::take(&mut *ENTRIES.lock().unwrap_or_else(PoisonError::into_inner))
            .iter()
            .filter(|entry| {
                entry.lines().next().is_some_and(|line| {
                    line.split(" in ")
                        .nth(1)
                        .is_some_and(|parent| parent.contains(&address))
                })
            })
            .map(|entry| {
                let name = entry.split(' ').nth(2).unwrap_or_default();
                (name.into(), entry.contains("\n\t"))
            })
            .collect()
    }

    #[test]
    fn 子を足す並べ替える外すたびにスタックを1回ずつ残す() {
        // NSView が自分で持つのは5つで、残りは上書きしているサブクラスの分
        assert!(install(record) > 5);
        // SAFETY: 画面に出さないビューだけを、このテストのスレッドの中で作って捨てる。
        let main = unsafe { MainThreadMarker::new_unchecked() };
        let parent = NSView::new(main);
        let (first, second) = (NSView::new(main), NSView::new(main));

        parent.addSubview(&first);
        parent.addSubview(&second);
        assert_eq!(take(&parent), vec![("didAddSubview:".into(), true); 2]);

        // 並べ替えただけでは didAddSubview: も willRemoveSubview: も呼ばれない
        parent.addSubview_positioned_relativeTo(&second, NSWindowOrderingMode::Below, None);
        assert_eq!(
            take(&parent),
            [("addSubview:positioned:relativeTo:".into(), true)]
        );

        unsafe extern "C-unwind" fn same(
            _: NonNull<NSView>,
            _: NonNull<NSView>,
            _: *mut c_void,
        ) -> NSComparisonResult {
            NSComparisonResult::Same
        }
        // SAFETY: 比べる関数は引数に触れない。
        unsafe { parent.sortSubviewsUsingFunction_context(same, std::ptr::null_mut()) };
        assert!(take(&parent).contains(&("sortSubviewsUsingFunction:context:".into(), true)));

        parent.setSubviews(&NSArray::from_slice(&[&*first, &*second]));
        assert!(take(&parent).contains(&("setSubviews:".into(), true)));
        assert_eq!(parent.subviews().len(), 2);

        first.removeFromSuperview();
        assert_eq!(take(&parent), [("willRemoveSubview:".into(), true)]);

        // NSStackView は willRemoveSubview: を自分で持つ
        let parent = NSStackView::new(main);
        parent.addSubview(&first);
        take(&parent);
        first.removeFromSuperview();
        assert_eq!(take(&parent), [("willRemoveSubview:".into(), true)]);
    }
}
