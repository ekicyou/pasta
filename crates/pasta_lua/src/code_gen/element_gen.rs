//! Element-level code generation: variables, calls, actions, code blocks, words.

use super::LuaCodeGenerator;
use super::expr_gen::{format_args_suffix, global_fn_call};
use crate::error::TranspileError;
use crate::string_literalizer::StringLiteralizer;
use pasta_dsl::parser::{
    Action, ActionLine, CallScene, CodeBlock, ContinueAction, Expr, FieldKey, KeyWords, SetValue,
    Span, VarScope, VarSet,
};
use std::io::Write;

/// Extract the `.pasta` [`Span`] carried by every [`Action`] variant.
fn action_span(action: &Action) -> Span {
    match action {
        Action::Talk { span, .. }
        | Action::WordRef { span, .. }
        | Action::VarRef { span, .. }
        | Action::FnCall { span, .. }
        | Action::SakuraScript { span, .. }
        | Action::Escape { span, .. }
        | Action::Link { span, .. }
        | Action::DynamicWordRef { span, .. }
        | Action::DynamicFnCall { span, .. } => *span,
    }
}

impl<'a, W: Write> LuaCodeGenerator<'a, W> {
    /// Resolve a VarScope to its Lua variable path (e.g., `var.x`, `save.x`, `args[1]`).
    ///
    /// Returns an error for `VarScope::Property`, which must be handled separately
    /// by callers before reaching this function.
    pub(super) fn resolve_var_path(name: &str, scope: &VarScope) -> Result<String, TranspileError> {
        match scope {
            VarScope::Local => Ok(format!("var.{}", name)),
            VarScope::Global => Ok(format!("save.{}", name)),
            VarScope::Args(index) => Ok(format!("args[{}]", u32::from(*index) + 1)),
            VarScope::Property => Err(TranspileError::property_in_expression()),
        }
    }

    /// Runtime arguments of a dynamic reference: the variable's value and its path
    /// as a string literal (e.g. `var.x, "var.x"`). The value is passed as-is (never
    /// `tostring`-ed) so the runtime can tell nil / empty / bad types apart.
    pub(super) fn dynamic_ref_args(
        name: &str,
        scope: &VarScope,
        fields: &[FieldKey],
    ) -> Result<String, TranspileError> {
        let (value, path) = Self::var_value_and_path(name, scope, fields)?;
        Ok(format!(
            "{}, {}",
            value,
            StringLiteralizer::literalize(&path)?
        ))
    }

    /// A variable's value expression and its path for failure messages, the
    /// written field path appended (`PASTA.field(var.x, 1)`, `"var.x＾１"`).
    pub(super) fn var_value_and_path(
        name: &str,
        scope: &VarScope,
        fields: &[FieldKey],
    ) -> Result<(String, String), TranspileError> {
        let path = Self::resolve_var_path(name, scope)?;
        let value = Self::field_expr(path.clone(), fields)?;
        // FAILURE.var only converts a bare `args[n]`, so an argument with fields is described as written.
        let desc = if matches!(scope, VarScope::Args(_)) && !fields.is_empty() {
            dsl_var(name, scope)
        } else {
            path
        };
        Ok((value, format!("{}{}", desc, field_suffix(fields))))
    }

    /// `PASTA.field(base, キー…)`, or `base` itself when there is no field path.
    pub(super) fn field_expr(base: String, fields: &[FieldKey]) -> Result<String, TranspileError> {
        if fields.is_empty() {
            return Ok(base);
        }
        let mut out = format!("PASTA.field({}", base);
        for key in fields {
            out.push_str(", ");
            match key {
                FieldKey::Name(n) => out.push_str(&StringLiteralizer::literalize(n)?),
                // A leading zero is lost in a Lua number, so `＾０１` passes the digits as written.
                FieldKey::Number(n) if n.len() > 1 && n.starts_with('0') => {
                    out.push_str(&StringLiteralizer::literalize(n)?)
                }
                FieldKey::Number(n) => out.push_str(n),
                FieldKey::Var { name, scope } => {
                    out.push_str(&Self::resolve_var_path(name, scope)?)
                }
            }
        }
        out.push(')');
        Ok(out)
    }
}

