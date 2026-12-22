//! 台詞の中のリンク（`＠？飛び先「表示」`）のパーサーテスト

use pasta_dsl::ParseError;
use pasta_dsl::parser::{Action, FileItem, LocalSceneItem, parse_str};
use pasta_dsl::partial::parse_str_partial;

fn source_of(body: &str) -> String {
    format!("＊テスト\n　さくら：{body}\n")
}

/// 2 行目で本文が始まる列（`　さくら：` の直後）
const BODY_COLUMN: usize = 6;

fn scene_items(items: &[FileItem]) -> Vec<&LocalSceneItem> {
    items
        .iter()
        .filter_map(|item| match item {
            FileItem::GlobalSceneScope(scene) => Some(scene),
            _ => None,
        })
        .flat_map(|scene| &scene.local_scenes)
        .flat_map(|local| &local.items)
        .collect()
}

fn talk_actions(items: &[FileItem]) -> Vec<Action> {
    scene_items(items)
        .into_iter()
        .flat_map(|item| match item {
            LocalSceneItem::ActionLine(line) => line.actions.clone(),
            LocalSceneItem::ContinueAction(line) => line.actions.clone(),
            _ => Vec::new(),
        })
        .collect()
}

fn actions_of(source: &str) -> Vec<Action> {
    let file = parse_str(source, "test.pasta").unwrap_or_else(|e| panic!("{source:?}: {e}"));
    talk_actions(&file.items)
}

/// 要素を `種類:書いた字` にする。リンクは `link:飛び先` で、表示があれば `[表示の要素]` が続く
fn shape(action: &Action, source: &str) -> String {
    let (kind, span) = match action {
        Action::Link { target, label, .. } if label.is_empty() => return format!("link:{target}"),
        Action::Link { target, label, .. } => {
            return format!("link:{target}[{}]", shapes(label, source).join(" "));
        }
        Action::Talk { span, .. } => ("talk", span),
        Action::WordRef { span, .. } => ("word", span),
        Action::VarRef { span, .. } => ("var", span),
        Action::FnCall { span, .. } => ("fn", span),
        Action::SakuraScript { span, .. } => ("sakura", span),
        Action::Escape { span, .. } => ("escape", span),
        Action::DynamicWordRef { span, .. } => ("dynword", span),
        Action::DynamicFnCall { span, .. } => ("dynfn", span),
    };
    format!("{kind}:{}", span.extract_source(source).unwrap())
}

fn shapes(actions: &[Action], source: &str) -> Vec<String> {
    actions.iter().map(|a| shape(a, source)).collect()
}

fn assert_shapes(body: &str, expected: &[&str]) {
    let source = source_of(body);
    assert_eq!(shapes(&actions_of(&source), &source), expected, "{body}");
}

fn syntax_error_of(body: &str) -> (usize, usize, String) {
    match parse_str(&source_of(body), "test.pasta") {
        Err(ParseError::SyntaxError {
            line,
            column,
            message,
            ..
        }) => (line, column, message),
        other => panic!("構文エラーでない: {body}: {other:?}"),
    }
}

#[test]
fn link_is_read_anywhere_in_talk() {
    assert_shapes(
        "今日は＠？晴れ　だね",
        &["talk:今日は", "link:晴れ", "talk:だね"],
    );
    assert_shapes("＠？晴れ　だね", &["link:晴れ", "talk:だね"]);
    assert_shapes("今日は＠？晴れ", &["talk:今日は", "link:晴れ"]);
}

#[test]
fn link_is_read_in_continuation_line() {
    let source = "＊テスト\n　さくら：前\n　　：今日は＠？晴れ「天気」だね\n";
    assert_eq!(
        shapes(&actions_of(source), source),
        [
            "talk:前",
            "talk:今日は",
            "link:晴れ[talk:天気]",
            "talk:だね"
        ]
    );
}

#[test]
fn link_marker_width_does_not_matter() {
    for marker in ["＠？", "@?", "＠?", "@？"] {
        assert_shapes(
            &format!("前{marker}晴れ「天気」後"),
            &["talk:前", "link:晴れ[talk:天気]", "talk:後"],
        );
    }
}

#[test]
fn target_takes_the_longest_identifier() {
    assert_shapes("＠？五月晴れだね。", &["link:五月晴れだね", "talk:。"]);
}

#[test]
fn space_after_target_is_a_separator() {
    assert_shapes("＠？続き 　後", &["link:続き", "talk:後"]);
}

