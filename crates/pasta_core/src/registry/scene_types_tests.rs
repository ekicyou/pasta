use super::*;

#[test]
fn from_f64_integer_valued_becomes_integer() {
    assert_eq!(SceneAttrValue::from_f64(1.0), SceneAttrValue::Integer(1));
    assert_eq!(SceneAttrValue::from_f64(-3.0), SceneAttrValue::Integer(-3));
    assert_eq!(SceneAttrValue::from_f64(0.0), SceneAttrValue::Integer(0));
}

#[test]
fn from_f64_keeps_fraction_and_out_of_range() {
    assert_eq!(SceneAttrValue::from_f64(1.5), SceneAttrValue::Float(1.5));
    assert_eq!(SceneAttrValue::from_f64(1e20), SceneAttrValue::Float(1e20));
    assert!(matches!(SceneAttrValue::from_f64(f64::NAN), SceneAttrValue::Float(f) if f.is_nan()));
    assert_eq!(
        SceneAttrValue::from_f64(f64::INFINITY),
        SceneAttrValue::Float(f64::INFINITY)
    );
}

#[test]
fn display_number_notation() {
    assert_eq!(SceneAttrValue::Integer(500).to_string(), "500");
    assert_eq!(SceneAttrValue::Integer(-2).to_string(), "-2");
    assert_eq!(
        SceneAttrValue::Integer(12345678901234).to_string(),
        "12345678901234"
    );
    assert_eq!(
        SceneAttrValue::Integer(123456789012345).to_string(),
        "1.2345678901234e+14"
    );
    assert_eq!(SceneAttrValue::Float(1.5).to_string(), "1.5");
    assert_eq!(SceneAttrValue::Float(0.25).to_string(), "0.25");
    assert_eq!(SceneAttrValue::Float(0.5).to_string(), "0.5");
    assert_eq!(SceneAttrValue::Float(-1.5).to_string(), "-1.5");
    // 以下は LuaJIT の tostring（%.14g）と同じ表記
    assert_eq!(SceneAttrValue::Float(1e20).to_string(), "1e+20");
    assert_eq!(
        SceneAttrValue::Float(0.123456789012345).to_string(),
        "0.12345678901234"
    );
    assert_eq!(SceneAttrValue::Float(1e-5).to_string(), "1e-05");
    assert_eq!(SceneAttrValue::Float(0.0001).to_string(), "0.0001");
    assert_eq!(SceneAttrValue::Float(1e14).to_string(), "1e+14");
    assert_eq!(
        SceneAttrValue::Float(12345678901234.0).to_string(),
        "12345678901234"
    );
    // 14 桁に丸めてから桁を決める
    assert_eq!(
        SceneAttrValue::Float(99999999999999.99).to_string(),
        "1e+14"
    );
    assert_eq!(SceneAttrValue::Float(1.5e300).to_string(), "1.5e+300");
    assert_eq!(SceneAttrValue::Float(-2.5e-7).to_string(), "-2.5e-07");
    assert_eq!(SceneAttrValue::Float(-0.0).to_string(), "-0");
    assert_eq!(SceneAttrValue::Float(f64::INFINITY).to_string(), "inf");
    assert_eq!(SceneAttrValue::Float(f64::NEG_INFINITY).to_string(), "-inf");
    assert_eq!(SceneAttrValue::Float(f64::NAN).to_string(), "nan");
    assert_eq!(SceneAttrValue::String("夏".into()).to_string(), "夏");
    assert_eq!(SceneAttrValue::String(String::new()).to_string(), "");
}

#[test]
fn cmp_op_round_trips_normal_form() {
    let all = [
        CmpOp::Ge,
        CmpOp::Le,
        CmpOp::Gt,
        CmpOp::Lt,
        CmpOp::Eq,
        CmpOp::Ne,
    ];
    let forms: Vec<&str> = all.iter().map(|op| op.as_str()).collect();
    assert_eq!(forms, [">=", "<=", ">", "<", "=", "!="]);
    for op in all {
        assert_eq!(CmpOp::from_normalized(op.as_str()), Some(op));
    }
    assert_eq!(CmpOp::from_normalized("≧"), None);
    assert_eq!(CmpOp::from_normalized("=="), None);
    assert_eq!(CmpOp::from_normalized(""), None);
}

fn decl(key: &str, value: SceneAttrValue) -> SceneAttr {
    SceneAttr::Decl {
        key: key.into(),
        value,
    }
}

