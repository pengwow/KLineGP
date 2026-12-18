//! P4 参数弹窗纯状态机测试：字段格式化、焦点、编辑、确认与键盘语义。

use klinegp_core::indicator::{
    DialogKeyOutcome, IndicatorId, IndicatorKey, IndicatorKind, ParamDialog,
};
use klinegp_core::input::Key;

fn dialog(kind: IndicatorKind) -> ParamDialog {
    match kind {
        IndicatorKind::Ma => ParamDialog::new(IndicatorId(9), IndicatorKey::ma(20)),
        IndicatorKind::Ema => ParamDialog::new(IndicatorId(9), IndicatorKey::ema(20)),
        IndicatorKind::Vol => ParamDialog::new(IndicatorId(9), IndicatorKey::vol()),
        IndicatorKind::Macd => ParamDialog::new(IndicatorId(9), IndicatorKey::macd(12, 26, 9)),
        IndicatorKind::Boll => ParamDialog::new(IndicatorId(9), IndicatorKey::boll(20, 2.0)),
        IndicatorKind::Kdj => ParamDialog::new(IndicatorId(9), IndicatorKey::kdj(9, 3, 3)),
        IndicatorKind::Rsi => ParamDialog::new(IndicatorId(9), IndicatorKey::rsi(&[6, 12, 24])),
    }
}

fn field_texts(dialog: &ParamDialog) -> Vec<&str> {
    dialog.fields().iter().map(String::as_str).collect()
}

/// 激活字段、清空后用 input_char 写入指定文本。
fn set_field(dialog: &mut ParamDialog, index: usize, text: &str) {
    assert!(dialog.activate_field(index), "field {index} must exist");
    while !dialog.fields()[index].is_empty() {
        assert!(dialog.backspace());
    }
    for ch in text.chars() {
        assert!(dialog.input_char(ch), "input_char rejected {ch:?}");
    }
}

#[test]
fn new_and_try_new_format_fields_and_metadata() {
    let macd = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9));
    assert_eq!(macd.indicator(), IndicatorId(3));
    assert_eq!(macd.original_key(), &IndicatorKey::macd(12, 26, 9));
    assert_eq!(macd.kind(), IndicatorKind::Macd);
    assert_eq!(macd.title(), "指标参数 · MACD");
    assert_eq!(macd.labels(), &["快线", "慢线", "信号"]);
    assert_eq!(field_texts(&macd), ["12", "26", "9"]);
    assert_eq!(macd.active_field(), Some(0));
    assert_eq!(macd.error(), None);

    let boll = ParamDialog::new(IndicatorId(4), IndicatorKey::boll(20, 2.5));
    assert_eq!(boll.title(), "指标参数 · BOLL");
    assert_eq!(boll.labels(), &["周期", "倍数"]);
    assert_eq!(field_texts(&boll), ["20", "2.5"]);
    assert_eq!(boll.kind(), IndicatorKind::Boll);

    let kdj = dialog(IndicatorKind::Kdj);
    assert_eq!(kdj.labels(), &["周期", "K 平滑", "D 平滑"]);
    assert_eq!(field_texts(&kdj), ["9", "3", "3"]);
    let rsi = dialog(IndicatorKind::Rsi);
    assert_eq!(rsi.labels(), &["周期1", "周期2", "周期3"]);
    assert_eq!(field_texts(&rsi), ["6", "12", "24"]);
    let ma = dialog(IndicatorKind::Ma);
    assert_eq!(ma.title(), "指标参数 · MA");
    assert_eq!(ma.labels(), &["周期"]);
    assert_eq!(field_texts(&ma), ["20"]);
    assert_eq!(ma.active_field(), Some(0));
    let ema = dialog(IndicatorKind::Ema);
    assert_eq!(ema.title(), "指标参数 · EMA");
    assert_eq!(field_texts(&ema), ["20"]);

    // 0 参数：new 得到空字段与 None 焦点；try_new 返回 None。
    let mut vol = dialog(IndicatorKind::Vol);
    assert_eq!(vol.title(), "指标参数 · VOL");
    assert!(vol.labels().is_empty());
    assert!(vol.fields().is_empty());
    assert_eq!(vol.active_field(), None);
    assert_eq!(vol.error(), None);
    assert!(ParamDialog::try_new(IndicatorId(9), IndicatorKey::vol()).is_none());
    assert!(!vol.activate_field(0));
    assert!(!vol.input_char('1'));
    assert!(!vol.backspace());

    let some = ParamDialog::try_new(IndicatorId(5), IndicatorKey::kdj(9, 3, 3))
        .expect("non-empty params give a dialog");
    assert_eq!(some.indicator(), IndicatorId(5));
    assert_eq!(some.kind(), IndicatorKind::Kdj);
    assert_eq!(field_texts(&some), ["9", "3", "3"]);
    assert_eq!(some.active_field(), Some(0));

    // 整数参数不带 .0，小数字段保留最短表示。
    let decimal = ParamDialog::try_new(IndicatorId(1), IndicatorKey::boll(30, 0.25)).unwrap();
    assert_eq!(field_texts(&decimal), ["30", "0.25"]);
}

