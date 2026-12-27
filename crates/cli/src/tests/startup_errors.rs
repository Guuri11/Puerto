//! Phase 15.2: a process that cannot start says why — no panic, no `expect` outside tests.

#[test]
fn main_lets_a_failed_build_end_the_process_with_its_message() {
    let main = crate::TEMPLATE_DIR
        .get_file("presentacion/api/src/main.rs")
        .and_then(|f| f.contents_utf8())
        .unwrap();
    assert!(main.contains(".intentar_servir(api::generado::bootstrap::construir_app)"));
}
