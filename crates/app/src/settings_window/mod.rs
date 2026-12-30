//! 設定ウィンドウ。
//! 分類ごとの画面は general.rs・keys.rs・text.rs・copy.rs・snippets.rs・about.rs。窓の出し入れは windows.rs。
mod about;
pub mod actions;
mod copy;
pub(crate) mod general;
mod keys;
mod snippets;
mod text;

use std::collections::{HashMap, HashSet};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::{
    base::{ObservedElement, Tab, Tabs, TestSupportExt as _, TestTextExt as _},
    component::{
        ActiveTheme as _, Icon, IconName, WindowExt as _,
        alert::Alert,
        button::{Button, ButtonVariants as _},
        color_picker::{ColorPickerEvent, ColorPickerState},
        input::{InputEvent, InputState, TextareaState},
        scroll::ScrollableElement as _,
        slider::{SliderEvent, SliderState, SliderValue},
    },
    prelude::FluentBuilder as _,
    *,
};
use mawok_core::{
    config::{self, Config, Snippet},
    draft_keys::{DraftAction, Platform},
    messages::Msg,
    text::Replacement,
    ui::{
        color::{DEFAULT_TEXT_COLOR_DARK, DEFAULT_TEXT_COLOR_LIGHT},
        guidance::{draft_guidance, guidance_hotkey},
        keys::{is_close_window_key, is_ime_key, is_quit_key},
        list_filter::matched_keys,
        row_list::{RowKey, RowList},
    },
};

pub(crate) use crate::settings::lang;
use crate::{settings::Settings, windows::SettingsCategory};

/// サイドバーの分類。選んだ分類は覚えず、開くたびに先頭の「一般」から始める
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    General,
    Keys,
    Text,
    Copy,
    Snippets,
    About,
}

impl Category {
    pub const ALL: [Category; 6] = [
        Category::General,
        Category::Keys,
        Category::Text,
        Category::Copy,
        Category::Snippets,
        Category::About,
    ];

    /// テストで押す要素の名前
    pub fn id(self) -> &'static str {
        match self {
            Category::General => "general",
            Category::Keys => "keys",
            Category::Text => "draft",
            Category::Copy => "copy",
            Category::Snippets => "snippets",
            Category::About => "about",
        }
    }

    pub fn label(self) -> Msg {
        match self {
            Category::General => Msg::SettingsCategoryGeneral,
            Category::Keys => Msg::SettingsCategoryKeys,
            Category::Text => Msg::SettingsCategoryDraft,
            Category::Copy => Msg::SettingsCategoryCopy,
            Category::Snippets => Msg::SettingsCategorySnippets,
            Category::About => Msg::SettingsCategoryAbout,
        }
    }

    fn icon(self) -> Icon {
        match self {
            Category::General => Icon::new(IconName::Settings),
            Category::Keys => Icon::new(Lucide::Keyboard),
            Category::Text => Icon::new(Lucide::Type),
            Category::Copy => Icon::new(Lucide::WandSparkles),
            Category::Snippets => Icon::new(Lucide::TextQuote),
            Category::About => Icon::new(IconName::Info),
        }
    }
}

/// 記録しているキー。ホットキーか、テキストウィンドウの操作か
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recording {
    Hotkey,
    Action(DraftAction),
}

/// 文字色の行（ライトとダーク）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorTheme {
    Light,
    Dark,
}

impl ColorTheme {
    pub const ALL: [ColorTheme; 2] = [ColorTheme::Light, ColorTheme::Dark];

    pub fn default_color(self) -> &'static str {
        match self {
            ColorTheme::Light => DEFAULT_TEXT_COLOR_LIGHT,
            ColorTheme::Dark => DEFAULT_TEXT_COLOR_DARK,
        }
    }

    /// 欄と色見本に出す色。設定していなければ標準の色
    fn shown(self, config: &Config) -> String {
        let saved = match self {
            ColorTheme::Light => &config.text_color_light,
            ColorTheme::Dark => &config.text_color_dark,
        };
        if saved.is_empty() {
            self.default_color().to_owned()
        } else {
            saved.clone()
        }
    }

    /// 選んだ色を設定に入れる。標準の色は、既定（空）として入れる
    fn store(self, config: &mut Config, color: String) {
        let saved = if color == self.default_color() {
            String::new()
        } else {
            color
        };
        match self {
            ColorTheme::Light => config.text_color_light = saved,
            ColorTheme::Dark => config.text_color_dark = saved,
        }
    }

    fn id(self) -> &'static str {
        match self {
            ColorTheme::Light => "light",
            ColorTheme::Dark => "dark",
        }
    }
}

/// 背景の不透明度のつまみの刻み（%）。設定のファイルには、刻みに合わない値も書ける
const OPACITY_STEP: f32 = 5.;

pub(crate) struct ColorRow {
    pub picker: Entity<ColorPickerState>,
    pub input: Entity<InputState>,
    pub error: Option<String>,
}

