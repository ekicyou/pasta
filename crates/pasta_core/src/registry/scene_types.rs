//! Public type definitions for scene management.
//!
//! SceneId, SceneScope, SceneInfo are used across multiple crates
//! and separated from the SceneTable implementation for clarity.

/// Unique identifier for a scene (Vec index).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SceneId(pub usize);

/// Scene scope type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneScope {
    /// Global scene (accessible from any scope).
    Global,
    /// Local scene (accessible only within parent scene).
    Local,
}

/// Information about a single scene.
#[derive(Debug, Clone)]
pub struct SceneInfo {
    /// Unique identifier for this scene.
    pub id: SceneId,
    /// Scene name.
    pub name: String,
    /// Scene scope.
    pub scope: SceneScope,
    /// 書いた順の属性（宣言・条件・フラグ）
    pub attributes: Vec<SceneAttr>,
    /// Scene function name in `global::local` form (from `SceneEntry::fn_name`).
    pub fn_name: String,
    /// Parent scene name (for local scenes).
    pub parent: Option<String>,
}

/// 属性の値。数は Lua と同じ見え方にそろえる（整数の値になる小数は整数）。
#[derive(Debug, Clone, PartialEq)]
pub enum SceneAttrValue {
    Integer(i64),
    Float(f64),
    /// 引用の有無は区別しない。空の引用は空文字列
    String(String),
}

impl SceneAttrValue {
    /// 整数値で i64 に収まる小数は Integer、それ以外は Float
    pub fn from_f64(f: f64) -> Self {
        // i64::MIN as f64 は -2^63 ちょうど、i64::MAX as f64 は 2^63 に丸まるので上は未満
        if f.fract() == 0.0 && f >= i64::MIN as f64 && f < i64::MAX as f64 {
            SceneAttrValue::Integer(f as i64)
        } else {
            SceneAttrValue::Float(f)
        }
    }
}

/// Integer は数の表記、Float は LuaJIT の tostring と同じ表記、String はそのまま
impl std::fmt::Display for SceneAttrValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            // Lua の数は倍精度なので、15 桁以上の整数も tostring と同じ見え方にする
            SceneAttrValue::Integer(v) => f.write_str(&lua_number(*v as f64)),
            SceneAttrValue::Float(v) => f.write_str(&lua_number(*v)),
            SceneAttrValue::String(v) => f.write_str(v),
        }
    }
}

/// C の `%.14g`（LuaJIT の tostring）。14 桁に丸めてから指数で固定表記か指数表記かを決める
fn lua_number(v: f64) -> String {
    // DSL からは出ない（大きすぎる数は読み込みエラー）が、Lua と同じ見え方にしておく
    if !v.is_finite() {
        let sign = if v.is_sign_negative() { "-" } else { "" };
        return format!("{sign}{}", if v.is_nan() { "nan" } else { "inf" });
    }
    let trim = |s: &str| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    let sci = format!("{:.13e}", v);
    let (mantissa, exp) = sci.split_once('e').expect("LowerExp always has 'e'");
    let exp: i32 = exp.parse().expect("LowerExp exponent is an integer");
    if (-4..14).contains(&exp) {
        trim(&format!("{:.*}", (13 - exp) as usize, v))
    } else {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa), exp.abs())
    }
}

/// 条件の比較演算子（pasta_dsl の CmpOp と正規形の文字列で行き来する）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Ge,
    Le,
    Gt,
    Lt,
    Eq,
    Ne,
}

impl CmpOp {
    /// 正規形（`>=`・`<=`・`>`・`<`・`=`・`!=`）
    pub fn as_str(self) -> &'static str {
        match self {
            CmpOp::Ge => ">=",
            CmpOp::Le => "<=",
            CmpOp::Gt => ">",
            CmpOp::Lt => "<",
            CmpOp::Eq => "=",
            CmpOp::Ne => "!=",
        }
    }

    /// 正規形の文字列から。それ以外は None
    pub fn from_normalized(s: &str) -> Option<Self> {
        match s {
            ">=" => Some(CmpOp::Ge),
            "<=" => Some(CmpOp::Le),
            ">" => Some(CmpOp::Gt),
            "<" => Some(CmpOp::Lt),
            "=" => Some(CmpOp::Eq),
            "!=" => Some(CmpOp::Ne),
            _ => None,
        }
    }
}

/// シーンの属性の項目
#[derive(Debug, Clone, PartialEq)]
pub enum SceneAttr {
    /// `＆名前：値`
    Decl { key: String, value: SceneAttrValue },
    /// `＆＄変数 演算子 値`
    Cond {
        key: String,
        op: CmpOp,
        value: SceneAttrValue,
    },
    /// `＆＄変数`
    Flag { key: String },
}