/// The field path as written in the dictionary (`＾１＾表題＾＄番号`).
pub(super) fn field_suffix(fields: &[FieldKey]) -> String {
    let mut out = String::new();
    for key in fields {
        out.push('＾');
        match key {
            FieldKey::Name(n) => out.push_str(n),
            FieldKey::Number(n) => out.push_str(&fullwidth_digits(n)),
            FieldKey::Var { name, scope } => out.push_str(&dsl_var(name, scope)),
        }
    }
    out
}

/// A variable as written in the dictionary (`＄x`・`＄＊x`・`＄０`).
pub(super) fn dsl_var(name: &str, scope: &VarScope) -> String {
    match scope {
        VarScope::Local => format!("＄{}", name),
        VarScope::Global => format!("＄＊{}", name),
        VarScope::Args(i) => format!("＄{}", fullwidth_digits(&i.to_string())),
        VarScope::Property => format!("＄％{}", name),
    }
}

/// A function call with a field path as written in the dictionary
/// (`＠名前（）＾表題`); `callee` is `名前`・`＊名前`・`＄x＾１`.
pub(super) fn fn_field_desc(callee: &str, fields: &[FieldKey]) -> String {
    format!("＠{}（）{}", callee, field_suffix(fields))
}

fn fullwidth_digits(s: &str) -> String {
    s.chars()
        .map(|c| match c.to_digit(10) {
            Some(d) => char::from_u32('０' as u32 + d).unwrap_or(c),
            None => c,
        })
        .collect()
}

impl<'a, W: Write> LuaCodeGenerator<'a, W> {
    /// Generate variable assignment.
    ///
    /// Local: `var.変数名 = 値`
    /// Global: `save.変数名 = 値`
    pub fn generate_var_set(&mut self, var_set: &VarSet) -> Result<(), TranspileError> {
        let out_line_before = self.out_line();
        match &var_set.name {
            Some(name) => {
                let var_path = match var_set.scope {
                    VarScope::Local | VarScope::Global => {
                        Self::resolve_var_path(name, &var_set.scope)?
                    }
                    VarScope::Property => {
                        self.generate_property_set(name, &var_set.value)?;
                        self.record_span_since(out_line_before, var_set.span);
                        return Ok(());
                    }
                    VarScope::Args(_) => {
                        // Cannot assign to scene arguments
                        return Err(TranspileError::invalid_ast(
                            &var_set.span,
                            "Cannot assign to scene argument",
                        ));
                    }
                };

                // GET代入: 右辺が単一Property参照なら直接代入
                if let SetValue::Expr(Expr::VarRef {
                    name: ref prop_name,
                    scope: VarScope::Property,
                    ..
                }) = var_set.value
                {
                    let prop_literal = StringLiteralizer::literalize(prop_name)?;
                    self.writeln(&format!(
                        "{} = act:get_property({})",
                        var_path, prop_literal
                    ))?;
                    self.record_span_since(out_line_before, var_set.span);
                    return Ok(());
                }

                match &var_set.value {
                    SetValue::Expr(expr) => {
                        self.write_indent()?;
                        self.write_raw(&format!("{} = ", var_path))?;
                        self.generate_expr(expr)?;
                        self.write_line_terminator()?;
                    }
                    SetValue::WordRef { name } => {
                        let word_literal = StringLiteralizer::literalize(name)?;
                        self.writeln(&format!("{} = act:word({})", var_path, word_literal))?;
                    }
                    SetValue::DynamicWordRef {
                        var_name,
                        var_scope,
                        fields,
                    } => {
                        let ref_args = Self::dynamic_ref_args(var_name, var_scope, fields)?;
                        self.writeln(&format!("{} = act:word({})", var_path, ref_args))?;
                    }
                }
            }
            None => {
                match &var_set.value {
                    SetValue::Expr(expr @ (Expr::FnCall { .. } | Expr::DynamicFnCall { .. })) => {
                        self.write_indent()?;
                        self.generate_expr(expr)?;
                        self.write_line_terminator()?;
                    }
                    SetValue::Expr(expr) => {
                        // 関数呼び出しでない式は Lua の文にならないので、ブロック内の
                        // ローカルに代入して捨てる（`local` はブロックに閉じる）
                        self.write_indent()?;
                        self.write_raw("do local _ = ")?;
                        self.generate_expr(expr)?;
                        self.write_raw(" end")?;
                        self.write_line_terminator()?;
                    }
                    SetValue::WordRef { name } => {
                        let word_literal = StringLiteralizer::literalize(name)?;
                        self.writeln(&format!("act:word({})", word_literal))?;
                    }
                    SetValue::DynamicWordRef {
                        var_name,
                        var_scope,
                        fields,
                    } => {
                        let ref_args = Self::dynamic_ref_args(var_name, var_scope, fields)?;
                        self.writeln(&format!("act:word({})", ref_args))?;
                    }
                }
            }
        }

        self.record_span_since(out_line_before, var_set.span);

        Ok(())
    }