/// 置き換え辞書の1行の欄
pub(crate) struct ReplacementInputs {
    pub from: Entity<InputState>,
    pub to: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

/// 定型文の1行の欄
pub(crate) struct SnippetInputs {
    pub name: Entity<InputState>,
    pub body: Entity<TextareaState>,
    _subscriptions: Vec<Subscription>,
}

/// 保存先を替えるときに、替えた先に設定があったので聞いている替え先
#[derive(Debug, Clone)]
pub(crate) struct PendingFolder {
    pub picked: actions::PickedDir,
    pub bookmark: Option<String>,
}

pub struct SettingsView {
    pub(crate) category: Category,
    pub(crate) recording: Option<Recording>,
    /// 記録の途中に Tab で、記録の行のボタン（キャンセル・既定に戻す・割り当てを解除）へ移ったか。移った後の修飾キーなしの
    /// Enter と Space は、記録せずにボタンへ通す
    pub(crate) tabbed_while_recording: bool,
    /// 色見本で選んで、まだ保存していない文字色と、まとめて保存するための番号。スライダーは動かす1歩ごとに知らせるので、
    /// 止まってから保存する。保存する前に窓を閉じたら、閉じるときに保存する
    pending_color: Option<(ColorTheme, String)>,
    color_pick_generation: u64,
    pub(crate) hotkey_error: Option<String>,
    /// テキストウィンドウの操作のキーを割り当てられなかった理由。出すのはその操作の行の下
    pub(crate) key_error: Option<(DraftAction, String)>,
    /// 画面の下に留める知らせ
    pub(crate) error: Option<String>,
    /// `error` が、設定の保存先の問題で保存できなかった知らせか。問題がなくなったら消す
    error_from_folder: bool,
    /// 最後に見たときに、設定の保存先に問題があったか
    folder_had_problem: bool,
    /// 「今すぐバックアップ」の結果。設定が変わると今の設定のことでなくなるので消す
    pub(crate) backup_notice: Option<String>,
    pub(crate) history_size: Entity<InputState>,
    pub(crate) history_size_error: Option<String>,
    pub(crate) font_family: Entity<InputState>,
    pub(crate) font_size: Entity<InputState>,
    /// 件数と文字の大きさの欄に、設定から最後に写した値。欄がこのままなら、利用者は書き換えていない
    shown_history_size: String,
    shown_font_size: String,
    pub(crate) opacity: Entity<SliderState>,
    /// つまみに最後に入れたか、つまみから保存した不透明度
    synced_opacity: u8,
    pub(crate) colors: [ColorRow; 2],
    pub(crate) guidance: Entity<TextareaState>,
    /// 入力欄の案内。None は既定の案内
    pub(crate) guidance_value: Option<String>,
    pub(crate) replacements: RowList<Replacement>,
    pub(crate) replacement_inputs: HashMap<RowKey, ReplacementInputs>,
    pub(crate) replacement_filter: Entity<InputState>,
    /// 絞り込みに当たった行。None なら絞り込んでいない。
    /// ADR: 語を変えたときにだけ求め直す。行を書き換えるたびに求め直すと、当たらなくなった行が打っている途中で消える
    pub(crate) replacement_matched: Option<HashSet<RowKey>>,
    pub(crate) snippets: RowList<Snippet>,
    pub(crate) snippet_inputs: HashMap<RowKey, SnippetInputs>,
    pub(crate) snippet_filter: Entity<InputState>,
    /// 絞り込みに当たった定型文（`replacement_matched` と同じ）
    pub(crate) snippet_matched: Option<HashSet<RowKey>>,
    pub(crate) expanded: HashSet<RowKey>,
    /// 保存先を選ぶ窓・許可を求める窓を出している間。重ねて出さない
    pub(crate) folder_busy: bool,
    pub(crate) folder_error: Option<String>,
    pub(crate) pending_folder: Option<PendingFolder>,
    /// 次に描くときに欄へフォーカスを移す
    pub(crate) focus_next: Option<FocusHandle>,
    pub(crate) scroll: ScrollHandle,
    /// 行の「…」のメニューか、「非表示後に入力をクリア」の選択肢を開いている間。メニューが Esc を受け持つ
    pub(crate) menu_open: bool,
    /// 定型文の行の「…」ボタンのフォーカス。行を消した後に、隣の行の「…」へ移すのに使う
    pub(crate) menu_focus: HashMap<RowKey, FocusHandle>,
    /// 設定の値を欄に写すときの印。写した値の Change で保存し直さない
    syncing: bool,
    _subscriptions: Vec<Subscription>,
}

/// 画面の文。gpui-kit の Label と同じく読み上げに名前を渡すが、文字色は親から受け継ぐ。
/// FIX: Label は文字色を前景色に決め打ちするので、ボタン（主・無効・危険・リンク）や薄い説明文の中に置くと、その色が消える。
/// 要素の ID は呼んだ場所と文の組にする。呼んだ場所だけでは、同じ関数から描く見出しや説明が並ぶと読み上げのノードの ID が重なり、
/// 重なったノードは読み上げから落ちる（debug ビルドでは止まる）
#[track_caller]
pub(crate) fn text(
    value: impl Into<SharedString>,
) -> gpui_kit::base::ObservedTextElement<Stateful<Div>> {
    let value: SharedString = value.into();
    label(&value)
        .line_height(rems(1.25))
        .child(value.clone())
        .test_text(value)
}

/// マウスで選んで、コピーのキーでコピーできる文。`highlights` は、文の中の飾りの範囲
pub(crate) fn selectable(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    highlights: Vec<(std::ops::Range<usize>, HighlightStyle)>,
) -> gpui_kit::base::ObservedTextElement<Stateful<Div>> {
    let value: SharedString = value.into();
    selectable_part(id, value.clone(), highlights)
        .role(Role::Label)
        .aria_value(value)
}

/// `selectable` の、読み上げに渡さないもの。同じ文を渡す部品を重ねるときに使う
pub(crate) fn selectable_part(
    id: impl Into<ElementId>,
    value: SharedString,
    highlights: Vec<(std::ops::Range<usize>, HighlightStyle)>,
) -> gpui_kit::base::ObservedTextElement<Stateful<Div>> {
    div()
        .id(id)
        .child(
            gpui_kit::base::SelectableText::new("selectable", value.clone())
                .in_paint_order()
                .highlights(highlights),
        )
        .test_text(value)
}

/// 行の高さを親に任せる `text`。長い文や等幅の文に使う
#[track_caller]
pub(crate) fn prose(
    value: impl Into<SharedString>,
) -> gpui_kit::base::ObservedTextElement<Stateful<Div>> {
    let value: SharedString = value.into();
    label(&value).child(value.clone()).test_text(value)
}

#[track_caller]
fn label(value: &SharedString) -> Stateful<Div> {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    std::panic::Location::caller().hash(&mut hasher);
    value.hash(&mut hasher);
    div()
        .id(ElementId::NamedInteger("text".into(), hasher.finish()))
        .role(Role::Label)
        .aria_value(value.clone())
}

/// 数の入力欄で確定した値を、min 以上 max 以下の整数にする。日本語入力のまま打った全角の数字も数として読む。
/// 空・数でない値なら None（呼ぶ側が今の値へ戻す）
pub(crate) fn committed_integer(input: &str, min: u16, max: u16) -> Option<u16> {
    let half: String = input
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from(b'0' + (c as u32 - '０' as u32) as u8),
            '．' => '.',
            _ => c,
        })
        .collect();
    let value: f64 = half.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some(value.round().clamp(f64::from(min), f64::from(max)) as u16)
}

/// 離れるまで保存しない数の欄で、確定して保存する値。欄に出した値（`shown`）のままか、今の値と同じか、数でなければ None
fn changed_integer(
    typed: &str,
    shown: &str,
    current: u16,
    range: std::ops::RangeInclusive<u16>,
) -> Option<u16> {
    if typed == shown {
        return None;
    }
    committed_integer(typed, *range.start(), *range.end()).filter(|value| *value != current)
}

/// 離れるまで保存しない欄に打った値を確定する操作か
fn is_commit(event: &InputEvent) -> bool {
    matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. })
}

/// つまみの位置の不透明度（%）
fn opacity_of(value: &SliderValue) -> u8 {
    value.end().round() as u8
}

fn is_blank_replacement(replacement: &Replacement) -> bool {
    replacement.from.is_empty() && replacement.to.is_empty()
}

fn is_blank_snippet(snippet: &Snippet) -> bool {
    snippet.name.trim().is_empty() && snippet.body.trim().is_empty()
}

/// 選んだ値を設定に入れて保存する、選ぶ部品の受け口
pub(crate) fn saver<T: 'static>(
    view: WeakEntity<SettingsView>,
    set: impl Fn(&mut Config, T) + 'static,
) -> impl Fn(T, &mut Window, &mut App) + 'static {
    move |value, _, cx| {
        let _ = view.update(cx, |this, cx| {
            this.save(cx, |config| set(config, value));
        });
    }
}

/// "#rrggbb" を色にする
pub(crate) fn hex_color(value: &str) -> Option<Hsla> {
    let normalized = config::normalize_text_color(value)?;
    let value = u32::from_str_radix(normalized.trim_start_matches('#'), 16).ok()?;
    Some(rgb(value).into())
}