#[test]
fn priority_value_accepts_integer_only() {
    assert_eq!(priority_value(&SceneAttrValue::Integer(3)), Some(3));
    assert_eq!(priority_value(&SceneAttrValue::Integer(-2)), Some(-2));
    assert_eq!(priority_value(&SceneAttrValue::Float(1.5)), None);
    assert_eq!(priority_value(&SceneAttrValue::String("高い".into())), None);
    assert_eq!(priority_value(&SceneAttrValue::String("1".into())), None);
}

#[test]
fn scene_priority_default_negative_alias_last_wins() {
    assert_eq!(scene_priority(&[]), 0);
    assert_eq!(
        scene_priority(&[decl("季節", SceneAttrValue::Integer(9))]),
        0
    );
    assert_eq!(
        scene_priority(&[decl("優先", SceneAttrValue::Integer(-1))]),
        -1
    );
    assert_eq!(
        scene_priority(&[decl("priority", SceneAttrValue::Integer(5))]),
        5
    );
    // 別名をまたいでも書いた順の後勝ち
    assert_eq!(
        scene_priority(&[
            decl("優先", SceneAttrValue::Integer(1)),
            decl("priority", SceneAttrValue::Integer(2)),
        ]),
        2
    );
    assert_eq!(
        scene_priority(&[
            decl("priority", SceneAttrValue::Integer(2)),
            decl("優先", SceneAttrValue::Integer(1)),
        ]),
        1
    );
    // `＄優先` は条件で、宣言の優先ではない
    assert_eq!(
        scene_priority(&[SceneAttr::Cond {
            key: "＄優先".into(),
            op: CmpOp::Eq,
            value: SceneAttrValue::Integer(7),
        }]),
        0
    );
}

#[test]
fn scene_priority_invalid_value_is_zero() {
    assert_eq!(
        scene_priority(&[decl("優先", SceneAttrValue::Float(1.5))]),
        0
    );
    assert_eq!(
        scene_priority(&[decl("優先", SceneAttrValue::String("高い".into()))]),
        0
    );
    // 後勝ちの最後が不正なら、前の正しい値ではなく 0
    assert_eq!(
        scene_priority(&[
            decl("優先", SceneAttrValue::Integer(3)),
            decl("priority", SceneAttrValue::String("x".into())),
        ]),
        0
    );
}

#[test]
fn weight_value_accepts_positive_integer_only() {
    assert_eq!(weight_value(&SceneAttrValue::Integer(1)), Some(1));
    assert_eq!(weight_value(&SceneAttrValue::Integer(5)), Some(5));
    assert_eq!(weight_value(&SceneAttrValue::Integer(0)), None);
    assert_eq!(weight_value(&SceneAttrValue::Integer(-3)), None);
    assert_eq!(weight_value(&SceneAttrValue::Float(1.5)), None);
    assert_eq!(weight_value(&SceneAttrValue::String("多め".into())), None);
    // 「」で囲んだ全角の数字は文字列のまま（囲まない全角の数字は倉で Integer になる）
    assert_eq!(weight_value(&SceneAttrValue::String("５".into())), None);
    // 整数の値になる小数は倉で Integer になる
    assert_eq!(weight_value(&SceneAttrValue::from_f64(5.0)), Some(5));
}

#[test]
fn scene_weight_default_alias_last_wins_invalid() {
    assert_eq!(scene_weight(&[]), 1);
    assert_eq!(scene_weight(&[decl("優先", SceneAttrValue::Integer(9))]), 1);
    assert_eq!(scene_weight(&[decl("重み", SceneAttrValue::Integer(5))]), 5);
    assert_eq!(
        scene_weight(&[decl("weight", SceneAttrValue::Integer(3))]),
        3
    );
    assert_eq!(
        scene_weight(&[
            decl("重み", SceneAttrValue::Integer(2)),
            decl("weight", SceneAttrValue::Integer(7)),
        ]),
        7
    );
    assert_eq!(
        scene_weight(&[
            decl("weight", SceneAttrValue::Integer(7)),
            decl("重み", SceneAttrValue::Integer(2)),
        ]),
        2
    );
    assert_eq!(
        scene_weight(&[decl("重み", SceneAttrValue::from_f64(5.0))]),
        5
    );
    // 不正な値は 1。後勝ちの最後が不正なら前の正しい値ではなく 1
    for bad in [
        SceneAttrValue::Integer(0),
        SceneAttrValue::Integer(-1),
        SceneAttrValue::Float(1.5),
        SceneAttrValue::String("５".into()),
    ] {
        assert_eq!(scene_weight(&[decl("重み", bad)]), 1);
    }
    assert_eq!(
        scene_weight(&[
            decl("重み", SceneAttrValue::Integer(4)),
            decl("weight", SceneAttrValue::Integer(0)),
        ]),
        1
    );
    assert_eq!(
        scene_weight(&[SceneAttr::Cond {
            key: "＄重み".into(),
            op: CmpOp::Eq,
            value: SceneAttrValue::Integer(7),
        }]),
        1
    );
}

