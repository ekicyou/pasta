//! Action-related AST types: actions, expressions, operators, and their components.

use super::*;

// ============================================================================
// Action - Individual Actions
// ============================================================================

/// Individual action within an action line.
///
/// Corresponds to the `action` rule alternatives in grammar.pest.
/// Each action carries a Span for precise source location mapping.
#[derive(Debug, Clone)]
pub enum Action {
    /// Plain text (talk)
    Talk { text: String, span: Span },
    /// Word reference (@word)
    WordRef { name: String, span: Span },
    /// Variable reference ($var or $*var)
    VarRef {
        name: String,
        scope: VarScope,
        fields: Vec<FieldKey>,
        span: Span,
    },
    /// Function call (@func() or @*func())
    FnCall {
        name: String,
        args: Args,
        scope: FnScope,
        fields: Vec<FieldKey>,
        span: Span,
    },
    /// Sakura script (\\command[args])
    SakuraScript { script: String, span: Span },
    /// Escape sequence (@@, $$, \\\\)
    Escape { sequence: String, span: Span },
    /// 台詞の中のリンク（`＠？飛び先「表示」`）。表示を書かなければ `label` は空
    Link {
        target: String,
        label: Vec<Action>,
        span: Span,
    },
    /// Dynamic word reference (@$var, @$*var, @$0)
    DynamicWordRef {
        var_name: String,
        var_scope: VarScope,
        fields: Vec<FieldKey>,
        span: Span,
    },
    /// Dynamic function call (@$var(args))
    DynamicFnCall {
        var_name: String,
        var_scope: VarScope,
        /// 呼ぶ名前を持つ変数の欄の道筋
        var_fields: Vec<FieldKey>,
        args: Args,
        /// 呼び出しの結果の欄の道筋
        fields: Vec<FieldKey>,
        span: Span,
    },
}

// ============================================================================
// CodeBlock
// ============================================================================

/// Code block with optional language identifier.
///
/// Corresponds to the `code_block` rule: ` ```language ... ``` `
#[derive(Debug, Clone)]
pub struct CodeBlock {
    /// Language identifier (e.g., "rune", "rust")
    pub language: Option<String>,
    /// Code content
    pub content: String,
    /// Source location
    pub span: Span,
}

// ============================================================================
// VarSet - Variable Assignment
// ============================================================================

/// Variable assignment or expression statement.
///
/// Corresponds to the `var_set` rule: `$var = expr`, `$*var = expr`, or `$= expr`
#[derive(Debug, Clone)]
pub struct VarSet {
    /// Variable name. `None` for expression statements (`var_set_none`).
    pub name: Option<String>,
    /// Variable scope
    pub scope: VarScope,
    /// Value (expression or word reference)
    pub value: SetValue,
    /// Source location
    pub span: Span,
}

// ============================================================================
// CallScene - Scene Call
// ============================================================================

/// コールターゲット: 静的（リテラルシーン名）または動的（式評価結果）
#[derive(Debug, Clone, PartialEq)]
pub enum CallTarget {
    /// 静的コール: リテラルのシーン名（従来の ＞シーン名）
    Static(String),
    /// 動的コール: 式の評価結果をシーン名として使用（＞expr）
    Dynamic(Expr),
}

/// Scene call.
///
/// Corresponds to the `call_scene` rule: `>scene_name args?`
#[derive(Debug, Clone)]
pub struct CallScene {
    /// Target: static scene name or dynamic expression
    pub target: CallTarget,
    /// Optional arguments
    pub args: Option<Args>,
    /// 完全一致の印（`＞＞`）の有無
    pub exact: bool,
    /// Source location
    pub span: Span,
}

// ============================================================================
// Attr - Attribute
// ============================================================================

/// Attribute item.
///
/// Corresponds to the `attr` rule: `&key：value`
#[derive(Debug, Clone)]
pub struct Attr {
    /// 宣言は名前。条件・フラグは変数（`＄名前`・`＄＊名前`。印は全角に揃える）
    pub key: String,
    /// 項目の中身
    pub body: AttrBody,
    /// Source location
    pub span: Span,
}

impl Attr {
    /// 宣言と条件の値。フラグは None
    pub fn value(&self) -> Option<&AttrValue> {
        match &self.body {
            AttrBody::Decl(v) | AttrBody::Cond { value: v, .. } => Some(v),
            AttrBody::Flag => None,
        }
    }
}

/// 属性の項目の中身。
#[derive(Debug, Clone, PartialEq)]
pub enum AttrBody {
    /// `＆名前：値`
    Decl(AttrValue),
    /// `＆＄変数 演算子 値`
    Cond { op: CmpOp, value: AttrValue },
    /// `＆＄変数`
    Flag,
}

/// 条件の比較演算子。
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
}

