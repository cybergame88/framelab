//! Mọi plugin trong kho phải chạy được, ở cả ba ngôn ngữ.

use framelab_core::load;
use serde_json::Value;
use std::path::Path;

#[test]
fn every_plugin_loads_in_every_language() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
    let index: Value = serde_json::from_str(&std::fs::read_to_string(root.join("index.json")).unwrap()).unwrap();
    let plugins = index["plugins"].as_array().unwrap();
    assert!(!plugins.is_empty());
    for p in plugins {
        let id = p["id"].as_str().unwrap();
        let text = std::fs::read_to_string(root.join(id).join("device.json")).unwrap();
        for lang in ["vi", "en", "zh"] {
            let mut text = text.clone();
            for (from, to) in p["texts"].as_object().into_iter().flatten() {
                if let Some(to) = to.get(lang) {
                    text = text.replace(&Value::from(from.as_str()).to_string(), &to.to_string());
                }
            }
            if let Err(e) = load(&text) {
                panic!("{id} ({lang}): {}", e.join("\n"));
            }
        }
    }
}