#[test]
fn scene_weight_max_integer_saturates() {
    let w = scene_weight(&[decl("重み", SceneAttrValue::Integer(i64::MAX))]);
    #[cfg(target_pointer_width = "32")]
    assert_eq!(w, u32::MAX as usize);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(w, i64::MAX as usize);
}

#[test]
fn scene_order_default_alias_last_wins_invalid() {
    assert_eq!(scene_order(&[]), None);
    assert_eq!(
        scene_order(&[decl("優先", SceneAttrValue::Integer(9))]),
        None
    );
    assert_eq!(
        scene_order(&[decl("順番", SceneAttrValue::Integer(10))]),
        Some(10)
    );
    assert_eq!(
        scene_order(&[decl("index", SceneAttrValue::Integer(0))]),
        Some(0)
    );
    assert_eq!(
        scene_order(&[decl("順番", SceneAttrValue::Integer(-2))]),
        Some(-2)
    );
    assert_eq!(
        scene_order(&[decl("順番", SceneAttrValue::from_f64(5.0))]),
        Some(5)
    );
    assert_eq!(
        scene_order(&[
            decl("順番", SceneAttrValue::Integer(1)),
            decl("index", SceneAttrValue::Integer(2)),
        ]),
        Some(2)
    );
    assert_eq!(
        scene_order(&[
            decl("index", SceneAttrValue::Integer(2)),
            decl("順番", SceneAttrValue::Integer(1)),
        ]),
        Some(1)
    );
    for bad in [
        SceneAttrValue::Float(1.5),
        SceneAttrValue::String("最初".into()),
        SceneAttrValue::String("５".into()),
    ] {
        assert_eq!(scene_order(&[decl("順番", bad)]), None);
    }
    assert_eq!(
        scene_order(&[
            decl("順番", SceneAttrValue::Integer(3)),
            decl("index", SceneAttrValue::String("x".into())),
        ]),
        None
    );
}

#[test]
fn has_conditions_detects_cond_or_flag() {
    assert!(!has_conditions(&[]));
    assert!(!has_conditions(&[
        decl("季節", SceneAttrValue::String("夏".into())),
        decl("優先", SceneAttrValue::Integer(1)),
    ]));
    assert!(has_conditions(&[SceneAttr::Flag {
        key: "＄＊初回".into()
    }]));
    assert!(has_conditions(&[
        decl("季節", SceneAttrValue::String("夏".into())),
        SceneAttr::Cond {
            key: "＄経験値".into(),
            op: CmpOp::Ge,
            value: SceneAttrValue::Integer(10),
        },
    ]));
}

#[test]
fn scene_attr_key() {
    let v = SceneAttrValue::Integer(1);
    assert_eq!(
        SceneAttr::Decl {
            key: "季節".into(),
            value: v.clone()
        }
        .key(),
        "季節"
    );
    assert_eq!(
        SceneAttr::Cond {
            key: "＄経験値".into(),
            op: CmpOp::Ge,
            value: v
        }
        .key(),
        "＄経験値"
    );
    assert_eq!(
        SceneAttr::Flag {
            key: "＄＊初回".into()
        }
        .key(),
        "＄＊初回"
    );
}

#[test]
fn scene_play_mode_reads_last_declaration_with_alias() {
    assert_eq!(scene_play_mode(&[]), None);
    assert_eq!(
        scene_play_mode(&[decl("再生モード", SceneAttrValue::String("演劇".into()))]),
        Some("演劇")
    );
    assert_eq!(
        scene_play_mode(&[
            decl("再生モード", SceneAttrValue::String("演劇".into())),
            decl("play_mode", SceneAttrValue::String("設定".into())),
        ]),
        Some("設定")
    );
    assert_eq!(
        scene_play_mode(&[
            decl("play_mode", SceneAttrValue::String("設定".into())),
            decl("再生モード", SceneAttrValue::String("トーク".into())),
        ]),
        Some("トーク")
    );
    assert_eq!(
        scene_play_mode(&[decl("再生モード", SceneAttrValue::String("劇".into()))]),
        None
    );
    assert_eq!(
        scene_play_mode(&[decl("再生モード", SceneAttrValue::Integer(1))]),
        None
    );
    assert_eq!(PLAY_MODE_VALUES, ["トーク", "演劇", "設定"]);
}