/// Attribute value types.
#[derive(Debug, Clone, PartialEq)]
pub enum AttrValue {
    /// Integer literal (no decimal point)
    Integer(i64),
    /// Floating point literal (has decimal point)
    Float(f64),
    /// String literal (quoted)
    String(String),
    /// Attribute string (unquoted)
    AttrString(String),
}

impl std::fmt::Display for AttrValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AttrValue::Integer(v) => write!(f, "{}", v),
            AttrValue::Float(v) => write!(f, "{}", v),
            AttrValue::String(v) => write!(f, "{}", v),
            AttrValue::AttrString(v) => write!(f, "{}", v),
        }
    }
}

// ============================================================================
// KeyWords - Word Definition
// ============================================================================

/// Word definition for random selection.
///
/// Corresponds to the `key_words` rule: `@key1、key2：word1、word2、...`
#[derive(Debug, Clone)]
pub struct KeyWords {
    /// Key name list (at least one element guaranteed)
    pub names: Vec<String>,
    /// List of word values（重み N の値は N 個並ぶ）
    pub words: Vec<String>,
    /// 重みの `＠数` の位置（書いた順。着色だけが読む）
    pub weight_spans: Vec<Span>,
    /// Source location
    pub span: Span,
}

impl KeyWords {
    /// Returns the first (primary) key name.
    pub fn name(&self) -> &str {
        &self.names[0]
    }
}

// ============================================================================
// Args and Arg - Function/Call Arguments
// ============================================================================

/// Argument list.
///
/// Corresponds to the `args` rule: `(arg1, arg2, ...)`
#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    /// List of arguments
    pub items: Vec<Arg>,
    /// Source location
    pub span: Span,
}

impl Args {
    /// Create an empty argument list.
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            span: Span::default(),
        }
    }
}

/// Single argument (positional or keyword).
#[derive(Debug, Clone, PartialEq)]
pub enum Arg {
    /// Positional argument
    Positional(Expr),
    /// Keyword argument (key: value)
    Keyword { key: String, value: Expr },
}

// ============================================================================
// Expr - Expressions
// ============================================================================

/// Expression types.
///
/// Corresponds to the `expr` rule and its alternatives.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Integer literal (no decimal point)
    Integer(i64),
    /// Floating point literal (has decimal point)
    Float(f64),
    /// String literal
    String(String),
    /// Empty string literal ("" or 「」)
    BlankString,
    /// Variable reference
    VarRef {
        name: String,
        scope: VarScope,
        fields: Vec<FieldKey>,
    },
    /// Function call
    FnCall {
        name: String,
        args: Args,
        scope: FnScope,
        fields: Vec<FieldKey>,
    },
    /// Parenthesized expression
    Paren(Box<Expr>),
    /// Binary operation
    Binary {
        op: BinOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// Dynamic function call (@$var(args)) inside an expression
    DynamicFnCall {
        var_name: String,
        var_scope: VarScope,
        /// 呼ぶ名前を持つ変数の欄の道筋
        var_fields: Vec<FieldKey>,
        args: Args,
        /// 呼び出しの結果の欄の道筋
        fields: Vec<FieldKey>,
    },
}

// ============================================================================
// SetValue - VarSet value type
// ============================================================================

/// Value type for variable assignment (VarSet).
///
/// Corresponds to grammar.pest's `set = ( expr | word_ref )`.
/// Distinguishes whether the right-hand side is an expression or a word reference.
#[derive(Debug, Clone, PartialEq)]
pub enum SetValue {
    /// Expression value (numbers, strings, variable references, function calls, binary operations, etc.)
    Expr(Expr),
    /// Word reference (`@word_name` form)
    WordRef { name: String },
    /// Dynamic word reference on the right-hand side (`$y = @$x`)
    DynamicWordRef {
        var_name: String,
        var_scope: VarScope,
        fields: Vec<FieldKey>,
    },
}

// ============================================================================
// FieldKey - Table Field Path
// ============================================================================

/// 表の欄を読むキー（`＾` の後ろ）。参照の `fields` が空なら欄を読まない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldKey {
    /// 名前のキー（`＾表題`）
    Name(String),
    /// 数のキー（半角へそろえた数字）
    Number(String),
    /// 変数のキー（`＾＄番号`・`＾＄＊番号`）
    Var { name: String, scope: VarScope },
}

// ============================================================================
// Scope Enums
// ============================================================================

/// Variable scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarScope {
    /// Local variable ($var)
    Local,
    /// Global variable ($*var)
    Global,
    /// Scene argument reference ($0, $1, ...)
    Args(u8),
    /// Property variable ($%prop)
    Property,
}

/// Function scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FnScope {
    /// Local-first search (@func)
    Local,
    /// Global only (@*func)
    Global,
}

// ============================================================================
// Binary Operators
// ============================================================================

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// Addition (+)
    Add,
    /// Subtraction (-)
    Sub,
    /// Multiplication (*)
    Mul,
    /// Division (/)
    Div,
    /// Modulo (%)
    Mod,
    /// String concatenation (＆ / &)
    Concat,
}
