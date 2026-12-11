//! Scope-level code generation: actors, global scenes, local scenes.

use super::LuaCodeGenerator;
use crate::context::{local_scene_counters, scene_attr_value};
use crate::error::TranspileError;
use crate::string_literalizer::StringLiteralizer;
use pasta_core::registry::{
    ORDER_KEYS, PLAY_MODE_KEYS, PLAY_MODE_VALUES, PRIORITY_KEYS, SceneAttrValue, SceneRegistry,
    WEIGHT_KEYS, priority_value, weight_value,
};
use pasta_dsl::parser::{
    Action, ActorScope, Attr, AttrBody, AttrValue, GlobalSceneScope, LocalSceneItem,
    LocalSceneScope, SceneActorItem, merge_attrs,
};
use std::io::Write;

impl<'a, W: Write> LuaCodeGenerator<'a, W> {
    /// Generate actor definition block.
    ///
    /// Generates:
    /// ```lua
    /// do
    ///     local ACTOR = PASTA.create_actor("アクター名")
    ///     ACTOR:create_word("通常"):entry([=[\s[0]]=], [=[\s[100]]=])
    ///     
    ///     function ACTOR.時刻(act)
    ///         -- Lua関数定義
    ///     end
    /// end
    /// ```
    pub fn generate_actor(&mut self, actor: &ActorScope) -> Result<(), TranspileError> {
        self.writeln("do")?;
        self.indent();

        // Header line: carries the `％アクター` definition's `.pasta` span.
        let out_line_before = self.out_line();
        self.writeln(&format!(
            "local ACTOR = PASTA.create_actor(\"{}\")",
            actor.name
        ))?;
        self.record_span_since(out_line_before, actor.span);

        // ACTOR:create_word() registers only in the actor word dictionary (STORE.actor_words, searched by
        // the A2 prefix match); it does not set a field on the actor object
        for word_def in &actor.words {
            self.generate_word_definition(word_def, "ACTOR", ":")?;
        }

        for code_block in &actor.code_blocks {
            if code_block.language.as_deref() == Some("lua") {
                self.write_blank_line()?;
                self.generate_code_block(code_block)?;
            }
        }

        self.end_block()?;

        Ok(())
    }

