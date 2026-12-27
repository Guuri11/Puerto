// Phase 11.2 (T-27): `list_*` reads one page, never the whole table.
use super::*;

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[test]
fn web_template_ships_the_page_size_and_the_pagination_control() {
    let dir = temp_dir("paged_web_template");
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = generate_project("paged-web-template", &dir).unwrap();

    let http = read(&output, "web/src/api/http.ts");
    assert!(http.contains("export const TAMANO_PAGINA = 20;"));
    assert!(http.contains("export const LIMITE_PAGINA_MAXIMO = 100;"));
    assert!(output.join("web/src/compartido/ui/paginacion.tsx").exists());
    assert!(
        output
            .join("web/src/compartido/ui/paginacion.test.tsx")
            .exists()
    );

    cleanup(&dir);
}