    /// Generate property SET assignment.
    ///
    /// `SetValue::Expr` → `act:set_property("name", expr)`
    /// `SetValue::WordRef` → `act:set_property("name", act:word("word"))`
    fn generate_property_set(
        &mut self,
        name: &str,
        value: &SetValue,
    ) -> Result<(), TranspileError> {
        let name_literal = StringLiteralizer::literalize(name)?;
        match value {
            SetValue::Expr(expr) => {
                let expr_str = self.expr_to_string(expr)?;
                self.writeln(&format!("act:set_property({}, {})", name_literal, expr_str))?;
            }
            SetValue::WordRef { name: word_name } => {
                let word_literal = StringLiteralizer::literalize(word_name)?;
                self.writeln(&format!(
                    "act:set_property({}, act:word({}))",
                    name_literal, word_literal
                ))?;
            }
            SetValue::DynamicWordRef {
                var_name,
                var_scope,
                fields,
            } => {
                let ref_args = Self::dynamic_ref_args(var_name, var_scope, fields)?;
                self.writeln(&format!(
                    "act:set_property({}, act:word({}))",
                    name_literal, ref_args
                ))?;
            }
        }
        Ok(())
    }

    /// Generate scene call.
    ///
    /// Tail: `return act:call(SCENE.__global_name__, <key>, <attrs>, <args>)` (Lua TCO).
    /// Mid: `act:call_restore(SCENE.__global_name__, <key>, <attrs>, <args>)`.
    /// `<attrs>` is `{written = N}` (N = number of explicit args; built-in commands
    /// receive only those), with `exact = true` first for `＞＞`.
    /// `<key>` is `"名前"` (static) or `act:call_key(…)` (dynamic, see [`Self::call_key`]).
    pub(super) fn generate_call_scene(
        &mut self,
        call_scene: &CallScene,
        is_tail_call: bool,
    ) -> Result<(), TranspileError> {
        let out_line_before = self.out_line();
        let written = call_scene.args.as_ref().map_or(0, |args| args.items.len());
        let args_str = if let Some(ref args) = call_scene.args {
            let parts = self.generate_args_string(args)?;
            if parts.is_empty() {
                "table.unpack(args)".to_string()
            } else {
                format!("{}, table.unpack(args)", parts)
            }
        } else {
            "table.unpack(args)".to_string()
        };

        // Key: a string literal (static) or `act:call_key(…)` (dynamic). It is
        // left of the args, so the evaluation order is unchanged.
        let key = match &call_scene.target {
            pasta_dsl::parser::CallTarget::Static(name) => format!("\"{}\"", name),
            pasta_dsl::parser::CallTarget::Dynamic(expr) => self.call_key(expr)?,
        };
        // Tail: `return act:call` (Lua TCO). Mid: `act:call_restore` restores the
        // caller's scene after the callee returns.
        let call_head = if is_tail_call {
            "return act:call"
        } else {
            "act:call_restore"
        };
        let attrs = if call_scene.exact {
            format!("{{exact = true, written = {written}}}")
        } else {
            format!("{{written = {written}}}")
        };
        self.writeln(&format!(
            "{}(SCENE.__global_name__, {}, {}, {})",
            call_head, key, attrs, args_str
        ))?;

        self.record_span_since(out_line_before, call_scene.span);

        Ok(())
    }