    /// Generate global scene block.
    ///
    /// Generates:
    /// ```lua
    /// do
    ///     local SCENE = PASTA.create_scene("シーン名")
    ///
    ///     function SCENE.__start__(act, ...)
    ///         local args = { ... }
    ///         local save, var = act:init_scene(SCENE, "シーン名", nil, "__start__", args, "行の対応")
    ///         -- ...
    ///     end
    ///
    ///     function SCENE.ローカルシーン名_1(act, ...)
    ///         -- ...
    ///     end
    /// end
    /// ```
    ///
    /// # Arguments
    /// * `scene` - The global scene scope
    /// * `declared_name` - 宣言名（別名を置き換えた後の名前。呼び出し側で 1 回だけ決める。
    ///   ここでは再度置き換えない）。基本名・突合キー・ローカルの親名はすべてこれから作る
    /// * `scene_counter` - Scene counter for name uniqueness
    /// * `attrs` - 受け継ぎと畳みの後のシーンの属性の並び（`create_scene` の行に続けて出す）
    pub fn generate_global_scene(
        &mut self,
        scene: &GlobalSceneScope,
        declared_name: &str,
        scene_counter: usize,
        attrs: &[Attr],
    ) -> Result<(), TranspileError> {
        let sanitized_name = SceneRegistry::sanitize_name(declared_name);
        // Use base name only - the counter is assigned by the Lua runtime
        let base_name = sanitized_name;

        self.writeln("do")?;
        self.indent();

        // Header line: carries the `＊シーン` definition's `.pasta` span.
        // 属性の文は同じ行の後ろへ続ける。行を足すと init_scene の行の対応がずれる。
        let counters = local_scene_counters(&scene.local_scenes);
        let mut header = format!("local SCENE = PASTA.create_scene(\"{}\")", base_name);
        append_set_scene_attrs(&mut header, "__start__", attrs)?;
        for (local_scene, &counter) in scene.local_scenes.iter().zip(&counters) {
            if let Some(ref name) = local_scene.name {
                let fn_name = SceneRegistry::registered_name(name, counter);
                append_set_scene_attrs(
                    &mut header,
                    &fn_name,
                    &merge_attrs(&[], &local_scene.attrs),
                )?;
            }
        }
        let out_line_before = self.out_line();
        self.writeln(&header)?;
        self.record_span_since(out_line_before, scene.span);

        // Flow the scene's join key + `.pasta` header span to the sink so the
        // finalize side can join the runtime identity (e.g. `会話_1`).
        //
        // JOIN-KEY ENCODING (consumed verbatim by finalize; keep in sync):
        //   global: "G:{base}#{counter}"
        //   local:  "L:{parent_base}#{parent_counter}:{fn_name}"
        // where
        //   - `base` / `parent_base` = `SceneRegistry::sanitize_name(name)` (NOT
        //     re-sanitized here — reuse the registry rule to avoid format drift).
        //   - `counter` / `parent_counter` = the per-base occurrence order within
        //     this `.pasta` file (`scene_counter`). The join matches it against the
        //     rank of the runtime `create_scene` counters of the same base within
        //     the same file (`会話_N`; scene_join.rs).
        //   - `fn_name` = the code_gen-computed local fn name (`{sanitize}_{counter}`
        //     for named locals, `__start__` for the anonymous start scene), reusing
        //     the SAME per-name counter computed below (do not recompute differently).
        // The `G`/`L` prefix encodes the kind + nesting level (global=0, local=1),
        // and the embedded parent `{base}#{counter}` gives locals their parent ref.
        let global_join_key = format!("G:{}#{}", base_name, scene_counter);
        self.record_scene_span(&global_join_key, scene.span);

        self.write_blank_line()?;

        // Scene-level word definitions, registered under the current global scene name.
        for word in &scene.words {
            self.generate_local_word(word)?;
        }
        if !scene.words.is_empty() {
            self.write_blank_line()?;
        }

        // ローカルシーンを照合用の名前ごとの通し番号（_1, _2, ...）で生成する。
        // トランスパイル時のレジストリの登録と同じ local_scene_counters を使う。
        let first_slot = self.line_map_slots.len();
        for (local_scene, counter) in scene.local_scenes.iter().zip(counters) {
            // Parent reference for the local join key: "{base}#{counter}" identifies
            // the enclosing global occurrence (matches runtime per-base ordering).
            let parent_ref = format!("{}#{}", base_name, scene_counter);
            self.generate_local_scene(
                local_scene,
                counter,
                &scene.actors,
                &parent_ref,
                &scene.name,
            )?;
        }

        // Code blocks go at module level, after all local scene functions.
        let blocks_start = self.out_line + 1;
        for code_block in &scene.code_blocks {
            self.generate_code_block(code_block)?;
        }
        // Second: code blocks from local scenes (these are stored in local scenes but should
        // appear at the global scene level, after all function definitions)
        for local_scene in &scene.local_scenes {
            for code_block in &local_scene.code_blocks {
                self.generate_code_block(code_block)?;
            }
        }
        // Lua のブロックの関数は同じグローバルシーンのどのシーンからも呼ばれるので、
        // このグローバルシーンのすべてのシーン関数の行の対応に含める。
        let blocks = (blocks_start, self.out_line);
        for slot in &mut self.line_map_slots[first_slot..] {
            slot.ranges[1] = blocks;
        }

        self.end_block()?;

        Ok(())
    }