/// 色を "#rrggbb" にする
pub(crate) fn color_hex(color: Hsla) -> String {
    let rgba = color.to_rgb();
    let channel = |value: f32| (value.clamp(0., 1.) * 255.).round() as u8;
    format!(
        "#{:02x}{:02x}{:02x}",
        channel(rgba.r),
        channel(rgba.g),
        channel(rgba.b)
    )
}

impl SettingsView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let config = cx.global::<Settings>().config.clone();
        let history_size = cx.new(|cx| {
            InputState::new(window, cx).default_value(config.text_history_size.to_string())
        });
        let font_family =
            cx.new(|cx| InputState::new(window, cx).default_value(config.text_font_family.clone()));
        let font_size = cx
            .new(|cx| InputState::new(window, cx).default_value(config.text_font_size.to_string()));
        let opacity = cx.new(|_| {
            SliderState::new()
                .min(f32::from(config::MIN_DRAFT_OPACITY))
                .max(f32::from(config::MAX_DRAFT_OPACITY))
                .step(OPACITY_STEP)
                .default_value(f32::from(config.text_window_opacity))
        });
        let colors = ColorTheme::ALL.map(|theme| {
            let shown = theme.shown(&config);
            let initial = hex_color(&shown).unwrap_or_default();
            ColorRow {
                picker: cx.new(|cx| ColorPickerState::new(window, cx).default_value(initial)),
                input: cx.new(|cx| InputState::new(window, cx).default_value(shown)),
                error: None,
            }
        });
        let guidance = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(4)
                .default_value(guidance_text(config.input_guidance.as_deref(), cx))
        });
        let replacement_filter = cx.new(|cx| InputState::new(window, cx));
        let snippet_filter = cx.new(|cx| InputState::new(window, cx));
        let mut subscriptions = Vec::new();
        // 履歴の件数と文字の大きさは、離れたとき（Enter でも）に確定して保存する。打つたびに保存すると、50 を 30 に打ち直す
        // 途中の 3 や、消しかけの 0 で、履歴がその場で消えてしまう
        subscriptions.push(cx.subscribe_in(
            &history_size,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if is_commit(event) {
                    let _ = this.commit_history_size(window, cx);
                }
            },
        ));
        subscriptions.push(cx.subscribe_in(
            &font_size,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if is_commit(event) {
                    let _ = this.commit_font_size(window, cx);
                }
            },
        ));
        subscriptions.push(
            cx.subscribe_in(&opacity, window, |this, _, event, window, cx| match event {
                // つまみを動かしている間は、出ているテキストウィンドウに見せるだけで保存しない。動かすたびに設定のファイルを書くことになるため
                SliderEvent::Change(value) => {
                    let opacity = opacity_of(value);
                    cx.defer(move |cx| crate::draft::preview_opacity(Some(opacity), cx));
                    cx.notify();
                }
                SliderEvent::Release(value) => {
                    let opacity = opacity_of(value);
                    this.synced_opacity = opacity;
                    // 保存できなければ、つまみを今の値に戻す
                    if !this.save(cx, move |config| config.text_window_opacity = opacity) {
                        this.follow_opacity(window, cx);
                    }
                    cx.defer(|cx| crate::draft::preview_opacity(None, cx));
                }
            }),
        );
        subscriptions.push(cx.subscribe(&font_family, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                let family = input.read(cx).value().to_string();
                this.save(cx, move |config| config.text_font_family = family);
            }
        }));
        for theme in ColorTheme::ALL {
            let index = theme as usize;
            let input = colors[index].input.clone();
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                move |this, input, event: &InputEvent, window, cx| match event {
                    InputEvent::Change if !this.syncing => {
                        let value = input.read(cx).value().to_string();
                        this.set_text_color(theme, &value, true, window, cx);
                    }
                    // 欄を空にしたまま離れたら、既定に戻ったことが分かるよう標準の色を出す
                    InputEvent::Blur if input.read(cx).value().trim().is_empty() => {
                        this.set_input(input, theme.default_color().to_owned(), window, cx);
                    }
                    _ => {}
                },
            ));
            let picker = colors[index].picker.clone();
            subscriptions.push(cx.subscribe_in(
                &picker,
                window,
                move |this, _, event: &ColorPickerEvent, window, cx| {
                    let ColorPickerEvent::Change(Some(color)) = event else {
                        return;
                    };
                    let hex = color_hex(*color);
                    // 文字色は透かせない。色見本の不透明度を動かしても、選んだ色と見本が食い違わないよう、すぐ戻す
                    if color.a < 1. {
                        let opaque = Hsla { a: 1., ..*color };
                        this.colors[index]
                            .picker
                            .update(cx, |picker, cx| picker.set_value(opaque, window, cx));
                    }
                    this.picked_text_color(theme, hex, window, cx);
                },
            ));
        }
        subscriptions.push(cx.subscribe(&guidance, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) && !this.syncing {
                // 書き換えたら自分の文になる。空にしたら、既定には戻さず「出さない」になる
                let value = input.read(cx).value().to_string();
                this.guidance_value = Some(value.clone());
                this.save(cx, move |config| config.input_guidance = Some(value));
            }
        }));
        subscriptions.push(
            cx.subscribe(&replacement_filter, |this, filter, event, cx| {
                if matches!(event, InputEvent::Change) {
                    let query = filter.read(cx).value().to_string();
                    this.replacement_matched =
                        matched_keys(&this.replacements.rows, &query, |row: &Replacement| {
                            vec![row.from.clone(), row.to.clone()]
                        });
                    cx.notify();
                }
            }),
        );
        subscriptions.push(cx.subscribe(&snippet_filter, |this, filter, event, cx| {
            if matches!(event, InputEvent::Change) {
                let query = filter.read(cx).value().to_string();
                this.snippet_matched =
                    matched_keys(&this.snippets.rows, &query, |snippet: &Snippet| {
                        vec![snippet.name.clone(), snippet.body.clone()]
                    });
                cx.notify();
            }
        }));
        // キーの記録と、Esc・Cmd+W で閉じるキーは、入力欄より先に受ける
        subscriptions.push(crate::keys::intercept(window, cx, Self::key_down));
        // 色見本で選んだ文字色を保存する前に閉じたら、ここで保存する
        subscriptions.push(cx.on_release(|this, cx| {
            if let Some((theme, hex)) = this.pending_color.take()
                && let Err(error) =
                    crate::settings::update(cx, move |config| theme.store(config, hex))
            {
                log::warn!("couldn't save the picked text color: {error}");
                cx.global_mut::<Settings>().save_error = Some(error);
            }
        }));
        // 記録中にほかのアプリへ移ったら、記録をやめる（押したキーを横取りし続けないため）
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                // タスクマネージャーやシステム設定でログイン時の起動を切り替えて、戻ってきたときに合わせる
                cx.defer(crate::autostart::follow_os);
            } else if this.recording.is_some() {
                this.stop_recording(cx);
            }
        }));
        cx.defer(crate::autostart::follow_os);
        let replacements = RowList::new(config.replacements.clone(), is_blank_replacement, |r| {
            r.from.clone()
        });
        let snippets = RowList::new(config.snippets.clone(), is_blank_snippet, |s| {
            s.name.clone()
        });
        let mut this = Self {
            category: Category::General,
            recording: None,
            tabbed_while_recording: false,
            pending_color: None,
            color_pick_generation: 0,
            hotkey_error: None,
            key_error: None,
            error: None,
            error_from_folder: false,
            folder_had_problem: cx.global::<Settings>().problems.config.is_some(),
            backup_notice: None,
            history_size,
            history_size_error: None,
            font_family,
            font_size,
            shown_history_size: config.text_history_size.to_string(),
            shown_font_size: config.text_font_size.to_string(),
            opacity,
            synced_opacity: config.text_window_opacity,
            colors,
            guidance,
            guidance_value: config.input_guidance.clone(),
            replacements,
            replacement_inputs: HashMap::new(),
            replacement_filter,
            replacement_matched: None,
            snippets,
            snippet_inputs: HashMap::new(),
            snippet_filter,
            snippet_matched: None,
            expanded: HashSet::new(),
            folder_busy: false,
            folder_error: None,
            pending_folder: None,
            focus_next: None,
            scroll: ScrollHandle::new(),
            menu_open: false,
            menu_focus: HashMap::new(),
            syncing: false,
            _subscriptions: subscriptions,
        };
        this.sync_row_inputs(window, cx);
        crate::theme::apply(window, cx);
        let save_error = cx.global_mut::<Settings>().save_error.take();
        if let Some(code) = save_error
            && !this.show_history_size_error(&code, cx)
        {
            this.show_save_error(&code, cx);
        }
        if let Some(code) = cx.global_mut::<Settings>().folder_error.take() {
            this.folder_failed(&code, cx);
        }
        this
    }

    /// トレイの ⚠ の項目から開かれたら、その問題の行がある分類を出す
    pub fn show_requested(&mut self, category: SettingsCategory, cx: &mut Context<Self>) {
        self.show_category(
            match category {
                SettingsCategory::General => Category::General,
                SettingsCategory::Keys => Category::Keys,
            },
            cx,
        );
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub(crate) fn show_category(&mut self, category: Category, cx: &mut Context<Self>) {
        // 記録中の表示は「キー操作」の分類の中にしかない。ほかへ移っても記録を続けると、見えないままキーを横取りする
        if self.recording.is_some() {
            self.stop_recording(cx);
        }
        // 足したまま書かなかった行は、分類を離れたら捨てる。戻ったときに「未入力」の行が残らないように
        if self.replacements.drop_blanks() {
            self.save_replacements(cx);
        }
        if self.snippets.drop_blanks() {
            self.save_snippets(cx);
        }
        // スクロールの位置は分類で共有しているので、前の分類の途中の位置を持ち越さない
        if self.category != category {
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        self.category = category;
        cx.notify();
    }

    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    pub fn show_error(&mut self, message: String, cx: &mut Context<Self>) {
        self.error = Some(message);
        self.error_from_folder = false;
        cx.notify();
    }

    /// 設定を変えて保存する。保存先の都合で保存できなければ、画面の下に知らせを出す
    pub(crate) fn save(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Config),
    ) -> bool {
        self.try_save(cx, change).is_ok()
    }

    /// `save` と同じことをし、保存できなければその符号を返す
    fn try_save(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Config),
    ) -> Result<(), String> {
        self.error = None;
        self.backup_notice = None;
        let result = crate::settings::update(cx, change);
        self.after_save(&result, cx);
        result
    }

    pub(crate) fn after_save(&mut self, result: &Result<(), String>, cx: &mut Context<Self>) {
        match result {
            Ok(()) => cx.notify(),
            Err(code) => self.show_save_error(code, cx),
        }
    }

    fn show_save_error(&mut self, code: &str, cx: &mut Context<Self>) {
        let message = mawok_core::ui::errors::settings_failure(code, lang(cx));
        self.show_error(message, cx);
        self.error_from_folder =
            mawok_core::ui::errors::settings_save_problem(code, lang(cx)).is_some();
    }

    /// 保存先に書けず、設定を書く前の値に戻した。スイッチ・選択肢・件数は設定に合わせて戻るが、打って直す欄は、
    /// 打った内容を残す。戻すと打っていた文章が消えるため
    pub(crate) fn save_failed(&mut self, code: &str, window: &mut Window, cx: &mut Context<Self>) {
        // 「既定に戻す」で出した案内は打った内容ではないので、設定に残っている案内を出し直す
        if self.guidance_value.is_none() {
            self.guidance_value = cx.global::<Settings>().config.input_guidance.clone();
            let text = guidance_text(self.guidance_value.as_deref(), cx);
            self.set_textarea(&self.guidance.clone(), text, window, cx);
        }
        self.show_save_error(code, cx);
    }

    pub(crate) fn save_replacements(&mut self, cx: &mut Context<Self>) {
        let items = self.replacements.items();
        self.save(cx, move |config| config.replacements = items);
    }

    pub(crate) fn save_snippets(&mut self, cx: &mut Context<Self>) {
        let items = self.snippets.items();
        self.save(cx, move |config| config.snippets = items);
    }

    /// 設定のファイルがほかで変わったか、バックアップから戻した・保存先を替えたことで設定が替わった。
    /// 画面側で持っている一覧と欄を、新しい設定から写し直す。打っている途中の値（離れるまで保存しない件数、読めない色）は消さない
    pub fn recopy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let config = cx.global::<Settings>().config.clone();
        self.replacements.recopy(config.replacements.clone());
        self.snippets.recopy(config.snippets.clone());
        self.guidance_value = config.input_guidance.clone();
        let font_family = self.font_family.clone();
        self.set_input(&font_family, config.text_font_family.clone(), window, cx);
        self.follow_numbers(window, cx);
        let guidance = self.guidance.clone();
        let text = guidance_text(config.input_guidance.as_deref(), cx);
        self.set_textarea(&guidance, text, window, cx);
        for theme in ColorTheme::ALL {
            let index = theme as usize;
            let shown = theme.shown(&config);
            if self.colors[index].error.is_none() {
                let input = self.colors[index].input.clone();
                self.set_input(&input, shown.clone(), window, cx);
            }
            if let Some(color) = hex_color(&shown) {
                self.colors[index]
                    .picker
                    .update(cx, |picker, cx| picker.set_value(color, window, cx));
            }
        }
        self.sync_row_inputs(window, cx);
        cx.notify();
    }

    /// 設定がこの画面の外（テキストウィンドウの文字の大きさのキーなど）で変わった。数で持つ欄を今の値にする。
    pub fn follow_config(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 保存先が戻った・設定のファイルを読めたので、保存できないという知らせは当たらない
        let problem = cx.global::<Settings>().problems.config.is_some();
        if std::mem::replace(&mut self.folder_had_problem, problem)
            && !problem
            && std::mem::take(&mut self.error_from_folder)
        {
            self.error = None;
        }
        self.follow_numbers(window, cx);
        // 既定の案内はホットキー・キー操作・表示言語から作るので、既定のままなら作り直す
        if self.guidance_value.is_none() {
            let text = guidance_text(None, cx);
            self.set_textarea(&self.guidance.clone(), text, window, cx);
        }
        cx.notify();
    }

    /// 数で持つ欄を今の値にする。打っている途中の欄は、離れたときに確定するので触らない。
    /// フォーカスがあっても書き換えていなければ今の値にする。古い値を残すと、離れたときにその値へ戻してしまう
    fn follow_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing = |input: &Entity<InputState>, shown: &str, cx: &App| {
            let input = input.read(cx);
            input.focus_handle(cx).is_focused(window) && input.value() != shown
        };
        let history_size = typing(&self.history_size, &self.shown_history_size, cx);
        let font_size = typing(&self.font_size, &self.shown_font_size, cx);
        if !history_size {
            self.show_history_size(window, cx);
        }
        if !font_size {
            self.show_font_size(window, cx);
        }
        self.follow_opacity(window, cx);
    }

    fn show_history_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let size = cx.global::<Settings>().config.text_history_size.to_string();
        self.shown_history_size.clone_from(&size);
        self.set_input(&self.history_size.clone(), size, window, cx);
    }

    fn show_font_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let size = cx.global::<Settings>().config.text_font_size.to_string();
        self.shown_font_size.clone_from(&size);
        self.set_input(&self.font_size.clone(), size, window, cx);
    }

    /// テキストウィンドウから定型文を足した。並びの末尾に足す（保存はテキストウィンドウの側でする）
    pub fn snippet_added(&mut self, snippet: Snippet, window: &mut Window, cx: &mut Context<Self>) {
        self.snippets.add(vec![snippet]);
        self.sync_row_inputs(window, cx);
        cx.notify();
    }

    /// `snippet_added` で足した定型文を保存できなかった。残すと、次に画面で直したときに一緒に保存される
    pub fn snippet_not_added(
        &mut self,
        snippet: &Snippet,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self
            .snippets
            .rows
            .iter()
            .rposition(|row| row.item == *snippet)
        {
            self.snippets.remove(index);
            self.sync_row_inputs(window, cx);
            cx.notify();
        }
    }

    /// 窓を閉じる前に、離れるまで保存しない欄（履歴の件数・文字の大きさ）に打った値を確定する。
    /// 確定できなければ、次に設定ウィンドウを開いたときに知らせる
    pub fn commit_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let failed = [
            self.commit_font_size(window, cx),
            self.commit_history_size(window, cx),
        ];
        if let Some(code) = failed.into_iter().find_map(Result::err) {
            cx.global_mut::<Settings>().save_error = Some(code);
        }
    }

    /// 件数がピン留めより少ないので保存しなかったのなら、件数の行に知らせを出して true を返す
    fn show_history_size_error(&mut self, code: &str, cx: &mut Context<Self>) -> bool {
        let Some(count) = code.strip_prefix(mawok_core::error_codes::HISTORY_SIZE_BELOW_PINNED)
        else {
            return false;
        };
        self.history_size_error = Some(
            Msg::SettingsHistorySizePinnedError.fmt(lang(cx), &[("count", &count.to_owned())]),
        );
        cx.notify();
        true
    }

    /// 背景の不透明度のつまみを、今の設定の値にする。設定のほかの項目が変わっただけのときは、動かしている途中のつまみを戻さない
    fn follow_opacity(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let opacity = cx.global::<Settings>().config.text_window_opacity;
        if std::mem::replace(&mut self.synced_opacity, opacity) == opacity {
            return;
        }
        self.opacity.update(cx, |slider, cx| {
            slider.set_value(f32::from(opacity), window, cx)
        });
    }

    /// 件数の欄に打った値を確定する。保存できなければ、その符号を返す
    fn commit_history_size(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let current = cx.global::<Settings>().config.text_history_size;
        let typed = self.history_size.read(cx).value().to_string();
        // 前に出した「ピン留めより少なくできない」は、打ち直して離れたら消す
        if self.history_size_error.take().is_some() {
            cx.notify();
        }
        // 空のまま離れたら、保存せずに今の件数へ戻す。0 は履歴を使わない値なので保存する
        let size = changed_integer(
            &typed,
            &self.shown_history_size,
            current,
            0..=config::MAX_DRAFT_HISTORY_SIZE,
        );
        let result = match size {
            Some(size) => {
                self.error = None;
                actions::set_history_size(cx, size)
            }
            None => Ok(()),
        };
        if let Err(code) = &result
            && !self.show_history_size_error(code, cx)
        {
            self.show_save_error(code, cx);
        }
        // 保存できなければ、欄を今の件数に戻す。戻さないと、保存されていない値が欄に残る
        self.show_history_size(window, cx);
        cx.notify();
        result
    }

    /// 文字の大きさの欄に打った値を確定する。保存できなければ、その符号を返す
    fn commit_font_size(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let current = cx.global::<Settings>().config.text_font_size;
        let typed = self.font_size.read(cx).value().to_string();
        let size = changed_integer(
            &typed,
            &self.shown_font_size,
            current,
            config::MIN_DRAFT_FONT_SIZE..=config::MAX_DRAFT_FONT_SIZE,
        );
        let result = match size {
            Some(size) => self.try_save(cx, move |config| config.text_font_size = size),
            None => Ok(()),
        };
        self.show_font_size(window, cx);
        result
    }

    /// 欄の値を、設定から書き換える。書き換えで出る Change を、利用者の入力として保存し直さない
    pub(crate) fn set_input(
        &mut self,
        input: &Entity<InputState>,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if input.read(cx).value() == value.as_str() {
            return;
        }
        self.syncing = true;
        input.update(cx, |input, cx| input.set_value(value, window, cx));
        self.syncing = false;
    }

    /// 複数行の欄の値を、設定から書き換える（`set_input` と同じ）
    pub(crate) fn set_textarea(
        &mut self,
        input: &Entity<TextareaState>,
        value: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if input.read(cx).value() == value.as_str() {
            return;
        }
        self.syncing = true;
        input.update(cx, |input, cx| input.set_value(value, window, cx));
        self.syncing = false;
    }

    /// 欄か色見本で文字色を変える。読めない値は保存せず、その旨を出す。空と標準の色は、既定（空）として保存する
    fn set_text_color(
        &mut self,
        theme: ColorTheme,
        value: &str,
        from_input: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = theme as usize;
        let lang = lang(cx);
        // 色見本の分を待たずに欄から直したら、待っている分は保存しない
        self.pending_color = None;
        let color = if value.trim().is_empty() {
            Some(String::new())
        } else {
            config::normalize_text_color(value)
        };
        let Some(color) = color else {
            self.colors[index].error =
                Some(Msg::SettingsDraftTextColorInvalid.fmt(lang, &[("value", &value.to_owned())]));
            cx.notify();
            return;
        };
        self.colors[index].error = None;
        if !from_input {
            self.set_input(&self.colors[index].input.clone(), color.clone(), window, cx);
        } else if let Some(shown) = hex_color(if color.is_empty() {
            theme.default_color()
        } else {
            &color
        }) {
            self.colors[index]
                .picker
                .update(cx, |picker, cx| picker.set_value(shown, window, cx));
        }
        self.save(cx, move |config| theme.store(config, color));
    }

    /// 色見本で選んだ文字色。欄にはすぐ出し、保存は動きが止まってから 1 回だけにする。1 歩ごとに保存すると、
    /// クラウドストレージの保存先では同期が続き、ほかのデバイスも読み直しを繰り返すため（「背景の不透明度」は放したときに保存する）
    fn picked_text_color(
        &mut self,
        theme: ColorTheme,
        hex: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = theme as usize;
        self.set_input(&self.colors[index].input.clone(), hex.clone(), window, cx);
        self.pending_color = Some((theme, hex));
        self.color_pick_generation += 1;
        let generation = self.color_pick_generation;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(300))
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.color_pick_generation == generation
                    && let Some((theme, hex)) = this.pending_color.take()
                {
                    this.set_text_color(theme, &hex, false, window, cx);
                }
            });
        })
        .detach();
    }

    /// 入力欄の案内を既定に戻す
    pub(crate) fn reset_guidance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 保存できなかったら、書き換えた案内のままにする（既定に戻すをもう一度押せる）
        if self.save(cx, |config| config.input_guidance = None) {
            self.guidance_value = None;
            let text = guidance_text(None, cx);
            self.set_textarea(&self.guidance.clone(), text, window, cx);
        }
    }

    /// 一覧の行の欄を、行に合わせて作る・捨てる
    pub(crate) fn sync_row_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys: HashSet<RowKey> = self.replacements.rows.iter().map(|row| row.key).collect();
        self.replacement_inputs.retain(|key, _| keys.contains(key));
        for row in self.replacements.rows.clone() {
            if let Some(inputs) = self.replacement_inputs.get(&row.key) {
                let (from, to) = (inputs.from.clone(), inputs.to.clone());
                self.set_input(&from, row.item.from.clone(), window, cx);
                self.set_input(&to, row.item.to.clone(), window, cx);
                continue;
            }
            let key = row.key;
            let from =
                cx.new(|cx| InputState::new(window, cx).default_value(row.item.from.clone()));
            let to = cx.new(|cx| InputState::new(window, cx).default_value(row.item.to.clone()));
            let subscriptions = [(from.clone(), true), (to.clone(), false)]
                .into_iter()
                .map(|(input, is_from)| {
                    cx.subscribe(&input, move |this, input, event, cx| {
                        if !matches!(event, InputEvent::Change) || this.syncing {
                            return;
                        }
                        let value = input.read(cx).value().to_string();
                        if let Some(item) = this.replacements.get_mut(key) {
                            if is_from {
                                item.from = value;
                            } else {
                                item.to = value;
                            }
                            this.save_replacements(cx);
                        }
                    })
                })
                .collect();
            self.replacement_inputs.insert(
                key,
                ReplacementInputs {
                    from,
                    to,
                    _subscriptions: subscriptions,
                },
            );
        }
        let keys: HashSet<RowKey> = self.snippets.rows.iter().map(|row| row.key).collect();
        self.snippet_inputs.retain(|key, _| keys.contains(key));
        self.expanded.retain(|key| keys.contains(key));
        for row in self.snippets.rows.clone() {
            if let Some(inputs) = self.snippet_inputs.get(&row.key) {
                let (name, body) = (inputs.name.clone(), inputs.body.clone());
                self.set_input(&name, row.item.name.clone(), window, cx);
                self.set_textarea(&body, row.item.body.clone(), window, cx);
                continue;
            }
            let key = row.key;
            let name =
                cx.new(|cx| InputState::new(window, cx).default_value(row.item.name.clone()));
            let body = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(4)
                    .default_value(row.item.body.clone())
            });
            let subscriptions = vec![
                cx.subscribe(&name, move |this, input, event, cx| {
                    if !matches!(event, InputEvent::Change) || this.syncing {
                        return;
                    }
                    let value = input.read(cx).value().to_string();
                    if let Some(item) = this.snippets.get_mut(key) {
                        item.name = value;
                        this.save_snippets(cx);
                    }
                }),
                cx.subscribe(&body, move |this, input, event, cx| {
                    if !matches!(event, InputEvent::Change) || this.syncing {
                        return;
                    }
                    let value = input.read(cx).value().to_string();
                    if let Some(item) = this.snippets.get_mut(key) {
                        item.body = value;
                        this.save_snippets(cx);
                    }
                }),
            ];
            self.snippet_inputs.insert(
                key,
                SnippetInputs {
                    name,
                    body,
                    _subscriptions: subscriptions,
                },
            );
        }
    }

    pub(crate) fn start_recording(&mut self, target: Recording, cx: &mut Context<Self>) {
        self.hotkey_error = None;
        self.key_error = None;
        self.recording = Some(target);
        self.tabbed_while_recording = false;
        // 押したキーでテキストウィンドウが出ないように、今のホットキーを止める。
        // テキストウィンドウの操作の記録でも止め、ホットキーと同じキーを押したら重なりとして知らせる
        if let Err(error) = crate::hotkey::pause(cx) {
            log::warn!("couldn't pause the hotkey: {error}");
        }
        cx.notify();
    }

    pub(crate) fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        // 記録の途中に出した「使えません」は、やめた後には当たらない
        self.hotkey_error = None;
        self.key_error = None;
        crate::hotkey::resume(cx);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let composing = self.composing(window, cx);
        let key = crate::keys::pressed(event, composing, window);
        let platform = Platform::current();
        if let Some(target) = self.recording {
            // IME が処理したキー（変換中の Esc など）は、変換の操作なので記録にも中止にも使わない
            if is_ime_key(&key) {
                return;
            }
            // 記録中に出る「既定に戻す」「割り当てを解除」「キャンセル」へ、キーボードだけでも移って押せるようにする。
            // 修飾キーなしの Tab と Shift+Tab は、記録できるキーではないので通す。移った後の修飾キーなしの Enter と Space も、
            // ボタンを押すキーとして通す（どちらも、修飾キーなしではホットキーにもテキストウィンドウの操作にもできない）
            let only_shift = !key.meta && !key.ctrl && !key.alt;
            if key.key == "Tab" && only_shift {
                self.tabbed_while_recording = true;
                return;
            }
            if self.tabbed_while_recording
                && mawok_core::ui::keys::has_no_modifiers(&key)
                && (key.key == "Enter" || key.key == " ")
            {
                return;
            }
            cx.stop_propagation();
            self.record_key(target, &key, platform, cx);
            return;
        }
        if is_quit_key(&key, platform) {
            cx.stop_propagation();
            cx.defer(crate::windows::quit);
            return;
        }
        // 確かめのダイアログ（保存先を替えるときの確かめ・バックアップから戻す・履歴の削除）や、メニュー（行の「…」・
        // 消去までの時間）・色見本を出している間は、Esc で設定画面を閉じない。ダイアログ・メニュー・色見本が Esc を受け持つ
        let picking = self
            .colors
            .iter()
            .any(|color| color.picker.read(cx).is_open());
        if window.has_active_dialog(cx) || self.menu_open || picking {
            return;
        }
        if is_close_window_key(&key, platform) && !composing {
            cx.stop_propagation();
            // この窓を更新している最中なので、受け口から戻ってから閉じる
            cx.defer(crate::windows::close_settings);
        }
    }

    fn composing(&self, window: &Window, cx: &App) -> bool {
        let textareas = std::iter::once(&self.guidance)
            .chain(self.snippet_inputs.values().map(|inputs| &inputs.body))
            .any(|input| {
                let input = input.read(cx);
                input.focus_handle(cx).is_focused(window) && input.is_composing()
            });
        if textareas {
            return true;
        }
        let inputs = [
            &self.history_size,
            &self.font_family,
            &self.font_size,
            &self.replacement_filter,
            &self.snippet_filter,
            &self.colors[0].input,
            &self.colors[1].input,
        ];
        inputs
            .into_iter()
            .chain(
                self.replacement_inputs
                    .values()
                    .flat_map(|inputs| [&inputs.from, &inputs.to]),
            )
            .chain(self.snippet_inputs.values().map(|inputs| &inputs.name))
            .any(|input| {
                let input = input.read(cx);
                input.focus_handle(cx).is_focused(window) && input.is_composing()
            })
    }

    fn record_key(
        &mut self,
        target: Recording,
        key: &mawok_core::ui::keys::KeyEvent,
        platform: Platform,
        cx: &mut Context<Self>,
    ) {
        use mawok_core::ui::keys::{is_unsupported_key, to_accelerator, to_draft_key};
        let lang = lang(cx);
        if key.key == "Escape" {
            self.stop_recording(cx);
            return;
        }
        let accelerator = match target {
            Recording::Hotkey => to_accelerator(key, platform),
            Recording::Action(_) => to_draft_key(key, platform),
        };
        // 修飾キーだけのときや、登録できないキーのときは、次のキーを待つ。登録できないキーは、そう知らせる
        let Some(accelerator) = accelerator else {
            if is_unsupported_key(key) {
                let message = Msg::SettingsKeyUnsupported.text(lang).to_owned();
                match target {
                    Recording::Hotkey => self.hotkey_error = Some(message),
                    Recording::Action(action) => self.key_error = Some((action, message)),
                }
                cx.notify();
            }
            return;
        };
        match target {
            Recording::Hotkey => self.set_hotkey(&accelerator, cx),
            Recording::Action(action) => self.assign_draft_key(action, &accelerator, cx),
        }
    }

    /// キーを割り当てられなかった理由の文
    pub(crate) fn key_message(&self, code: &str, key: &str, cx: &App) -> String {
        let lang = lang(cx);
        mawok_core::ui::keys::key_rejection_message(code, key, Platform::current(), lang)
    }

    /// ホットキーを変える。空文字で外す
    pub(crate) fn set_hotkey(&mut self, accelerator: &str, cx: &mut Context<Self>) {
        use mawok_core::ui::keys::{format_keys, is_key_rejection};
        self.hotkey_error = None;
        self.recording = None;
        let lang = lang(cx);
        if let Err(code) = actions::set_hotkey(cx, accelerator) {
            // テキストウィンドウの操作と重なって断られたときと、保存先の都合のときは、その理由を出す
            if is_key_rejection(&code)
                || mawok_core::ui::errors::settings_save_problem(&code, lang).is_some()
            {
                self.hotkey_error = Some(self.key_message(&code, accelerator, cx));
            } else {
                // それ以外は OS に登録できなかった。OS の文は画面に出さずにログに残す
                log::warn!("couldn't set the hotkey: {code}");
                let current = keys::key_name(&cx.global::<Settings>().config.hotkey, lang);
                self.hotkey_error = Some(Msg::SettingsHotkeyUnavailable.fmt(
                    lang,
                    &[
                        ("keys", &format_keys(accelerator, Platform::current())),
                        ("current", &current),
                    ],
                ));
            }
        }
        cx.notify();
    }
}

