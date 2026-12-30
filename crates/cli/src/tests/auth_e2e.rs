// Phase 16.8 end to end: a generated auth project's API as a real process. OIDC (`make test/auth`):
// the project's own realm imported into a throwaway Keycloak, tokens from `task auth:token` (its
// `dev-cli` client), `admin@` the caller with the role and `user@` the one without; the first call
// provisions one `users` row, later ones (a restart included) add none. Local (`make test/db`):
// register → login → `/me` → the account cycle (Fase 39: the links read from Mailpit) → logout, and
// the revoked token is refused.
use super::*;

use std::process::Command;

use super::compile_matrix::{AUTH_LOCAL, AUTH_OIDC_DB};
use super::mail_e2e::{address, mailpit, mailpit_messages};
use super::worker_e2e::{Project, build_scenario_project, free_port, http, http_as, wait_until};

const PRODUCT: &str = r#"{"name":"Desk lamp","sku":"LAMP-1","price":2500,"status":"Draft"}"#;

/// Whether `body` is the error `code` (`RespuestaError { codigo, mensaje }`).
fn is_error(body: &str, code: &str) -> bool {
    body.contains(&format!("\"codigo\":\"{code}\""))
}

fn database_url(project: &Project) -> String {
    project
        .env
        .iter()
        .find(|(k, _)| k == "DATABASE_URL")
        .map(|(_, v)| v.clone())
        .expect("no DATABASE_URL")
}

/// How many `users` rows the project's database holds.
fn users(project: &Project) -> i64 {
    let url = database_url(project);
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let pool = sqlx::PgPool::connect(&url).await.unwrap();
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM usuarios")
                .fetch_one(&pool)
                .await
                .unwrap();
            pool.close().await;
            count
        })
}

/// Starts the project's API on a free port and waits until it is ready.
fn start_api(
    project: &Project,
    binary: &str,
    log: &str,
    env: &[(&str, String)],
) -> (super::worker_e2e::Running, u16) {
    let port = free_port();
    let mut env = env.to_vec();
    env.push(("SERVICE_PORT", port.to_string()));
    let api = project.spawn(binary, &project.dir.join(log), &env);
    wait_until("the API to be ready", || {
        http(port, "GET", "/health/ready", "").is_some_and(|(s, _)| s == 200)
    });
    (api, port)
}

// ── OIDC ──────────────────────────────────────────────────────────────────

const OIDC_PROJECT: &str = "e2e-auth-oidc";

/// `curl` with `args`; its stdout.
fn curl(args: &[&str]) -> String {
    let out = Command::new("curl")
        .args(["-sS", "--fail-with-body"])
        .args(args)
        .output()
        .expect("curl not found");
    let body = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        out.status.success(),
        "curl {args:?}: {body}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    body
}

/// Imports the generated `keycloak/realm.json` into the test Keycloak, as the
/// project's `docker-compose.yml` does on its first start — replacing one an earlier run left.
fn import_realm(keycloak: &str, output: &Path) {
    let token = curl(&[
        &format!("{keycloak}/realms/master/protocol/openid-connect/token"),
        "-d",
        "grant_type=password",
        "-d",
        "client_id=admin-cli",
        "-d",
        "username=admin",
        "-d",
        "password=admin",
    ]);
    let token: serde_json::Value = serde_json::from_str(&token).unwrap();
    let bearer = format!(
        "Authorization: Bearer {}",
        token["access_token"].as_str().unwrap()
    );
    let _ = Command::new("curl")
        .args(["-s", "-X", "DELETE", "-H", &bearer])
        .arg(format!("{keycloak}/admin/realms/{OIDC_PROJECT}"))
        .output();
    let realm = output.join("keycloak/realm.json");
    curl(&[
        "-X",
        "POST",
        "-H",
        &bearer,
        "-H",
        "Content-Type: application/json",
        "--data-binary",
        &format!("@{}", realm.display()),
        &format!("{keycloak}/admin/realms"),
    ]);
}