#[test]
fn activate_field_bounds_and_input_char_filtering() {
    let mut d = dialog(IndicatorKind::Macd);
    assert!(d.activate_field(2));
    assert_eq!(d.active_field(), Some(2));
    assert!(!d.activate_field(3));
    assert_eq!(d.active_field(), Some(2));
    assert_eq!(d.fields()[2], "9");

    assert!(d.activate_field(1));
    assert!(d.input_char('3'));
    assert_eq!(d.fields()[1], "263");
    assert!(d.input_char('.'));
    assert_eq!(d.fields()[1], "263.");
    assert!(!d.input_char('a'));
    assert!(!d.input_char('-'));
    assert!(!d.input_char(' '));
    assert_eq!(d.fields()[1], "263.");
    assert!(d.activate_field(0));
    assert!(d.input_char('4'));
    assert_eq!(d.fields()[0], "124");
    assert_eq!(d.fields()[2], "9", "other fields untouched");

    // 12 字符上限：第 13 个字符拒绝且字段不变。
    let mut limited = ParamDialog::new(IndicatorId(1), IndicatorKey::ma(20));
    set_field(&mut limited, 0, "");
    for _ in 0..12 {
        assert!(limited.input_char('7'));
    }
    assert_eq!(limited.fields()[0], "777777777777");
    assert_eq!(limited.fields()[0].len(), 12);
    assert!(!limited.input_char('7'));
    assert_eq!(limited.fields()[0], "777777777777");
    assert!(limited.backspace());
    assert_eq!(limited.fields()[0].len(), 11);
    assert!(limited.input_char('8'));
    assert_eq!(limited.fields()[0], "777777777778");

    // 无焦点（0 参数）不能输入。
    let mut vol = dialog(IndicatorKind::Vol);
    assert!(!vol.input_char('1'));
    assert!(!vol.input_char('.'));

    // 写入合法字符会清除已有错误。
    let mut cleared = ParamDialog::new(IndicatorId(1), IndicatorKey::ma(20));
    set_field(&mut cleared, 0, "0");
    assert!(cleared.confirm().is_err());
    assert!(cleared.error().is_some());
    set_field(&mut cleared, 0, "");
    assert!(cleared.error().is_none());
    assert!(cleared.input_char('5'));
    assert_eq!(cleared.fields()[0], "5");
    assert_eq!(cleared.error(), None);
    assert!(cleared.confirm().is_ok());
    // 非法字符不改变字段。
    let before = cleared.fields()[0].clone();
    assert!(!cleared.input_char('x'));
    assert_eq!(cleared.fields()[0], before);
}

#[test]
fn backspace_deletes_last_char_and_clears_error() {
    let mut d = ParamDialog::new(IndicatorId(1), IndicatorKey::ma(20));
    assert!(d.backspace());
    assert_eq!(d.fields()[0], "2");
    assert!(d.backspace());
    assert_eq!(d.fields()[0], "");
    assert!(!d.backspace());
    assert_eq!(d.error(), None);

    // 失败确认会设置 error；backspace 即使字段为空也清 error 并报告变化。
    assert!(d.confirm().is_err());
    assert!(d.error().is_some());
    assert!(d.backspace());
    assert_eq!(d.error(), None);
    assert_eq!(d.fields()[0], "");
    assert!(!d.backspace());

    // 编辑某字段不碰其他字段。
    let mut macd = dialog(IndicatorKind::Macd);
    assert!(macd.activate_field(1));
    assert!(macd.backspace());
    assert_eq!(field_texts(&macd), ["12", "2", "9"]);
    assert!(macd.backspace());
    assert_eq!(field_texts(&macd), ["12", "", "9"]);
    assert!(!macd.backspace());
    assert_eq!(field_texts(&macd), ["12", "", "9"]);
}