/// 入力欄の案内の欄に出す文。既定のときは、テキストウィンドウに出るのと同じ既定の案内を、今の言語とホットキーで作って見せる
pub(crate) fn guidance_text(setting: Option<&str>, cx: &App) -> String {
    let settings = cx.global::<Settings>();
    let config = &settings.config;
    let (by_desktop, desktop_keys) = (
        cx.global::<crate::hooks::Hooks>().0.hotkey_by_desktop(),
        cx.global::<crate::hooks::Hooks>()
            .0
            .desktop_hotkey()
            .and_then(|d| d.keys),
    );
    draft_guidance(
        setting,
        guidance_hotkey(&config.hotkey, by_desktop, desktop_keys.as_deref()),
        &config.text_window_keys,
        Platform::current(),
        settings.problems.hotkey,
        lang(cx),
    )
}

/// 節。見出しと、区切り線で分けた行のカード
#[track_caller]
pub(crate) fn section(title: Option<String>, rows: Vec<AnyElement>, cx: &App) -> Div {
    // 行の印の ID は、同じ画面の節の間で重ならないよう、呼んだ場所で分ける
    let place = std::panic::Location::caller();
    let place = SharedString::from(format!("{}:{}", place.file(), place.line()));
    let theme = cx.theme();
    let last = rows.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .when_some(title, |this, title| {
            this.child(
                div()
                    .px_1()
                    // 大きさは指定せず本文の大きさにする。gpui-kit の GroupBox の題（group_box.rs）と同じで、下の行の名前（text_sm）より大きい
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.muted_foreground)
                    .child(text(title)),
            )
        })
        .child(
            div()
                .flex()
                .flex_col()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.background)
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    div()
                        .when(index != last, |this| {
                            this.border_b_1().border_color(theme.border)
                        })
                        .child(crate::reveal::target((place.clone(), index), row))
                })),
        )
}