    /// Generate local scene function.
    ///
    /// Generates:
    /// ```lua
    /// function SCENE.シーン名_N(act, ...)
    ///     local args = { ... }
    ///     local save, var = act:init_scene(SCENE, "書いたグローバル名", "書いたローカル名", "シーン名_N", args, "行の対応")
    ///     -- items...
    /// end
    /// ```
    ///
    /// `counter` は照合用の名前ごとの通し番号（`local_scene_counters` の値。1, 2, 3...）。
    /// For start scenes (name is None), counter is ignored.
    ///
    /// Note: Code blocks associated with local scenes are NOT generated here.
    /// They are generated at the global scene level by generate_global_scene.
    ///
    /// `parent_ref` is the enclosing global scene's join-key fragment
    /// (`"{base}#{counter}"`); it is combined with this local's `fn_name` to form the
    /// local scene join key recorded to the source-map sink (see
    /// `generate_global_scene`'s JOIN-KEY ENCODING doc).
    ///
    /// `written_global_name` は作者が書いたグローバルシーン名（別名で置き換える前・記号を直す前。
    /// 単独の `＊` 行は受け継いだ名前）。ローカル名・登録名とともに `init_scene` へ文字列で渡す。
    pub fn generate_local_scene(
        &mut self,
        scene: &LocalSceneScope,
        counter: usize,
        actors: &[SceneActorItem],
        parent_ref: &str,
        written_global_name: &str,
    ) -> Result<(), TranspileError> {
        let fn_name = if let Some(ref name) = scene.name {
            SceneRegistry::registered_name(name, counter)
        } else {
            "__start__".to_string()
        };

        // Header line: carries the local scene's `.pasta` span (for the anonymous
        // start scene, the enclosing global scene header).
        let out_line_before = self.out_line();
        self.writeln(&format!("function SCENE.{}(act, ...)", fn_name))?;
        self.record_span_since(out_line_before, scene.span);
        let fn_start = self.out_line;

        // Flow the local scene's join key + `.pasta` header span to the sink. The
        // key reuses the same `fn_name` (counter already applied) and the parent
        // reference, so finalize can recover the nesting level (the `L` prefix) and
        // the owning global occurrence without recomputing counters.
        let local_join_key = format!("L:{}:{}", parent_ref, fn_name);
        self.record_scene_span(&local_join_key, scene.span);

        self.indent();

        // Session initialization: args and init_scene come first
        self.writeln("local args = { ... }")?;
        // 作者が書いた名前（別名・記号を直す前）を渡す。__start__ はローカル名の代わりに nil。
        // 最後の行の対応は、整形の後にトランスパイラがこの行の `)` の前へ埋める。
        let local_name = match scene.name {
            Some(ref name) => StringLiteralizer::literalize(name)?,
            None => "nil".to_string(),
        };
        self.writeln(&format!(
            "local save, var = act:init_scene(SCENE, {}, {}, {}, args)",
            StringLiteralizer::literalize(written_global_name)?,
            local_name,
            StringLiteralizer::literalize(&fn_name)?
        ))?;
        let init_line = self.out_line;

        // Generate actor initialization block for __start__ only (counter == 0)
        // Order: init_scene -> clear_spot -> set_spot(s)
        if counter == 0 && !actors.is_empty() {
            self.writeln("act:clear_spot()")?;
            // act:set_spot("name", number)
            for actor in actors {
                self.writeln(&format!(
                    r#"act:set_spot("{}", {})"#,
                    actor.name, actor.number
                ))?;
            }
        }

        self.write_blank_line()?;

        self.generate_local_scene_items(&scene.items)?;

        self.end_block()?;
        self.line_map_slots.push(super::LineMapSlot {
            init_line,
            // Lua のブロックの範囲は generate_global_scene が後で埋める
            ranges: [(fn_start, self.out_line), (1, 0)],
        });

        Ok(())
    }

    /// Check if a LocalSceneItem is a "callable" item (TCO optimization target).
    ///
    /// Currently only `CallScene` is considered callable. When new variants like
    /// `FnCall` are added in the future, simply extend the `matches!` condition:
    ///
    /// ```ignore
    /// // Future extension example:
    /// // matches!(item, LocalSceneItem::CallScene(_) | LocalSceneItem::FnCall(_))
    /// ```
    fn is_callable_item(item: &LocalSceneItem) -> bool {
        matches!(item, LocalSceneItem::CallScene(_))
    }