#[test]
fn confirm_parses_validates_errors_and_success_clears_error() {
    let mut d = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9));
    assert_eq!(d.confirm(), Ok(IndicatorKey::macd(12, 26, 9)));
    assert_eq!(d.error(), None);

    // 解析失败：空字段与孤立小数点。
    let mut empty_field = dialog(IndicatorKind::Ma);
    set_field(&mut empty_field, 0, "");
    assert!(empty_field.confirm().is_err());
    assert!(
        empty_field
            .error()
            .is_some_and(|message| !message.is_empty())
    );
    assert_eq!(field_texts(&empty_field), [""]);

    let mut dot = dialog(IndicatorKind::Ma);
    set_field(&mut dot, 0, ".");
    assert!(dot.confirm().is_err());
    assert!(dot.error().is_some());
    assert_eq!(dot.fields()[0], ".");

    // 范围校验：MA 的 0 越界；错误留在弹窗上，字段不变。
    let mut out_of_range = dialog(IndicatorKind::Ma);
    set_field(&mut out_of_range, 0, "0");
    assert!(out_of_range.confirm().is_err());
    let message = out_of_range.error().expect("error set").to_owned();
    assert!(!message.is_empty());
    assert_eq!(field_texts(&out_of_range), ["0"]);
    assert_eq!(out_of_range.active_field(), Some(0));

    // 修正后确认成功并清掉 error。
    set_field(&mut out_of_range, 0, "30");
    assert!(out_of_range.error().is_none());
    assert_eq!(out_of_range.confirm(), Ok(IndicatorKey::ma(30)));
    assert_eq!(out_of_range.error(), None);

    // 非整数校验：MA 的 2.5。
    let mut fractional = dialog(IndicatorKind::Ma);
    set_field(&mut fractional, 0, "2.5");
    assert!(fractional.confirm().is_err());
    assert!(fractional.error().is_some());
    // BOLL 的 k 允许小数，但 period 不允许。
    let mut boll_k = ParamDialog::new(IndicatorId(1), IndicatorKey::boll(20, 2.0));
    set_field(&mut boll_k, 1, "2.5");
    assert_eq!(boll_k.confirm(), Ok(IndicatorKey::boll(20, 2.5)));
    let mut boll_period = ParamDialog::new(IndicatorId(1), IndicatorKey::boll(20, 2.0));
    set_field(&mut boll_period, 0, "2.5");
    assert!(boll_period.confirm().is_err());

    // MACD 关系错误。
    let mut relation = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(30, 20, 9));
    assert!(relation.confirm().is_err());
    assert!(relation.error().is_some());
    // 单改快线到 10 后 fast<slow，确认成功。
    set_field(&mut relation, 0, "10");
    assert_eq!(relation.confirm(), Ok(IndicatorKey::macd(10, 20, 9)));

    // 每个参数的整数/范围错误都会由 confirm 冒泡为 Err。
    let mut boll_k_too_big = ParamDialog::new(IndicatorId(1), IndicatorKey::boll(20, 99.0));
    assert!(boll_k_too_big.confirm().is_err());
    assert!(boll_k_too_big.error().is_some());
    let mut kdj_zero = dialog(IndicatorKind::Kdj);
    set_field(&mut kdj_zero, 2, "0");
    assert!(kdj_zero.confirm().is_err());
    assert!(kdj_zero.error().is_some());
    let mut rsi_bad = dialog(IndicatorKind::Rsi);
    set_field(&mut rsi_bad, 0, "12.5");
    assert!(rsi_bad.confirm().is_err());

    // 失败后再次失败的 error 保持 Non-empty；成功才清除。
    let mut repeat = dialog(IndicatorKind::Ma);
    set_field(&mut repeat, 0, "0");
    assert!(repeat.confirm().is_err());
    assert!(repeat.error().is_some());
    assert!(repeat.confirm().is_err());
    assert!(repeat.error().is_some());
    set_field(&mut repeat, 0, "5");
    assert_eq!(repeat.confirm(), Ok(IndicatorKey::ma(5)));
    assert_eq!(repeat.error(), None);
}