/// 設定の1行。既定から変えた設定には、左端に印を付ける（読み上げは「変更済み」）
pub(crate) fn row(
    id: impl Into<ElementId>,
    modified: bool,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .relative()
        .flex()
        .flex_col()
        .gap_2()
        .px_4()
        .py_3()
        .when(modified, |this| {
            this.child(modified_mark(cx).top_2().bottom_2().left_0())
        })
}

/// 既定から変えた設定の左端に付ける印。置く位置は呼ぶ側が決める
pub(crate) fn modified_mark(cx: &App) -> ObservedElement<Stateful<Div>> {
    div()
        .id("modified")
        .test_support()
        .role(Role::Image)
        .aria_label(Msg::SettingsModified.text(lang(cx)))
        .absolute()
        .w(px(2.))
        .bg(cx.theme().primary)
}

/// 一覧に1件足すボタン
pub(crate) fn add_button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .outline()
        .icon(Icon::new(IconName::Plus))
        .child(text(label))
}

/// 絞り込める一覧。絞り込みに当たる行がなければ、代わりに `no_match_id` の文を出す。1件も登録がなければ何も出さない
pub(crate) fn filtered_list(
    list: impl IntoElement,
    empty: bool,
    filtering: bool,
    no_match_id: &'static str,
    cx: &App,
) -> Option<AnyElement> {
    if !empty {
        return Some(list.into_any_element());
    }
    filtering.then(|| {
        div()
            .id(no_match_id)
            .test_support()
            .px_1()
            .text_sm()
            .text_color(cx.theme().muted_foreground)
            .child(text(Msg::SettingsFilterNoMatch.text(lang(cx))))
            .into_any_element()
    })
}

