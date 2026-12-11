//! 表の記法（`＾` で欄を読む）の生成コードテスト

use crate::common;

use common::e2e_helpers::transpile;

fn assert_has_line(body: &str, line: &str) {
    let lua = transpile(&format!("＊メイン\n　{body}\n"));
    assert!(
        lua.lines().any(|l| l.trim() == line),
        "{body:?} should generate {line:?}. Code:\n{lua}"
    );
}

#[test]
fn talk_reads_variable_fields_with_written_path() {
    assert_has_line(
        "さくら：＄一覧＾１＾表題",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(var.一覧, 1, "表題"), "var.一覧＾１＾表題")"#,
    );
    assert_has_line(
        "さくら：＄＊一覧＾＄番号＾＄＊n＾＄０",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(save.一覧, var.番号, save.n, args[1]), "save.一覧＾＄番号＾＄＊n＾＄０")"#,
    );
}

#[test]
fn argument_with_fields_keeps_written_path() {
    assert_has_line(
        "さくら：＄０＾１",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(args[1], 1), "＄０＾１")"#,
    );
    assert_has_line(
        "さくら：＄０",
        r#"act:actor_proxy("さくら"):talk(args[1], "args[1]")"#,
    );
    assert_has_line(
        "＄x＝＠＄０＾１（）＆「」",
        r#"var.x = (PASTA.str(act:expr_fn_var(PASTA.field(args[1], 1), "＄０＾１"), "＠＄０＾１（）") .. "")"#,
    );
}

#[test]
fn number_key_with_leading_zero_keeps_written_digits() {
    assert_has_line(
        "さくら：＄一覧＾０１",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(var.一覧, "01"), "var.一覧＾０１")"#,
    );
}

#[test]
fn talk_reads_function_result_fields() {
    assert_has_line(
        "さくら：＠スロット情報（１）＾表題",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(act:actor_proxy("さくら"):expr_fn("スロット情報", 1), "表題"), "＠スロット情報（）＾表題")"#,
    );
    assert_has_line(
        "さくら：＠＊g（）＾１",
        r#"act:actor_proxy("さくら"):talk(PASTA.field(act:global_fn("g"), 1), "＠＊g（）＾１")"#,
    );
}

#[test]
fn expressions_read_fields() {
    assert_has_line(
        "＄x＝＠スロット情報（１）＾表題",
        r#"var.x = PASTA.field(act:expr_fn("スロット情報", 1), "表題")"#,
    );
    assert_has_line(
        "＄x＝＄一覧＾２＾表題＆「です」",
        r#"var.x = (PASTA.str(PASTA.field(var.一覧, 2, "表題"), "var.一覧＾２＾表題") .. "です")"#,
    );
    assert_has_line(
        "＄x＝＠f（）＾値＋１",
        r#"var.x = (PASTA.num("+", PASTA.field(act:expr_fn("f"), "値"), "＠f（）＾値") + 1)"#,
    );
    assert_has_line(
        "＄x＝＠g（＄一覧＾１）",
        r#"var.x = act:expr_fn("g", PASTA.field(var.一覧, 1))"#,
    );
}

#[test]
fn dynamic_references_read_fields() {
    assert_has_line(
        "さくら：＠＄一覧＾１",
        r#"act:actor_proxy("さくら"):talk(act:actor_proxy("さくら"):word(PASTA.field(var.一覧, 1), "var.一覧＾１"))"#,
    );
    assert_has_line(
        "＄x＝＠＄一覧＾１",
        r#"var.x = act:word(PASTA.field(var.一覧, 1), "var.一覧＾１")"#,
    );
    assert_has_line(
        "＄x＝＠＄表＾関数（）＾表題",
        r#"var.x = PASTA.field(act:expr_fn_var(PASTA.field(var.表, "関数"), "var.表＾関数"), "表題")"#,
    );
    assert_has_line(
        "＄x＝＠＄表＾関数（）＆「」",
        r#"var.x = (PASTA.str(act:expr_fn_var(PASTA.field(var.表, "関数"), "var.表＾関数"), "@$var.表＾関数()") .. "")"#,
    );
    assert_has_line(
        "＄x＝＠＄表（）＾表題＆「」",
        r#"var.x = (PASTA.str(PASTA.field(act:expr_fn_var(var.表, "var.表"), "表題"), "＠＄表（）＾表題") .. "")"#,
    );
}

#[test]
fn call_target_reads_fields() {
    assert_has_line(
        "＞＄一覧＾１",
        r#"return act:call(SCENE.__global_name__, act:call_key(PASTA.field(var.一覧, 1), "var.一覧＾１"), {written = 0}, table.unpack(args))"#,
    );
}

#[test]
fn cue_target_and_arguments_read_fields() {
    assert_has_line(
        "!emote@＄顔＾１（＄一覧＾表題）",
        r#"act:cue("emote", PASTA.field(var.顔, 1), { n = 1, PASTA.field(var.一覧, "表題") }, { [0] = "var.顔＾１", [1] = "var.一覧＾表題" })"#,
    );
}