    /// Generate local scene items (action lines, var sets, calls).
    ///
    /// Tail call optimization: The last item in the list gets a `return` prefix
    /// if it is a CallScene, enabling Lua TCO.
    fn generate_local_scene_items(
        &mut self,
        items: &[LocalSceneItem],
    ) -> Result<(), TranspileError> {
        // Calculate the index of the last callable item for TCO
        // TCO only applies if the last item itself is callable
        let last_index = items.len().saturating_sub(1);
        let last_is_callable = items.last().is_some_and(Self::is_callable_item);

        let mut last_actor: Option<String> = None;

        for (index, item) in items.iter().enumerate() {
            match item {
                LocalSceneItem::VarSet(var_set) => {
                    self.generate_var_set(var_set)?;
                }
                LocalSceneItem::CallScene(call_scene) => {
                    let is_tail_call = last_is_callable && index == last_index;
                    self.generate_call_scene(call_scene, is_tail_call)?;
                }
                LocalSceneItem::ActionLine(action_line) => {
                    self.generate_action_line(action_line, &mut last_actor)?;
                }
                LocalSceneItem::ContinueAction(continue_action) => {
                    self.generate_continue_action(continue_action, &last_actor)?;
                }
                LocalSceneItem::CueCommand(cmd) => {
                    if cmd.command == "select" {
                        self.generate_choice_timeout(cmd)?;
                    } else {
                        self.generate_cue(cmd)?;
                    }
                }
                LocalSceneItem::Choice(choice) => {
                    self.generate_choice(choice)?;
                }
            }
        }

        Ok(())
    }

    /// Generate `act:choice("target", "display")` Lua call for a choice node.
    ///
    /// A label with variables, words or function calls is passed as a function
    /// returning its parts, so it is evaluated only when the conditions are met.
    ///
    /// Records the choice's `.pasta` [`Span`](pasta_dsl::parser::Span) against the
    /// single output line it emits, via `record_span_since`.
    fn generate_choice(
        &mut self,
        choice: &pasta_dsl::parser::ChoiceNode,
    ) -> Result<(), TranspileError> {
        let display = choice.label.as_deref().unwrap_or(&choice.target);
        let target_lit = StringLiteralizer::literalize_with_span(&choice.target, &choice.span)?;
        let is_text = |a: &Action| matches!(a, Action::Talk { .. });
        let display_lit = if choice.label_items.iter().all(is_text) {
            StringLiteralizer::literalize_with_span(display, &choice.span)?
        } else {
            let mut parts = Vec::with_capacity(choice.label_items.len());
            for item in &choice.label_items {
                if let Some(args) = self.shown_value_args(item, "act")? {
                    parts.push(format!("{{ {} }}", args));
                }
            }
            format!("function() return {{ {} }} end", parts.join(", "))
        };
        let out_line_before = self.out_line();
        let mut items = Vec::with_capacity(choice.conds.len());
        for a in &choice.conds {
            let key = StringLiteralizer::literalize_with_span(&a.key, &a.span)?;
            match &a.body {
                AttrBody::Cond { op, value } => items.push(cond_item(&key, op, value)?),
                AttrBody::Flag => items.push(flag_item(&key)),
                AttrBody::Decl(_) => {}
            }
        }
        let conds = if items.is_empty() {
            String::new()
        } else {
            format!(", {{ {} }}", items.join(", "))
        };
        self.writeln(&format!(
            "act:choice({}, {}{})",
            target_lit, display_lit, conds
        ))?;
        self.record_span_since(out_line_before, choice.span);
        Ok(())
    }

    /// Generate `act:choice_timeout(ms[, "target"])` or `act:choice_timeout(nil)` for `!select` cue command.
    ///
    /// Records the cue command's `.pasta` [`Span`](pasta_dsl::parser::Span) against
    /// the single output line it emits, via `record_span_since`.
    fn generate_choice_timeout(
        &mut self,
        cmd: &pasta_dsl::parser::CueCommandNode,
    ) -> Result<(), TranspileError> {
        use pasta_dsl::parser::CueArgToken;
        let arg = match cmd.args.first() {
            Some(CueArgToken::Integer(n)) => n.to_string(),
            // `+ 0.0` turns `-0.0` into `0.0` so it prints `0`, not `-0`;
            // Display already prints `10.0` as `10` without an i64 cast.
            Some(CueArgToken::Float(f)) => (*f + 0.0).to_string(),
            _ => "nil".to_string(),
        };
        let target = match cmd.args.get(1) {
            Some(CueArgToken::Ident(s) | CueArgToken::StringLiteral(s)) => format!(
                ", {}",
                StringLiteralizer::literalize_with_span(s, &cmd.span)?
            ),
            _ => String::new(),
        };
        let out_line_before = self.out_line();
        self.writeln(&format!("act:choice_timeout({}{})", arg, target))?;
        self.record_span_since(out_line_before, cmd.span);
        Ok(())
    }

