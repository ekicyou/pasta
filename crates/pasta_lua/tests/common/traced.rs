//! `traced_test` の購読者を `main` の前に入れ、並走するテストとの競合でログが消えるのを防ぐ。
//!
//! 購読者を作ってから全体に入れるまでの間に別のスレッドがログの箇所を初めて通ると、
//! tracing-core はそれを「無効」と覚え、以後のログが捕まらない。

#[ctor::ctor(unsafe)]
fn install_traced_test_subscriber() {
    #[tracing_test::traced_test]
    fn install() {}
    install();
}
