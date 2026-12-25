//! Tách thành file riêng vì ngôn ngữ là thiết lập chung của cả tiến trình.

use framelab_core::{lang, load};

#[test]
fn errors_follow_the_language() {
    let bad = r#"{"schemaVersion":1,"devices":[{"name":"D","transport":{"type":"tcpServer","listen":"x"},
        "framing":{"type":"raw"},"flow":{"initial":"B","states":{"A":{}}}}]}"#;
    for (l, want) in [
        ("en", "D > flow.initial: there is no state 'B'"),
        ("zh", "D > flow.initial: 没有状态 'B'"),
        ("vi", "D > flow.initial: không có trạng thái 'B'"),
    ] {
        lang::set(l);
        assert_eq!(load(bad).unwrap_err(), [want]);
    }
}