    /// `act:cue(名前, 対象, { n = 数, 引数… }[, refs])` を 1 行で生成する。
    ///
    /// refs は変数の道（`[0]` が対象、`[1..]` が引数）と、`＠名前` の引数の `false`。
    /// ト書きは継ぎ目の印を取らないので `act:line()` は出さない。
    fn generate_cue(
        &mut self,
        cmd: &pasta_dsl::parser::CueCommandNode,
    ) -> Result<(), TranspileError> {
        use pasta_dsl::parser::CueArgToken;
        let mut refs = Vec::new();
        let target = match &cmd.scope {
            None => "nil".to_string(),
            Some(scoped) => match &scoped.var {
                Some(scope) => {
                    let (value, path) =
                        Self::var_value_and_path(&scoped.name, scope, &scoped.fields)?;
                    refs.push(format!("[0] = {}", StringLiteralizer::literalize(&path)?));
                    value
                }
                None => {
                    let text = match &scoped.actor {
                        Some(actor) => format!("{}:{}", actor, scoped.name),
                        None => scoped.name.clone(),
                    };
                    StringLiteralizer::literalize_with_span(&text, &cmd.span)?
                }
            },
        };
        let mut argv = format!("{{ n = {}", cmd.args.len());
        for (i, arg) in cmd.args.iter().enumerate() {
            let value = match arg {
                CueArgToken::Ident(s) | CueArgToken::StringLiteral(s) => {
                    StringLiteralizer::literalize_with_span(s, &cmd.span)?
                }
                CueArgToken::Integer(n) => n.to_string(),
                // `+ 0.0` turns `-0.0` into `0.0`; Display never uses exponent notation.
                CueArgToken::Float(f) => (*f + 0.0).to_string(),
                CueArgToken::AtRef(name) => {
                    refs.push(format!("[{}] = false", i + 1));
                    format!(
                        "{{ cue_word = {} }}",
                        StringLiteralizer::literalize_with_span(name, &cmd.span)?
                    )
                }
                CueArgToken::Var {
                    name,
                    scope,
                    fields,
                } => {
                    let (value, path) = Self::var_value_and_path(name, scope, fields)?;
                    refs.push(format!(
                        "[{}] = {}",
                        i + 1,
                        StringLiteralizer::literalize(&path)?
                    ));
                    value
                }
            };
            argv.push_str(", ");
            argv.push_str(&value);
        }
        argv.push_str(" }");
        let name = StringLiteralizer::literalize_with_span(&cmd.command, &cmd.span)?;
        let refs = if refs.is_empty() {
            String::new()
        } else {
            format!(", {{ {} }}", refs.join(", "))
        };
        let out_line_before = self.out_line();
        self.writeln(&format!("act:cue({}, {}, {}{})", name, target, argv, refs))?;
        self.record_span_since(out_line_before, cmd.span);
        Ok(())
    }
}