impl SceneAttr {
    pub fn key(&self) -> &str {
        match self {
            SceneAttr::Decl { key, .. } | SceneAttr::Cond { key, .. } | SceneAttr::Flag { key } => {
                key
            }
        }
    }
}

/// `＆優先` の名前（日本語・英語の別名）
pub const PRIORITY_KEYS: [&str; 2] = ["優先", "priority"];

/// 優先として受け付ける値。Integer はそのまま。Float・String は None（整数の値になる小数は倉で Integer になっている）
pub fn priority_value(value: &SceneAttrValue) -> Option<i64> {
    match value {
        SceneAttrValue::Integer(v) => Some(*v),
        _ => None,
    }
}

/// シーンの優先。宣言のうち PRIORITY_KEYS の最後のもの（書いた順の後勝ち）。無ければ 0。
/// 不正な値（倉の外から入ったもの）は 0 とみなす。
pub fn scene_priority(attrs: &[SceneAttr]) -> i64 {
    last_decl(attrs, &PRIORITY_KEYS)
        // shortcut: Lua から入れた不正な優先は黙って 0、要望が出たら辞書確定で警告する
        .map_or(0, |value| priority_value(value).unwrap_or(0))
}

/// 宣言のうち、名前が keys に入る最後のもの（書いた順の後勝ち）の値
fn last_decl<'a>(attrs: &'a [SceneAttr], keys: &[&str]) -> Option<&'a SceneAttrValue> {
    attrs.iter().rev().find_map(|attr| match attr {
        SceneAttr::Decl { key, value } if keys.contains(&key.as_str()) => Some(value),
        _ => None,
    })
}

/// `＆重み` の名前（日本語・英語の別名）
pub const WEIGHT_KEYS: [&str; 2] = ["重み", "weight"];

/// `＆順番` の名前（日本語・英語の別名）
pub const ORDER_KEYS: [&str; 2] = ["順番", "index"];

/// 重みとして受け付ける値。1 以上の Integer だけ
pub fn weight_value(value: &SceneAttrValue) -> Option<i64> {
    priority_value(value).filter(|v| *v >= 1)
}

/// シーンの重み。宣言のうち WEIGHT_KEYS の最後のもの。無い・不正なら 1。
/// i64 から usize へは飽和で写す（x86 は 32 ビット）
pub fn scene_weight(attrs: &[SceneAttr]) -> usize {
    last_decl(attrs, &WEIGHT_KEYS)
        .and_then(weight_value)
        // shortcut: Lua から入れた不正な重みは黙って 1、要望が出たら辞書確定で警告する
        .map_or(1, |v| usize::try_from(v).unwrap_or(usize::MAX))
}

/// シーンの順番。宣言のうち ORDER_KEYS の最後のもの。値の判定は priority_value と同じ。
/// 無い・不正なら None
pub fn scene_order(attrs: &[SceneAttr]) -> Option<i64> {
    // shortcut: Lua から入れた不正な順番は黙って無し、要望が出たら辞書確定で警告する
    last_decl(attrs, &ORDER_KEYS).and_then(priority_value)
}

/// `＆再生モード` の名前（日本語・英語の別名）
pub const PLAY_MODE_KEYS: [&str; 2] = ["再生モード", "play_mode"];

/// `＆再生モード` が受け付ける値
pub const PLAY_MODE_VALUES: [&str; 3] = ["トーク", "演劇", "設定"];

/// シーンの再生モード。宣言のうち PLAY_MODE_KEYS の最後のもの（書いた順の後勝ち）。無い・3 つ以外なら None
pub fn scene_play_mode(attrs: &[SceneAttr]) -> Option<&str> {
    match last_decl(attrs, &PLAY_MODE_KEYS)? {
        SceneAttrValue::String(s) => PLAY_MODE_VALUES.into_iter().find(|v| *v == s),
        _ => None,
    }
}

/// 条件かフラグを 1 つでも持つか
pub fn has_conditions(attrs: &[SceneAttr]) -> bool {
    attrs
        .iter()
        .any(|attr| matches!(attr, SceneAttr::Cond { .. } | SceneAttr::Flag { .. }))
}

/// 条件のキーを頭の変数と段の並びに割る（`＄一覧＾1＾表題` → `＄一覧`・`["1", "表題"]`）。`＄` で始まる段はキーの変数
pub fn split_cond_key(key: &str) -> (&str, Vec<&str>) {
    let mut parts = key.split('＾');
    let head = parts.next().unwrap_or_default();
    (head, parts.collect())
}

#[cfg(test)]
#[path = "scene_types_tests.rs"]
mod tests;