    /// Key expression of a dynamic Call: `act:call_key(value, "var.x")` for a
    /// single variable reference, `act:call_key(value, nil, "@f()")` for a single
    /// function call, `act:call_key(value)` otherwise. Parentheses are looked
    /// through when classifying. The value is never `tostring`-ed here.
    fn call_key(&self, expr: &Expr) -> Result<String, TranspileError> {
        let mut inner = expr;
        while let Expr::Paren(e) = inner {
            inner = e;
        }
        if let Expr::VarRef {
            name,
            scope,
            fields,
        } = inner
        {
            return Ok(format!(
                "act:call_key({})",
                Self::dynamic_ref_args(name, scope, fields)?
            ));
        }
        let value = self.expr_to_string(expr)?;
        Ok(match Self::operand_desc(expr)? {
            Some(desc) => format!(
                "act:call_key({}, nil, {})",
                value,
                StringLiteralizer::literalize(&desc)?
            ),
            None => format!("act:call_key({})", value),
        })
    }

    /// Generate action line (with speaker).
    pub(super) fn generate_action_line(
        &mut self,
        action_line: &ActionLine,
        last_actor: &mut Option<String>,
    ) -> Result<(), TranspileError> {
        let actor = &action_line.actor;
        *last_actor = Some(actor.clone());
        self.generate_line_marker(action_line.span, false)?;

        for action in &action_line.actions {
            self.generate_action(action, actor)?;
        }

        Ok(())
    }

    /// Generate continue action line (without speaker).
    pub(super) fn generate_continue_action(
        &mut self,
        continue_action: &ContinueAction,
        last_actor: &Option<String>,
    ) -> Result<(), TranspileError> {
        let actor = match last_actor {
            Some(a) => a,
            None => {
                return Err(TranspileError::invalid_continuation(&continue_action.span));
            }
        };
        self.generate_line_marker(continue_action.span, true)?;

        for action in &continue_action.actions {
            self.generate_action(action, actor)?;
        }

        Ok(())
    }

    /// Emit the value-independent line-head marker (`act:line()`, or
    /// `act:line(true)` for a continuation line) and record it against the
    /// `.pasta` line's span.
    fn generate_line_marker(&mut self, span: Span, continued: bool) -> Result<(), TranspileError> {
        let out_line_before = self.out_line();
        self.writeln(if continued {
            "act:line(true)"
        } else {
            "act:line()"
        })?;
        self.record_span_since(out_line_before, span);
        Ok(())
    }

    /// Generate a single action.
    ///
    /// Every variant emits exactly one line except the rare empty-escape case,
    /// which records nothing.
    pub fn generate_action(&mut self, action: &Action, actor: &str) -> Result<(), TranspileError> {
        let span = action_span(action);
        let out_line_before = self.out_line();
        let actor = &format!("act:actor_proxy({})", StringLiteralizer::literalize(actor)?);
        if let Action::SakuraScript { script, .. } = action {
            let literal = StringLiteralizer::literalize(script)?;
            self.writeln(&format!("{}:sakura_script({})", actor, literal))?;
        } else if let Action::Link { target, label, .. } = action {
            let target = StringLiteralizer::literalize_with_span(target, &span)?;
            let display = if label.is_empty() {
                String::new()
            } else {
                format!(", {}", self.label_literal(label, actor, &span)?)
            };
            self.writeln(&format!("{}:link({}{})", actor, target, display))?;
        } else if let Some(args) = self.shown_value_args(action, actor)? {
            self.writeln(&format!("{}:talk({})", actor, args))?;
        }

        self.record_span_since(out_line_before, span);

        Ok(())
    }

    /// 選択肢とリンクの表示の Lua の式。字だけなら文字列、変数・単語・関数があれば、
    /// 出す時に組み立てる部品の関数にする。`receiver` は [`Self::shown_value_args`] の `actor`。
    pub(super) fn label_literal(
        &self,
        items: &[Action],
        receiver: &str,
        span: &Span,
    ) -> Result<String, TranspileError> {
        if let [Action::Talk { text, .. }] = items {
            return StringLiteralizer::literalize_with_span(text, span);
        }
        let mut parts = Vec::with_capacity(items.len());
        for item in items {
            if let Some(args) = self.shown_value_args(item, receiver)? {
                parts.push(format!("{{ {} }}", args));
            }
        }
        Ok(format!("function() return {{ {} }} end", parts.join(", ")))
    }