#[test]
fn enter_submits_valid_and_stays_changed_on_invalid() {
    let mut d = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9));
    set_field(&mut d, 0, "10");
    // Enter 分支优先于 key_char：不会把 '9' 插入字段。
    assert_eq!(
        d.key_input(Key::Enter, Some('9')),
        DialogKeyOutcome::Submitted(IndicatorKey::macd(10, 26, 9))
    );
    assert_eq!(field_texts(&d), ["10", "26", "9"]);
    assert_eq!(d.error(), None);

    // 未修改直接确认也是 Submitted。
    let mut untouched = dialog(IndicatorKind::Kdj);
    assert_eq!(
        untouched.key_input(Key::Enter, None),
        DialogKeyOutcome::Submitted(IndicatorKey::kdj(9, 3, 3))
    );

    // 非法输入：返回 Changed，保留字段并设置 error。
    let mut invalid = dialog(IndicatorKind::Ma);
    set_field(&mut invalid, 0, "0");
    assert_eq!(
        invalid.key_input(Key::Enter, None),
        DialogKeyOutcome::Changed
    );
    assert!(invalid.error().is_some());
    assert_eq!(field_texts(&invalid), ["0"]);
    assert_eq!(invalid.active_field(), Some(0));

    // 解析错误也在 Enter 路径上变成 Changed + error。
    let mut parse_error = dialog(IndicatorKind::Ma);
    set_field(&mut parse_error, 0, ".");
    assert_eq!(
        parse_error.key_input(Key::Enter, None),
        DialogKeyOutcome::Changed
    );
    assert!(parse_error.error().is_some());

    // 修正后 Enter 成功提交。
    set_field(&mut invalid, 0, "15");
    assert_eq!(
        invalid.key_input(Key::Enter, None),
        DialogKeyOutcome::Submitted(IndicatorKey::ma(15))
    );
    assert_eq!(invalid.error(), None);

    let mut relation = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(26, 26, 9));
    assert_eq!(
        relation.key_input(Key::Enter, None),
        DialogKeyOutcome::Changed
    );
    assert!(relation.error().is_some());
    assert_eq!(field_texts(&relation), ["26", "26", "9"]);
}

#[test]
fn escape_cancels_without_mutating_fields_or_original() {
    let mut d = ParamDialog::new(IndicatorId(3), IndicatorKey::macd(12, 26, 9));
    set_field(&mut d, 1, "30");
    let before_fields = d.fields().to_vec();
    assert_eq!(
        d.key_input(Key::Escape, Some('7')),
        DialogKeyOutcome::Cancelled
    );
    assert_eq!(d.fields(), before_fields.as_slice());
    assert_eq!(d.original_key(), &IndicatorKey::macd(12, 26, 9));
    assert_eq!(d.active_field(), Some(1));
    assert_eq!(d.error(), None);

    // 已有错误时 Escape 同样 Cancelled，且不改字段。
    let mut with_error = dialog(IndicatorKind::Ma);
    set_field(&mut with_error, 0, "0");
    assert!(with_error.confirm().is_err());
    assert_eq!(
        with_error.key_input(Key::Escape, None),
        DialogKeyOutcome::Cancelled
    );
    assert_eq!(field_texts(&with_error), ["0"]);
    assert!(with_error.error().is_some());
}