/// 属性があれば `; PASTA.set_scene_attrs(SCENE, "関数名", { … })` を `line` の後ろへ足す。
fn append_set_scene_attrs(
    line: &mut String,
    fn_name: &str,
    attrs: &[Attr],
) -> Result<(), TranspileError> {
    if attrs.is_empty() {
        return Ok(());
    }
    let mut items = Vec::with_capacity(attrs.len());
    for a in attrs {
        let key = StringLiteralizer::literalize(&a.key)?;
        items.push(match &a.body {
            AttrBody::Decl(v)
                if PRIORITY_KEYS.contains(&a.key.as_str())
                    && priority_value(&scene_attr_value(v)).is_none() =>
            {
                return Err(TranspileError::invalid_priority(
                    &a.span,
                    &attr_value_text(v),
                ));
            }
            AttrBody::Decl(v)
                if WEIGHT_KEYS.contains(&a.key.as_str())
                    && weight_value(&scene_attr_value(v)).is_none() =>
            {
                return Err(TranspileError::invalid_weight(&a.span, &attr_value_text(v)));
            }
            AttrBody::Decl(v)
                if ORDER_KEYS.contains(&a.key.as_str())
                    && priority_value(&scene_attr_value(v)).is_none() =>
            {
                return Err(TranspileError::invalid_order(&a.span, &attr_value_text(v)));
            }
            AttrBody::Decl(v)
                if PLAY_MODE_KEYS.contains(&a.key.as_str())
                    && !matches!(
                        scene_attr_value(v),
                        SceneAttrValue::String(ref s) if PLAY_MODE_VALUES.contains(&s.as_str())
                    ) =>
            {
                return Err(TranspileError::invalid_play_mode(
                    &a.span,
                    &attr_value_text(v),
                ));
            }
            AttrBody::Decl(v @ AttrValue::String(_)) => format!(
                "{{ key = {}, value = {}, quoted = true }}",
                key,
                attr_value_literal(v)?
            ),
            AttrBody::Decl(v) => format!("{{ key = {}, value = {} }}", key, attr_value_literal(v)?),
            AttrBody::Cond { op, value } => cond_item(&key, op, value)?,
            AttrBody::Flag => flag_item(&key),
        });
    }
    // 受け継ぎと畳みの後の並びなので、受け継いだ重み＋シーンの順番もここで両方見える
    let is_decl_of = |a: &&Attr, keys: &[&str]| {
        matches!(a.body, AttrBody::Decl(_)) && keys.contains(&a.key.as_str())
    };
    if attrs.iter().any(|a| is_decl_of(&a, &WEIGHT_KEYS))
        && let Some(order) = attrs.iter().find(|a| is_decl_of(a, &ORDER_KEYS))
    {
        return Err(TranspileError::weight_with_order(&order.span));
    }
    line.push_str(&format!(
        "; PASTA.set_scene_attrs(SCENE, {}, {{ {} }})",
        StringLiteralizer::literalize(fn_name)?,
        items.join(", ")
    ));
    Ok(())
}

/// 条件の項目 `{ key = …, op = "…", value = … }`。シーンの属性と選択肢の行で共有する。
fn cond_item(
    key: &str,
    op: &pasta_dsl::parser::CmpOp,
    value: &AttrValue,
) -> Result<String, TranspileError> {
    Ok(format!(
        "{{ key = {}, op = \"{}\", value = {} }}",
        key,
        op.as_str(),
        attr_value_literal(value)?
    ))
}

/// フラグの項目 `{ key = … }`。
fn flag_item(key: &str) -> String {
    format!("{{ key = {} }}", key)
}

/// エラーの文に出す、書いたままの値（引用した文字列は `「」` ごと）
fn attr_value_text(v: &AttrValue) -> String {
    match v {
        AttrValue::Integer(n) => n.to_string(),
        AttrValue::Float(f) => f.to_string(),
        AttrValue::String(s) => format!("「{s}」"),
        AttrValue::AttrString(s) => s.clone(),
    }
}

/// 値の字句。文字列は文字列化、数は `Expr::Integer`・`Expr::Float` と同じ `{}`。
fn attr_value_literal(v: &AttrValue) -> Result<String, TranspileError> {
    Ok(match v {
        AttrValue::Integer(n) => n.to_string(),
        // -0.0 は Rust の表では整数 0 になるので、Lua にも 0 を渡して見え方をそろえる
        AttrValue::Float(f) if *f == 0.0 => "0".to_string(),
        AttrValue::Float(f) => f.to_string(),
        AttrValue::String(s) | AttrValue::AttrString(s) => StringLiteralizer::literalize(s)?,
    })
}

#[cfg(test)]
#[path = "scope_gen_tests.rs"]
mod tests;