    /// The `値[, 変数パス]` arguments that show an action's value as text: an action
    /// line passes them to `talk(…)`, a choice label wraps them as one part.
    /// `actor` is the receiver of `word`/`expr_fn` (an actor proxy, or `act`).
    /// `None` for a sakura script, a link and an empty escape.
    pub(super) fn shown_value_args(
        &self,
        action: &Action,
        actor: &str,
    ) -> Result<Option<String>, TranspileError> {
        Ok(Some(match action {
            Action::Talk { text, .. } => StringLiteralizer::literalize(text)?,
            Action::WordRef {
                name: word_name, ..
            } => {
                let word_literal = StringLiteralizer::literalize(word_name)?;
                format!("{}:word({})", actor, word_literal)
            }
            Action::VarRef {
                name,
                scope,
                fields,
                ..
            } => {
                match scope {
                    VarScope::Property => {
                        let prop_literal = StringLiteralizer::literalize(name)?;
                        format!("tostring(act:get_property({}))", prop_literal)
                    }
                    // Pass the value as-is: talk() renders nil as empty and warns with
                    // the variable path (2nd arg) instead of printing "nil".
                    _ => Self::dynamic_ref_args(name, scope, fields)?,
                }
            }
            Action::FnCall {
                name,
                args,
                scope,
                fields,
                ..
            } => {
                let args_str = self.generate_args_string(args)?;
                let (call, callee) = match scope {
                    pasta_dsl::parser::FnScope::Local => (
                        format!(
                            "{}:expr_fn({}{})",
                            actor,
                            StringLiteralizer::literalize(name)?,
                            format_args_suffix(&args_str)
                        ),
                        name.clone(),
                    ),
                    pasta_dsl::parser::FnScope::Global => {
                        (global_fn_call(name, &args_str)?, format!("＊{}", name))
                    }
                };
                Self::call_value_args(call, &callee, fields)?
            }
            Action::SakuraScript { .. } | Action::Link { .. } => return Ok(None),
            Action::Escape {
                sequence: escape, ..
            } => {
                // `\\`/`\%` talk both chars (the sakura tokenizer treats them as one
                // literal unit); `＠＠`/`＄＄` talk only the second char.
                let Some(c) = escape.chars().nth(1) else {
                    return Ok(None);
                };
                let text = if escape.starts_with('\\') {
                    escape.clone()
                } else {
                    c.to_string()
                };
                StringLiteralizer::literalize(&text)?
            }
            Action::DynamicWordRef {
                var_name,
                var_scope,
                fields,
                ..
            } => {
                let ref_args = Self::dynamic_ref_args(var_name, var_scope, fields)?;
                format!("{}:word({})", actor, ref_args)
            }
            Action::DynamicFnCall {
                var_name,
                var_scope,
                var_fields,
                args,
                fields,
                ..
            } => {
                let ref_args = Self::dynamic_ref_args(var_name, var_scope, var_fields)?;
                let args_str = self.generate_args_string(args)?;
                let call = format!(
                    "{}:expr_fn_var({}{})",
                    actor,
                    ref_args,
                    format_args_suffix(&args_str)
                );
                let callee = format!(
                    "{}{}",
                    dsl_var(var_name, var_scope),
                    field_suffix(var_fields)
                );
                Self::call_value_args(call, &callee, fields)?
            }
        }))
    }

    /// A function call's result as shown-value arguments. Outer parens keep only the
    /// first return value; with a field path the written path is passed for the failure message.
    fn call_value_args(
        call: String,
        callee: &str,
        fields: &[FieldKey],
    ) -> Result<String, TranspileError> {
        if fields.is_empty() {
            return Ok(format!("({})", call));
        }
        let desc = StringLiteralizer::literalize(&fn_field_desc(callee, fields))?;
        Ok(format!("{}, {}", Self::field_expr(call, fields)?, desc))
    }