#[test]
fn space_after_label_stays_in_talk() {
    assert_shapes(
        "＠？続き「次へ」　後",
        &["link:続き[talk:次へ]", "talk:　後"],
    );
}

#[test]
fn bracket_apart_from_target_is_talk() {
    assert_shapes("＠？続き　「次へ」後", &["link:続き", "talk:「次へ」後"]);
}

#[test]
fn empty_or_unclosed_bracket_is_talk() {
    assert_shapes("＠？続き「」後", &["link:続き", "talk:「」後"]);
    assert_shapes("＠？続き「閉じない", &["link:続き", "talk:「閉じない"]);
}

#[test]
fn links_after_an_unclosed_bracket_are_still_read() {
    assert_shapes(
        "＠？一「閉じない＠？二「表示」後",
        &[
            "link:一",
            "talk:「閉じない",
            "link:二[talk:表示]",
            "talk:後",
        ],
    );
}

#[test]
fn several_links_in_one_talk() {
    assert_shapes(
        "＠？一　と＠？二「２」＠？三",
        &["link:一", "talk:と", "link:二[talk:２]", "link:三"],
    );
}

#[test]
fn target_must_be_an_identifier() {
    for body in ["前＠？＄行き先", "前＠？！", "前＠？", "前＠？　続き"] {
        let (line, column, _) = syntax_error_of(body);
        assert_eq!(line, 2, "{body}");
        assert!(column > BODY_COLUMN, "{body}: {column}");
    }
}

#[test]
fn line_head_marker_is_a_choice() {
    let file = parse_str("＊テスト\n　さくら：前\n　＠？続き「次へ」\n", "test.pasta").unwrap();
    let items = scene_items(&file.items);
    assert!(
        matches!(items[1], LocalSceneItem::Choice(choice) if choice.target == "続き"),
        "{items:?}"
    );
}

#[test]
fn escaped_marker_is_text() {
    assert_shapes("＠＠？続き", &["escape:＠＠", "talk:？続き"]);
}

#[test]
fn label_accepts_the_same_items_as_a_choice() {
    assert_shapes(
        "＠？行く「＄場所　へ＠単語　＠関数（１）＠＄名前　＠＄関数（２）＠＠＄＄\\n」後",
        &[
            "link:行く[var:＄場所　 talk:へ word:＠単語　 fn:＠関数（１） dynword:＠＄名前　 dynfn:＠＄関数（２） escape:＠＠ escape:＄＄ talk:\\n]",
            "talk:後",
        ],
    );
}

#[test]
fn closing_bracket_inside_label_is_an_error() {
    let (line, column, message) = syntax_error_of("前＠？a「＠f（「い」）」");
    assert_eq!((line, column), (2, BODY_COLUMN + 4));
    assert!(
        message.contains("リンクの表示の字の中に 」 は書けません"),
        "{message}"
    );
}

#[test]
fn link_span_covers_marker_to_label_or_separator() {
    let source = source_of("前＠？一　＠？二「＄値」後");
    let actions = actions_of(&source);
    let spans: Vec<_> = actions
        .iter()
        .filter_map(|a| match a {
            Action::Link { span, .. } => Some((
                span.start_line,
                span.start_col,
                span.extract_source(&source).unwrap(),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        spans,
        [
            (2, BODY_COLUMN + 1, "＠？一　"),
            (2, BODY_COLUMN + 5, "＠？二「＄値」"),
        ]
    );
}

#[test]
fn spans_are_shifted_after_a_broken_chunk() {
    let source = "＊壊れ\n　＄＝\n＊次\n　さくら：前＠？続き「＄値へ＠関数（１）」後\n";
    let result = parse_str_partial(source);
    assert_eq!(result.failed_lines.len(), 1);

    let actions = talk_actions(&result.items);
    let Action::Link { label, span, .. } = &actions[1] else {
        panic!("リンクでない: {actions:?}");
    };
    assert_eq!((span.start_line, span.end_line), (4, 4));
    assert_eq!(
        span.extract_source(source).unwrap(),
        "＠？続き「＄値へ＠関数（１）」"
    );
    let Action::FnCall { args, span, .. } = &label[1] else {
        panic!("関数の呼び出しでない: {label:?}");
    };
    assert_eq!((span.start_line, span.end_line), (4, 4));
    assert_eq!(span.extract_source(source).unwrap(), "＠関数（１）");
    assert_eq!(args.span.extract_source(source).unwrap(), "（１）");
}
