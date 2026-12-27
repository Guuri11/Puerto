// Fase 27.18 (a): the owner of a row — `crear` sets it from the caller, `obtener`, `actualizar`
// and `borrar` let through only its owner or who holds every role of the route.
use super::*;
use crate::commands::new::{NewOptions, new_project};

fn auth_project(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    let output = new_project(
        Some(name.replace('_', "-")),
        NewOptions {
            no_db: true,
            no_web: true,
            auth: Some("oidc".into()),
            no_portada: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    (dir, output)
}

fn read(base: &Path, path: &str) -> String {
    fs::read_to_string(base.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn scaffold_entrada(
    output: &Path,
    owner: &str,
    roles: &[&str],
    public: &[&str],
) -> Result<(), String> {
    let fields: Vec<puerto_toml::Field> = ["titular:String", "comprador_id:Uuid"]
        .iter()
        .map(|arg| puerto_toml::parse_field_arg(arg).unwrap())
        .collect();
    let strings = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let access = scaffold::ScaffoldAccess::from_args(&strings(public), &strings(roles))
        .map_err(|e| e.to_string())?;
    let shape =
        scaffold::EntityShape::default().with_owner((!owner.is_empty()).then(|| owner.to_string()));
    scaffold::run_scaffold_with_options(
        "Entrada",
        output,
        &fields,
        OverwritePolicy::Force,
        &access,
        &shape,
    )
    .map_err(|e| e.to_string())
}

#[test]
fn scaffold_refuses_an_owner_it_cannot_check_before_writing() {
    let (dir, output) = auth_project("owner_refusals");
    let manifest = read(&output, "puerto.toml");

    for (owner, public, expected) in [
        ("nada", &[][..], "nada"),
        ("titular", &[][..], "Uuid"),
        ("comprador_id", &["obtener_entrada"][..], "obtener_entrada"),
    ] {
        let err = scaffold_entrada(&output, owner, &[], public).unwrap_err();
        assert!(err.contains(expected), "{owner}: {err}");
        assert_eq!(read(&output, "puerto.toml"), manifest);
    }
    cleanup(&dir);

    let (dir, output) = (
        temp_dir("owner_no_auth"),
        temp_dir("owner_no_auth").join("owner-no-auth"),
    );
    cleanup(&dir);
    fs::create_dir_all(&dir).unwrap();
    new_project(
        Some("owner-no-auth".into()),
        NewOptions {
            no_db: true,
            no_web: true,
            no_portada: true,
            ..Default::default()
        },
        Some(dir.clone()),
    )
    .unwrap();
    let err = scaffold_entrada(&output, "comprador_id", &[], &[]).unwrap_err();
    assert!(err.contains("auth"), "{err}");
    cleanup(&dir);
}

/// 44.4: `--rol` on an owned entity lets the owner through too. In Radagast it was read as "only
/// the admin", and the owner could rewrite what the assistant had said.
#[test]
fn a_role_on_an_owned_entity_says_that_its_owner_passes_too() {
    let access = |block: &str| {
        let config: puerto_toml::PuertoConfig = toml::from_str(&format!(
            "[proyecto]\nnombre = \"app\"\nauth = \"oidc\"\n\n[[entidad]]\nnombre = \"Mensaje\"\n\
             casos_de_uso = [\"crear_mensaje\", \"listar_mensajes\", \"actualizar_mensaje\", \
             \"cerrar_mensaje\"]\ntransiciones = [\"cerrar\"]\n{block}\n\
             roles = {{ crear_mensaje = [\"admin\"], listar_mensajes = [\"admin\"], \
             actualizar_mensaje = [\"admin\", \"soporte\"] }}\n"
        ))
        .unwrap();
        crate::generators::auth::Access::in_config(&config, "Mensaje")
    };

    let owned = access("propietario = \"usuario_id\"");
    assert_eq!(
        owned.owner_note("actualizar_mensaje", "--solo-rol actualizar_mensaje"),
        Some(
            "actualizar_mensaje: su propietario o admin y soporte (solo admin y soporte: \
             --solo-rol actualizar_mensaje)"
                .into()
        )
    );
    assert_eq!(
        owned.owner_note("listar_mensajes", "--solo-rol listar_mensajes"),
        Some(
            "listar_mensajes: cada propietario lo suyo, y admin todo (solo admin: --solo-rol \
             listar_mensajes)"
                .into()
        )
    );
    // Only its role creates, and `cerrar` has none.
    assert_eq!(owned.owner_note("crear_mensaje", "--solo-rol"), None);
    assert_eq!(owned.owner_note("cerrar_mensaje", "--solo-rol"), None);

    let role_only = access("propietario = \"usuario_id\"\nsolo_rol = [\"actualizar_mensaje\"]");
    assert_eq!(
        role_only.owner_note("actualizar_mensaje", "--solo-rol"),
        None
    );
    assert_eq!(
        access("").owner_note("actualizar_mensaje", "--solo-rol"),
        None
    );
}