/// 行の題と、右に寄せた操作
pub(crate) fn field(label: impl Into<SharedString>, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .min_h_8()
        .child(div().flex_1().text_sm().child(text(label)))
        .child(control)
}

/// 行の下の説明（状態と事実だけ）。
/// ADR: 文字の大きさは、gpui-kit の Form の欄の説明（form/field.rs の text_xs）に揃える
pub(crate) fn description(value: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text(value))
}

/// 行の下の、入れた値を受け付けられなかった理由
pub(crate) fn field_error(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    cx: &App,
) -> ObservedElement<Stateful<Div>> {
    div()
        .id(id)
        .test_support()
        .text_xs()
        .text_color(cx.theme().danger)
        .child(text(value))
}

/// 問題や失敗の知らせ
pub(crate) fn problem_alert(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
) -> ObservedElement<Stateful<Div>> {
    let value: SharedString = value.into();
    spoken_alert(
        id,
        value.clone(),
        Alert::error("alert", value.clone()).test_text(value),
    )
    .test_support()
}

/// 問題や失敗の知らせ（`alert`）を、読み上げに出す文（`spoken`）を持つ要素で包む。
/// FIX: gpui-kit の Alert は、読み上げに出る要素（役割 Alert）に文を渡さず、名前が空になる。包む要素を、文を持つ Label にする
pub(crate) fn spoken_alert(
    id: impl Into<ElementId>,
    spoken: impl Into<SharedString>,
    alert: impl IntoElement,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Label)
        .aria_value(spoken)
        .child(alert)
}

