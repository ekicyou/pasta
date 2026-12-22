//! 台詞の中のリンクを、辞書からさくらスクリプトの出力まで走らせて確かめる結合テスト。

use crate::failure_output_test::run_sakura;

/// リンクを含む `body` を走らせ、警告が無いことを確かめて出力を返す
fn run(actors: &str, body: &str) -> String {
    let (script, warns) = run_sakura(actors, body);
    assert_eq!(warns, Vec::<String>::new(), "{script}");
    script
}

#[test]
fn link_is_emitted_in_place_with_the_registered_scene_name() {
    let script = run("", "　さくら：ねえ＠？散歩「お散歩」しよう\n");
    assert_eq!(script, r"\p[0]ねえ\_a[散歩,メイン_1]お散歩\_aしよう\e");

    let script = run("", "　さくら：ねえ\n　　：＠？散歩\n");
    assert_eq!(script, r"\p[0]ねえ\_a[散歩,メイン_1]散歩\_a\e");
}

/// 表示の中の `＠単語` は、前後の台詞と同じく話し手のアクター辞書を先に見る
#[test]
fn word_in_link_display_prefers_the_speakers_actor_word() {
    let words = "％ぱすたー\n　＠場所：海\n\n＠場所：山\n";
    let body = "　ぱすたー：＠？散歩「＠場所　へ」＠場所\n　さくら：＠？散歩「＠場所　へ」＠場所\n";
    let script = run(words, body);
    assert!(script.contains(r"\_a[散歩,メイン_1]海へ\_a海"), "{script}");
    assert!(script.contains(r"\_a[散歩,メイン_1]山へ\_a山"), "{script}");
}

#[test]
fn values_in_link_display_are_evaluated_when_the_link_is_shown() {
    let script = run(
        "",
        "　＄場所＝「川」\n　さくら：＠？散歩「＄場所　へ」\n　＄場所＝「丘」\n　さくら：＠？散歩「＄場所　へ＠＠」\n",
    );
    assert!(script.contains(r"\_a[散歩,メイン_1]川へ\_a"), "{script}");
    assert!(script.contains(r"\_a[散歩,メイン_1]丘へ＠\_a"), "{script}");
}