#[test]
fn tab_cycles_focus_and_ignores_when_no_change_possible() {
    let mut d = dialog(IndicatorKind::Macd);
    assert_eq!(d.active_field(), Some(0));
    assert_eq!(d.key_input(Key::Tab, None), DialogKeyOutcome::Changed);
    assert_eq!(d.active_field(), Some(1));
    assert_eq!(d.key_input(Key::Tab, Some('5')), DialogKeyOutcome::Changed);
    assert_eq!(d.active_field(), Some(2));
    assert_eq!(field_texts(&d), ["12", "26", "9"], "Tab must not type");
    assert_eq!(d.key_input(Key::Tab, None), DialogKeyOutcome::Changed);
    assert_eq!(d.active_field(), Some(0));

    assert!(d.activate_field(1));
    assert_eq!(d.key_input(Key::Tab, None), DialogKeyOutcome::Changed);
    assert_eq!(d.active_field(), Some(2));

    // 单字段：焦点仍是 0，无变化 → Ignored。
    let mut single = dialog(IndicatorKind::Ma);
    assert_eq!(single.key_input(Key::Tab, None), DialogKeyOutcome::Ignored);
    assert_eq!(single.active_field(), Some(0));

    // 无字段：IGNORED、active 仍 None。
    let mut vol = dialog(IndicatorKind::Vol);
    assert_eq!(vol.key_input(Key::Tab, None), DialogKeyOutcome::Ignored);
    assert_eq!(vol.active_field(), None);
}

#[test]
fn key_input_routes_chars_backspace_delete_and_ignores_other_keys() {
    let mut d = ParamDialog::new(IndicatorId(1), IndicatorKey::ma(20));
    assert_eq!(
        d.key_input(Key::Other, Some('5')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(d.fields()[0], "205");
    assert_eq!(d.key_input(Key::Backspace, None), DialogKeyOutcome::Changed);
    assert_eq!(d.fields()[0], "20");
    assert_eq!(d.key_input(Key::Delete, None), DialogKeyOutcome::Changed);
    assert_eq!(d.fields()[0], "2");
    assert_eq!(d.key_input(Key::Backspace, None), DialogKeyOutcome::Changed);
    assert_eq!(d.fields()[0], "");
    assert_eq!(d.key_input(Key::Backspace, None), DialogKeyOutcome::Ignored);
    assert_eq!(d.key_input(Key::Delete, None), DialogKeyOutcome::Ignored);

    // 非法字符与非字符按键都不改变状态。
    assert_eq!(
        d.key_input(Key::Other, Some('x')),
        DialogKeyOutcome::Ignored
    );
    assert_eq!(
        d.key_input(Key::Other, Some('-')),
        DialogKeyOutcome::Ignored
    );
    assert_eq!(d.key_input(Key::Other, None), DialogKeyOutcome::Ignored);
    assert_eq!(d.key_input(Key::ArrowLeft, None), DialogKeyOutcome::Ignored);
    assert_eq!(d.key_input(Key::Home, None), DialogKeyOutcome::Ignored);
    assert_eq!(d.fields()[0], "");

    // 通过 key_input 输入数字与小数点（Key::Other + key_char）。
    assert_eq!(
        d.key_input(Key::Other, Some('1')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(
        d.key_input(Key::Other, Some('.')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(
        d.key_input(Key::Other, Some('5')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(d.fields()[0], "1.5");
    // MA 周期不接受小数：小数点虽可输入，但 Enter 确认走校验失败分支。
    assert_eq!(d.key_input(Key::Enter, None), DialogKeyOutcome::Changed);
    assert!(d.error().is_some());

    // 非活动字段不被键盘字符编辑；Tab 后可编辑。
    let mut macd = dialog(IndicatorKind::Macd);
    assert_eq!(
        macd.key_input(Key::Other, Some('9')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(field_texts(&macd), ["129", "26", "9"]);
    assert_eq!(macd.key_input(Key::Tab, None), DialogKeyOutcome::Changed);
    assert_eq!(
        macd.key_input(Key::Other, Some('7')),
        DialogKeyOutcome::Changed
    );
    assert_eq!(field_texts(&macd), ["129", "267", "9"]);

    // 无焦点（VOL）时字符键被忽略。
    let mut vol = dialog(IndicatorKind::Vol);
    assert_eq!(
        vol.key_input(Key::Other, Some('1')),
        DialogKeyOutcome::Ignored
    );
    assert_eq!(
        vol.key_input(Key::Backspace, None),
        DialogKeyOutcome::Ignored
    );
}