    /// Generate code block.
    ///
    /// Outputs the code block content directly without transformation.
    ///
    /// Each output line maps individually to its originating `.pasta` line so
    /// in-block runtime errors point at their own line.
    ///
    /// # Line offset
    ///
    /// `block.span.start_line` is the `.pasta` line of the OPENING fence
    /// (` ```lang `, the `code_open` grammar rule). The block `content`
    /// (`code_contents`) begins on the line immediately AFTER the fence. Therefore
    /// content line `offset` (0-based) originates from
    /// `block.span.start_line + 1 + offset` — a constant `+1` correction for the
    /// fence line. The closing fence is not part of `content`, so no trailing
    /// adjustment is needed.
    pub fn generate_code_block(&mut self, block: &CodeBlock) -> Result<(), TranspileError> {
        // Content starts on the line after the opening fence. Map only valid spans
        // (start_line == 0 is synthetic), mirroring `record_span_since`'s guard.
        let content_start_line = if block.span.is_valid() {
            block.span.start_line as u32 + 1
        } else {
            0 // sentinel: record_block_line skips pasta_line == 0 (and subsequent)
        };
        // Output each content line as written: no indentation, blank lines written
        // directly (not pending) so they survive even right before `end`.
        for (offset, line) in block.content.lines().enumerate() {
            self.write_raw(line)?;
            self.write_line_terminator()?;
            if content_start_line > 0 {
                self.record_block_line(content_start_line + offset as u32);
            }
        }
        Ok(())
    }

    /// Shared word definition generator parameterized by prefix.
    ///
    /// Generates: `{prefix}:entry("value1", "value2", ...)`, split into one
    /// `:entry(…)` per 200 values chained on the same line.
    ///
    /// The `prefix` includes the full method call syntax, e.g.:
    /// - `PASTA.create_word("key")` for global words (dot syntax)
    /// - `SCENE:create_word("key")` for scene-local words (colon syntax)
    /// - `ACTOR:create_word("key")` for actor dictionary words (colon syntax)
    ///
    /// A value that cannot be literalized is a `StringLiteralError` carrying the
    /// definition's span, for all three kinds.
    ///
    /// A definition with several key names emits one `.lua` line per name; every
    /// line maps to the same definition [`Span`].
    pub(super) fn generate_word_definition(
        &mut self,
        word: &KeyWords,
        receiver: &str,
        separator: &str,
    ) -> Result<(), TranspileError> {
        if word.words.is_empty() {
            return Ok(());
        }

        let values: Vec<String> = word
            .words
            .iter()
            .map(|w| StringLiteralizer::literalize_with_span(w, &word.span))
            .collect::<Result<Vec<_>, _>>()?;
        // 重みで値が増えても Lua の 1 回の呼び出しの上限（約 250）に当たらないよう、
        // 200 個ずつの `:entry(…)` に分けて同じ行に続ける（`entry` は自身を返す）。
        let entry = values
            .chunks(200)
            .map(|chunk| format!(":entry({})", chunk.join(", ")))
            .collect::<String>();

        for name in &word.names {
            let out_line_before = self.out_line();
            self.writeln(&format!(
                "{}{}create_word({}){}",
                receiver,
                separator,
                StringLiteralizer::literalize(name)?,
                entry
            ))?;
            self.record_span_since(out_line_before, word.span);
        }

        Ok(())
    }

    /// Generate global word definition.
    ///
    /// Generates: `PASTA.create_word("key"):entry("value1", "value2", ...)`
    ///
    /// Called at file level, outside of any do block.
    pub fn generate_global_word(&mut self, word: &KeyWords) -> Result<(), TranspileError> {
        self.generate_word_definition(word, "PASTA", ".")
    }

    /// Generate local word definition for a scene.
    ///
    /// Generates: `SCENE:create_word("key"):entry("value1", "value2", ...)`
    ///
    /// Called inside the global scene's `do` block, before the scene function definitions.
    pub fn generate_local_word(&mut self, word: &KeyWords) -> Result<(), TranspileError> {
        self.generate_word_definition(word, "SCENE", ":")
    }
}

#[cfg(test)]
#[path = "element_gen_tests.rs"]
mod tests;
