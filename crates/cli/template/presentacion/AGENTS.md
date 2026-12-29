# Presentación — notas para agentes de IA

Los binarios y su cableado (ADR-0023 § 7 de Puerto). Aquí no vive lógica de negocio: cada crate
es una raíz de composición.

## Estructura

```
presentacion/
├── cableado/                 # la raíz de composición; en su `Cargo.toml`, los crates de cada contexto y los tuyos
│   └── src/
│       ├── lib.rs            # GENERADO: por contexto, sus `Dependencias` (repositorio, unidad de trabajo, pool) y `construir`
│       └── <contexto>/casos.rs   # Tuyo: una función por caso de uso que construye su `Impl` con las `Dependencias`
├── api/                      # el binario HTTP (con el nombre del proyecto)
│   ├── src/
│   │   ├── main.rs           # `puerto_web::Config::from_env()` + `App::new(config).intentar_servir(…)` (no cambia)
│   │   ├── lib.rs            # `mod app; pub mod generado { pub mod bootstrap; }`
│   │   ├── app.rs            # Tuyo: `configurar(rutas)` — middleware y rutas extra
│   │   └── generado/bootstrap.rs   # GENERADO: la `Api<Entidad>` de cada contexto sobre `cableado` — no lo edites a mano
│   └── tests/recorridos.rs   # Tuyo: lo que hace una persona, por la API entera
└── worker/                   # con `eventos` o tareas programadas: el segundo proceso (con su propio AGENTS.md)
```

## Reglas críticas

- **El cableado se genera**: `puerto generar bootstrap` (y cada scaffold) reescribe
  `cableado/src/lib.rs` y `generado/bootstrap.rs` desde `puerto.toml` — nunca los edites a mano. Los
  mismos comandos añaden los crates de un contexto nuevo al `Cargo.toml` de `cableado` y al de `api`.
- **Cómo se construye cada caso de uso es tuyo**: `cableado/src/<contexto>/casos.rs`. Puerto lo
  escribe una vez y después solo añade al final la función de un caso de uso nuevo. Para darle a
  un caso de uso algo más (otro puerto, el repositorio de otro contexto con `dependencias.pool`):
  el campo en su `Impl` (y en `fn caso_de_uso`, donde lo construyen sus tests), el adaptador en
  `infra_<c>` y la línea en su función de `casos.rs`. El crate
  que pida esa línea lo añades tú a `cableado/Cargo.toml`: Puerto conserva lo que hay.
- **`cableado` no sabe de HTTP**: construye los casos de uso; `api` monta las rutas sobre ellos.
- **`Api<Entidad>` guarda puertos** — `Arc<dyn CrearProducto>`, nunca el `CrearProductoImpl`.
- **Contrato de errores**: todo cuerpo de error es `RespuestaError { codigo, mensaje }`, construido
  con `RespuestaError::from_codigo(…)`. `codigo` es el código legible por máquina
  (`producto.no_encontrado`). Validación del dominio (objetos valor inválidos incluidos) → `422`;
  no encontrado → `404`; duplicado → `409`; repositorio / desconocido → `500`. Poem responde por su
  cuenta `400` a un cuerpo mal formado. El mapeo lo hace `rest_<c>::errores::a_respuesta_error` de
  cada contexto.
- Tu middleware y tus rutas van en `api/src/app.rs`, que ningún generador toca.

## Salud y apagado

Los sirve el runtime de Puerto, `puerto-web`; `generado/bootstrap.rs` le pasa la comprobación de
disponibilidad.

- `GET /health` — vida: el proceso responde.
- `GET /health/ready` — disponibilidad: `503` hasta que responde cada dependencia (la base de
  datos, en un proyecto `--db`). Apunta aquí las comprobaciones de disponibilidad del orquestador,
  y las de vida a `/health`.
- Con SIGTERM / Ctrl-C el servidor deja de aceptar peticiones y termina las que tiene en curso,
  durante como mucho `puerto_web::app::PLAZO_APAGADO` (8 s).

## Configuración

`puerto_web::Config::from_env()` lee el entorno, después de `.env`: `SERVICE_PORT` (por defecto
`8080`), `CORS_ALLOWED_ORIGINS` (separados por comas; sin ninguno, vale cualquier origen),
`JSON_TAMANO_MAXIMO` (bytes, 2 MiB por defecto: un cuerpo JSON mayor es un `413
peticion.demasiado_grande` y no llega a tu ruta), `PUERTO_BANNER` (`false` oculta el banner) y
`WEB_DIR` (la carpeta de la web compilada, `web/dist` tras `bun run build`: la sirve en `/` en vez de
la Swagger UI, y toda ruta que no es un fichero es una pantalla; para desplegar con un solo proceso.
`CORS_ALLOWED_ORIGINS`, entonces, vacía o con el origen de la propia web: sin él, sus escrituras son
un 403). Un valor definido pero inválido detiene el servidor al arrancar.

## Patrón de un handler

En `contextos/<c>/rest/src/rutas.rs`:

```rust
#[oai(path = "/productos/:id", method = "get", tag = "ApiTags::Producto")]
async fn obtener(&self, id: Path<Uuid>) -> Result<Json<DtoProducto>, ErrorObtener> {
    let entidad = self
        .obtener_producto
        .ejecutar(ParamsObtenerProducto { id: IdProducto::from_uuid(id.0) })
        .await
        .map_err(a_respuesta_error)?;
    Ok(Json(DtoProducto::from_dominio(&entidad)))
}
```

`ErrorObtener` es de `puerto_web::respuestas`, que tiene uno por operación con los estados que
documenta; para un caso de uso propio sobre una entidad, `ErrorActualizar` los tiene todos.

Un caso de uso añadido con `puerto generar caso-de-uso` gana un campo en `Api<Entidad>`; exponlo
añadiendo un endpoint a `rutas.rs`, con un test de ruta por estado.