pub(crate) fn outline_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Button {
    Button::new(id).outline().child(text(label))
}

/// アイコンだけのボタン。名前は、読み上げとツールチップの両方に出す
pub(crate) fn icon_button(
    id: impl Into<ElementId>,
    icon: impl Into<Icon>,
    label: impl Into<SharedString>,
) -> Button {
    let label = label.into();
    Button::new(id)
        .ghost()
        .icon(icon)
        .accessibility_label(label.clone())
        .tooltip(label)
}

/// メニューを開くボタンにする。開くのは、この後に付けるメニューの側が行う。
/// FIX: 押したときの処理が無いボタンは、支援技術に「押せる」と伝わらず、VoiceOver などから開けない。何もしない処理を付ける
pub(crate) fn menu_trigger(button: Button) -> Button {
    button.on_click(|_, _, _| {})
}

/// 欄の名前。文字の大きさは gpui-kit の Form の欄の名前（form/field.rs）と同じにする
pub(crate) fn field_label(value: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(text(value))
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(focus) = self.focus_next.take() {
            window.focus(&focus, cx);
        }
        let lang = lang(cx);
        let theme = cx.theme().clone();
        let content: AnyElement = match self.category {
            Category::General => self.render_general(window, cx).into_any_element(),
            Category::Keys => self.render_keys(window, cx).into_any_element(),
            Category::Text => self.render_text(window, cx).into_any_element(),
            Category::Copy => self.render_copy(window, cx).into_any_element(),
            Category::Snippets => self.render_snippets(window, cx).into_any_element(),
            Category::About => self.render_about(window, cx).into_any_element(),
        };
        let current = self.category;
        let content = div()
            .id("settings")
            .size_full()
            .flex()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(
                // キーは gpui-kit の Tabs に任せる。Tab で一覧に1回だけ止まり、上下キーで移って Enter・Space で選ぶ
                Tabs::new("categories")
                    .axis(Axis::Vertical)
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .w(px(192.))
                    .flex_none()
                    .p_2()
                    .border_r_1()
                    .border_color(theme.sidebar_border)
                    .bg(theme.sidebar)
                    .children(Category::ALL.into_iter().map(|category| {
                        let active = category == current;
                        let hover = if theme.mode.is_dark() {
                            theme.accent.opacity(0.5)
                        } else {
                            theme.accent
                        };
                        let pressed = theme.tokens.button_active;
                        let ring = theme.ring;
                        div()
                            .id(category.id())
                            .test_support()
                            .when(category == Category::About, |this| this.mt_auto())
                            .child(
                                Tab::new(SharedString::from(format!("category-{}", category.id())))
                                    // タブの名前は、中の文から補われない
                                    .accessibility_label(category.label().text(lang))
                                    .selected(active)
                                    .w_full()
                                    .h_8()
                                    .px_2p5()
                                    .gap_2()
                                    .justify_start()
                                    .rounded_md()
                                    .text_sm()
                                    .line_height(relative(1.25))
                                    .whitespace_nowrap()
                                    .map(|this| {
                                        if active {
                                            this.bg(theme.sidebar_accent)
                                                .text_color(theme.sidebar_accent_foreground)
                                        } else {
                                            this.text_color(theme.secondary_foreground)
                                                .hover(move |style| style.bg(hover))
                                                .active(move |style| style.bg(pressed))
                                        }
                                    })
                                    // 素の部品は枠を持たないので、キーで移ったときの枠を gpui-kit の見た目付きのタブと同じ形で付ける
                                    .focus_visible(move |style| {
                                        style.shadow(vec![BoxShadow {
                                            color: ring,
                                            offset: point(px(0.), px(0.)),
                                            blur_radius: px(0.),
                                            spread_radius: px(2.),
                                            inset: true,
                                        }])
                                    })
                                    .child(category.icon().size_4())
                                    .child(text(category.label().text(lang)))
                                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                        this.show_category(category, cx)
                                    })),
                            )
                    })),
            )
            .child(
                // 入りきらない分は、ウィンドウを伸ばさずにこの区画の中でスクロールする
                div()
                    .id("content")
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(crate::reveal::container(
                        &self.scroll,
                        div()
                            .id("content-scroll")
                            .test_support()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_5()
                            .p_6()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(
                                div()
                                    .id("category-title")
                                    .test_support()
                                    // 大きさは指定せず本文の大きさにする。gpui-kit の設定のページの題（setting/page.rs）と同じ
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(text(current.label().text(lang))),
                            )
                            .child(content),
                    ))
                    .vertical_scrollbar(&self.scroll)
                    // 長い一覧の下でも見えるよう、知らせは画面の下に留める
                    .when_some(self.error.clone(), |this, error| {
                        this.child(
                            spoken_alert(
                                "settings-error",
                                error.clone(),
                                Alert::error("settings-error-alert", error.clone())
                                    .test_text(error),
                            )
                            .test_support()
                            .px_6()
                            .pb_4(),
                        )
                    }),
            );
        crate::title_bar::wrap(
            content.into_any_element(),
            lang.settings_title(),
            window,
            crate::windows::close_settings_requested,
            None,
        )
    }
}