/// `task auth:token -- <email>@…` in the project: what a developer runs. The shell's
/// `AUTH_ISSUER` wins over `.env`'s.
fn token(project: &Project, issuer: &str, email: &str) -> String {
    let out = task_command(&project.output)
        .args(["auth:token", "--"])
        .arg(format!("{email}@{OIDC_PROJECT}.localhost"))
        .env("AUTH_ISSUER", issuer)
        .output()
        .expect("task not found");
    assert!(
        out.status.success(),
        "task auth:token -- {email}@…: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    assert_eq!(token.split('.').count(), 3, "not a JWT: {token}");
    token
}

#[test]
#[ignore = "slow: needs Keycloak and Postgres — run via `make test/auth`"]
fn keycloak_oidc_project_refuses_without_token_or_role_and_provisions_each_caller_once() {
    let Some(keycloak) = std::env::var("PUERTO_TEST_KEYCLOAK_URL").ok() else {
        eprintln!("PUERTO_TEST_KEYCLOAK_URL not set — skipping (run `make test/auth`)");
        return;
    };
    let keycloak = keycloak.trim_end_matches('/').to_string();
    let issuer = format!("{keycloak}/realms/{OIDC_PROJECT}");
    let env = [
        ("AUTH_ISSUER", issuer.clone()),
        ("AUTH_AUDIENCE", "api".to_string()),
        ("AUTH_ROLES_CLAIM", "realm_access.roles".to_string()),
    ];
    let Some(project) = build_scenario_project(
        &AUTH_OIDC_DB,
        OIDC_PROJECT,
        "puerto_matrix_auth_oidc_e2e",
        &env,
        |_| {},
    ) else {
        eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/auth`)");
        return;
    };
    import_realm(&keycloak, &project.output);
    let admin = token(&project, &issuer, "admin");
    let user = token(&project, &issuer, "user");

    let (api, port) = start_api(&project, OIDC_PROJECT, "api.log", &[]);

    // No token: a public route answers, a protected one is 401.
    let (status, _) = http(port, "GET", "/api/productos", "").unwrap();
    assert_eq!(status, 200, "a public route needs no token");
    let (status, body) = http(port, "GET", "/api/pedidos", "").unwrap();
    assert_eq!(status, 401, "{body}");
    assert!(is_error(&body, "auth.no_autenticado"), "{body}");
    let (status, body) = http_as(port, "GET", "/api/pedidos", "", Some("not.a.token")).unwrap();
    assert_eq!(status, 401, "{body}");
    assert_eq!(users(&project), 0, "nobody signed in yet");

    // The first call provisions the caller; a second one does not add another row.
    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&admin)).unwrap();
    assert_eq!(status, 200, "{body}");
    assert!(
        body.contains(&format!("admin@{OIDC_PROJECT}.localhost")),
        "{body}"
    );
    assert!(
        body.contains("\"admin\""),
        "the role from the token: {body}"
    );
    assert_eq!(users(&project), 1);
    let (status, body) = http_as(port, "POST", "/api/productos", PRODUCT, Some(&admin)).unwrap();
    assert_eq!(status, 201, "admin holds `admin`: {body}");
    assert_eq!(users(&project), 1);

    // The role: `user@` holds none — 403 on a role-guarded route, 200 on a public one and on a
    // protected one that asks no role.
    let (status, body) = http_as(port, "POST", "/api/productos", PRODUCT, Some(&user)).unwrap();
    assert_eq!(status, 403, "{body}");
    assert!(is_error(&body, "auth.prohibido"), "{body}");
    let (status, _) = http_as(port, "GET", "/api/productos", "", Some(&user)).unwrap();
    assert_eq!(status, 200);
    assert_own_orders(port, &user);
    assert_eq!(users(&project), 2, "user@ provisioned on its first call");

    // A restarted API has no cache: it finds the rows instead of adding them.
    drop(api);
    let (api, port) = start_api(&project, OIDC_PROJECT, "api-restarted.log", &[]);
    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&admin)).unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(users(&project), 2);

    drop(api);
    cleanup(&project.dir);
}

// ── Local ─────────────────────────────────────────────────────────────────

const LOCAL_PROJECT: &str = "e2e-auth-local";

/// Pedido's list and detail are `admin`'s (27.8), and each Pedido is its buyer's (27.18): a caller
/// without the role is refused the list, creates one — owned by its own `id_usuario`, which the
/// OIDC provisioning sets too — and finds it in `/mis_pedidos`.
fn assert_own_orders(port: u16, token: &str) {
    let (status, body) = http_as(port, "GET", "/api/pedidos", "", Some(token)).unwrap();
    assert_eq!(status, 403, "the list asks for `admin`: {body}");
    let (status, body) = http_as(
        port,
        "POST",
        "/api/pedidos",
        r#"{"total":1200}"#,
        Some(token),
    )
    .unwrap();
    assert_eq!(status, 201, "{body}");
    let id = field(&body, "id");
    let (status, body) = http_as(port, "GET", "/api/mis_pedidos", "", Some(token)).unwrap();
    assert_eq!(status, 200, "{body}");
    assert!(body.contains(&id), "the caller's own order: {body}");
    let (status, body) =
        http_as(port, "GET", &format!("/api/pedidos/{id}"), "", Some(token)).unwrap();
    assert_eq!(status, 200, "its owner reads it without the role: {body}");
}

/// Fase 53: `ver_catalogo` as its author would write it; the other tools stay as generated.
fn write_catalogue_tool(output: &Path) {
    let path = output.join("presentacion/api/src/herramientas/ver_catalogo.rs");
    let src = fs::read_to_string(&path).unwrap();
    let unwritten =
        r#"Err("Esta herramienta está por escribir: díselo a la persona y no insistas.".into())"#;
    assert!(src.contains(unwritten), "{src}");
    let written = r#"let params = listar_productos::ParamsListarProductos { pagina: Default::default() };
        let pagina = self.listar_productos.ejecutar(params).await.map_err(|e| e.to_string())?;
        Ok(format!("{} productos", pagina.total))"#;
    fs::write(&path, src.replacen(unwritten, written, 1)).unwrap();
}

/// One call to `/api/mcp`: the status and the JSON-RPC answer.
fn mcp(port: u16, token: &str, method: &str, params: serde_json::Value) -> (u16, String) {
    let request =
        serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let out = Command::new("curl")
        .args([
            "-sS",
            "-w",
            "\n%{http_code}",
            "-H",
            "Content-Type: application/json",
        ])
        .args(["-H", "Accept: application/json, text/event-stream"])
        .args(["-H", "MCP-Protocol-Version: 2025-06-18"])
        .args(["-H", &format!("Authorization: Bearer {token}")])
        .args(["-d", &request.to_string()])
        .arg(format!("http://localhost:{port}/api/mcp"))
        .output()
        .expect("curl not found");
    let answer = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, status) = answer.rsplit_once('\n').expect("no status");
    (status.parse().unwrap(), body.to_string())
}

/// Fase 53, with `token` a session of someone without roles: a personal key opens the tools and
/// nothing else, each key and each role reaches its own, what they change is on record, and a
/// revoked key is out.
fn assert_personal_keys(port: u16, token: &str) {
    let create = |changes: bool| {
        let request = format!(r#"{{"nombre":"Portátil","puedeCambiar":{changes},"dias":30}}"#);
        let (status, body) = http_as(port, "POST", "/api/claves", &request, Some(token)).unwrap();
        assert_eq!(status, 201, "{body}");
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        (
            json["clave"]["id"].as_str().unwrap().to_string(),
            field(&body, "token"),
        )
    };
    let ((_, reads), (id, changes)) = (create(false), create(true));

    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&changes)).unwrap();
    assert_eq!(status, 401, "a key is not a session: {body}");
    let (status, body) = mcp(port, token, "tools/list", serde_json::json!({}));
    assert_eq!(status, 401, "nor a session a key: {body}");

    // The ones that ask for `admin` or `owner` are not there: they hold no role.
    let tools = |key: &str| -> Vec<String> {
        let (status, body) = mcp(port, key, "tools/list", serde_json::json!({}));
        assert_eq!(status, 200, "{body}");
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let tools = json["result"]["tools"].as_array().unwrap();
        tools
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(tools(&reads), ["ver_catalogo"]);
    assert_eq!(tools(&changes), ["publish_producto", "ver_catalogo"]);

    let call = |tool: &str| {
        mcp(
            port,
            &changes,
            "tools/call",
            serde_json::json!({ "name": tool, "arguments": {} }),
        )
    };
    let (status, body) = call("ver_catalogo");
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("0 productos"), "{body}");
    let (_, body) = call("publish_producto");
    assert!(body.contains("está por escribir"), "{body}");
    let (_, body) = call("borrar_un_pedido");
    assert!(
        !body.contains("está por escribir"),
        "it needs `admin`: {body}"
    );

    // Only what changes something is recorded.
    let (status, body) = http_as(port, "GET", "/api/claves/usos", "", Some(token)).unwrap();
    assert_eq!(status, 200, "{body}");
    let uses: serde_json::Value = serde_json::from_str(&body).unwrap();
    let recorded: Vec<_> = uses["elementos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| {
            (
                u["herramienta"].as_str().unwrap(),
                u["resultado"].as_str().unwrap(),
            )
        })
        .collect();
    assert!(recorded.contains(&("publish_producto", "error")), "{body}");
    assert!(
        !recorded.iter().any(|(tool, _)| *tool == "ver_catalogo"),
        "{body}"
    );

    let (status, body) = http_as(
        port,
        "DELETE",
        &format!("/api/claves/{id}"),
        "",
        Some(token),
    )
    .unwrap();
    assert_eq!(status, 204, "{body}");
    let (status, body) = mcp(port, &changes, "tools/list", serde_json::json!({}));
    assert_eq!(status, 401, "a revoked key: {body}");
    assert_eq!(tools(&reads), ["ver_catalogo"], "the other one still works");
}

/// The `"<field>":"<value>"` of a JSON body.
fn field(body: &str, name: &str) -> String {
    let json: serde_json::Value =
        serde_json::from_str(body).unwrap_or_else(|_| panic!("not JSON: {body}"));
    json[name]
        .as_str()
        .unwrap_or_else(|| panic!("no {name}: {body}"))
        .to_string()
}

/// The text of the message `id` Mailpit holds, over HTTP/1.0 so the body is never chunked.
fn mailpit_text(api_port: u16, id: &str) -> String {
    use std::io::{Read, Write};
    let mut stream =
        std::net::TcpStream::connect(("127.0.0.1", api_port)).expect("Mailpit is not up");
    write!(
        stream,
        "GET /api/v1/message/{id} HTTP/1.0\r\nHost: localhost\r\n\r\n"
    )
    .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let body = response.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    let json: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    json["Text"].as_str().unwrap_or_default().to_string()
}

/// The token of the newest link to `path` (`/verificar`, `/contrasena/nueva`) mailed to `to`.
fn mailed_token(api_port: u16, to: &str, path: &str) -> String {
    let marker = format!("{path}?token=");
    let mut token = String::new();
    wait_until(&format!("a link to {path} for {to}"), || {
        // Newest first: the first one that carries the link is the last one sent.
        let found = mailpit_messages(api_port)
            .iter()
            .filter(|m| {
                m["To"]
                    .as_array()
                    .is_some_and(|tos| tos.iter().any(|t| t["Address"] == to))
            })
            .map(|m| mailpit_text(api_port, m["ID"].as_str().unwrap_or_default()))
            .find_map(|text| {
                let (_, rest) = text.split_once(&marker)?;
                Some(rest.split_whitespace().next()?.to_string())
            });
        found.map(|t| token = t).is_some()
    });
    token
}

#[test]
#[ignore = "slow: needs Postgres — run via `make test/db`"]
fn postgres_local_auth_project_registers_signs_in_and_revokes_on_logout() {
    let (Some(smtp_url), Some((_, mailpit_api))) =
        (std::env::var("PUERTO_TEST_SMTP_URL").ok(), mailpit())
    else {
        eprintln!(
            "PUERTO_TEST_SMTP_URL / PUERTO_TEST_MAILPIT_API not set — skipping (run `make test/db`)"
        );
        return;
    };
    let Some(project) = build_scenario_project(
        &AUTH_LOCAL,
        LOCAL_PROJECT,
        "puerto_matrix_auth_local_e2e",
        &[],
        write_catalogue_tool,
    ) else {
        eprintln!("PUERTO_TEST_DATABASE_URL not set — skipping (run `make test/db`)");
        return;
    };
    let (api, port) = start_api(
        &project,
        LOCAL_PROJECT,
        "api.log",
        &[("SMTP_URL", smtp_url)],
    );
    // Mailpit keeps what earlier runs sent: an address of this run's own.
    let email = address("ada");

    // No token: a public route answers, a protected one is 401.
    let (status, _) = http(port, "GET", "/api/productos", "").unwrap();
    assert_eq!(status, 200);
    let (status, body) = http(port, "GET", "/api/pedidos", "").unwrap();
    assert_eq!(status, 401, "{body}");
    assert!(is_error(&body, "auth.no_autenticado"), "{body}");

    // Register, then sign in.
    let account = format!(
        r#"{{"email":"{}","contrasena":"correct horse battery","nombre":"Ada"}}"#,
        email.to_uppercase()
    );
    let (status, body) = http(port, "POST", "/api/auth/registro", &account).unwrap();
    assert_eq!(status, 201, "{body}");
    let (status, body) = http(port, "POST", "/api/auth/registro", &account).unwrap();
    assert_eq!(status, 409, "the email is taken: {body}");
    let login = |password: &str| {
        let body = format!(r#"{{"email":"{email}","contrasena":"{password}"}}"#);
        http(port, "POST", "/api/auth/login", &body).unwrap()
    };
    let (status, body) = login("not the password");
    assert_eq!(status, 401, "{body}");
    assert!(is_error(&body, "auth.credenciales_invalidas"), "{body}");
    let (status, body) = login("correct horse battery");
    assert_eq!(status, 200, "{body}");
    let token = field(&body, "token");

    // The session: `/me`, a protected route, and no role for a role-guarded one.
    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&token)).unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(field(&body, "email"), email);
    assert!(body.contains(r#""emailVerificado":false"#), "{body}");
    assert_own_orders(port, &token);
    let (status, body) = http_as(port, "POST", "/api/productos", PRODUCT, Some(&token)).unwrap();
    assert_eq!(status, 403, "{body}");
    assert!(is_error(&body, "auth.prohibido"), "{body}");
    assert_eq!(users(&project), 1);

    // Fase 39. Registering mailed the link that verifies the email; it works once.
    let verify = format!(
        r#"{{"token":"{}"}}"#,
        mailed_token(mailpit_api, &email, "/verificar")
    );
    let (status, body) = http(port, "POST", "/api/auth/verificacion/confirmar", &verify).unwrap();
    assert_eq!(status, 204, "{body}");
    let (status, body) = http(port, "POST", "/api/auth/verificacion/confirmar", &verify).unwrap();
    assert_eq!(status, 422, "a spent link: {body}");
    assert!(
        is_error(&body, "usuario.validacion.token_invalido"),
        "{body}"
    );
    let (_, body) = http_as(port, "GET", "/api/me", "", Some(&token)).unwrap();
    assert!(body.contains(r#""emailVerificado":true"#), "{body}");

    // A forgotten password: the same 204 with or without an account; the link resets it and
    // closes every session.
    for who in [email.as_str(), "nobody@e2e.test"] {
        let request = format!(r#"{{"email":"{who}"}}"#);
        let (status, body) = http(port, "POST", "/api/auth/restablecimiento", &request).unwrap();
        assert_eq!(status, 204, "{who}: {body}");
    }
    let reset = format!(
        r#"{{"token":"{}","contrasena":"a brand new secret"}}"#,
        mailed_token(mailpit_api, &email, "/contrasena/nueva")
    );
    let (status, body) =
        http(port, "POST", "/api/auth/restablecimiento/confirmar", &reset).unwrap();
    assert_eq!(status, 204, "{body}");
    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&token)).unwrap();
    assert_eq!(status, 401, "reset closes every session: {body}");
    assert_eq!(login("correct horse battery").0, 401);
    let (status, body) = login("a brand new secret");
    assert_eq!(status, 200, "{body}");
    let token = field(&body, "token");

    // Changing it knowing the current one answers a new session, and the old one is gone.
    let change = r#"{"actual":"a brand new secret","nueva":"another new secret"}"#;
    let (status, body) =
        http_as(port, "PUT", "/api/auth/contrasena", change, Some(&token)).unwrap();
    assert_eq!(status, 200, "{body}");
    let old = token;
    let token = field(&body, "token");
    assert_eq!(
        http_as(port, "GET", "/api/me", "", Some(&old)).unwrap().0,
        401
    );
    let wrong = r#"{"actual":"not the password","nueva":"another new secret"}"#;
    let (status, body) = http_as(port, "PUT", "/api/auth/contrasena", wrong, Some(&token)).unwrap();
    assert_eq!(status, 422, "{body}");
    assert!(
        is_error(&body, "usuario.validacion.contrasena_incorrecta"),
        "{body}"
    );

    // The profile: the name.
    let profile = r#"{"nombre":"  Ada Lovelace "}"#;
    let (status, body) = http_as(port, "PUT", "/api/auth/perfil", profile, Some(&token)).unwrap();
    assert_eq!(status, 200, "{body}");
    assert_eq!(field(&body, "nombre"), "Ada Lovelace");

    assert_personal_keys(port, &token);

    // Logout revokes the token it was called with.
    let (status, body) = http_as(port, "POST", "/api/auth/logout", "", Some(&token)).unwrap();
    assert_eq!(status, 204, "{body}");
    let (status, body) = http_as(port, "GET", "/api/me", "", Some(&token)).unwrap();
    assert_eq!(status, 401, "a revoked session: {body}");
    assert!(is_error(&body, "auth.no_autenticado"), "{body}");

    // 46.1: ten attempts on an email, and the right password no longer gets in.
    for attempt in 1..=10 {
        assert_eq!(login("not the password").0, 401, "attempt {attempt}");
    }
    let (status, body) = login("another new secret");
    assert_eq!(status, 429, "{body}");
    assert!(is_error(&body, "auth.demasiados_intentos"), "{body}");

    drop(api);
    cleanup(&project.dir);
}
