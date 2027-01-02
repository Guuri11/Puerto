mod commands;
mod diagnostics;
mod generators;
mod history;
mod patchers;
mod puerto_toml;
mod runtime;
mod scaffold;
mod snippets;
mod tree;
mod tui;
mod validation;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use generators::format::format_after_generation;
use include_dir::{Dir, include_dir};
use std::path::PathBuf;

pub(crate) static TEMPLATE_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/template");

// ── CLI definition ────────────────────────────────────────────────────────────

// Macros, not consts: `concat!` only joins literals, and scaffold's long help is the table and its
// examples.
macro_rules! fields_help {
    () => {
        "Los campos, tras --:
  titulo:String                        String, i64, bool, f64, Uuid, DateTime o map
  sku:String!                          con `!` al final, único
  nota:opt:String                      opcional
  etiquetas:vec:String                 una lista
  nombre:Nombre:String                 un objeto valor sobre un primitivo
  apodo:Apodo:opt:String               un objeto valor opcional (o :vec:, una lista)
  estado:Estado:enum:Activo/Inactivo   un objeto valor enum
  email:Email:email                    un email: usuario@dominio.tld
  precio:Precio:dinero                 céntimos, nunca negativos
  email:Email                          un objeto valor compartido (puerto generar objeto-valor)
  cliente_id:ref:Cliente               una referencia a otra entidad (ref:opt:Cliente, opcional)
  etiquetas:vec:ref:Etiqueta           muchos a muchos
  foto:fichero                         un fichero, con su ruta (vec:fichero, una lista)"
    };
}

macro_rules! scaffold_examples {
    () => {
        "Ejemplos:
  puerto generar scaffold Producto -- nombre:String precio:Precio:dinero sku:String!
  puerto generar scaffold Pedido -- cliente_id:ref:Cliente estado:Estado:enum:Pendiente/Enviado
  puerto generar scaffold Jugador --orden=-puntos,nombre -- nombre:String puntos:i64"
    };
}

macro_rules! field_examples {
    () => {
        "Ejemplos:
  puerto generar campo Producto -- stock:i64 nota:opt:String
  puerto generar campo Pedido -- revisor_id:ref:opt:Cliente"
    };
}

#[derive(Parser)]
#[command(
    name = "puerto",
    version,
    about = "Puerto: framework full-stack DDD en Rust",
    after_help = "Ejemplos:
  puerto nuevo --nombre tienda --db --auth local
  puerto generar scaffold Producto -- nombre:String precio:Precio:dinero
  puerto validar
  puerto                     # dentro de un proyecto: la TUI"
)]
struct Cli {
    /// Without one, in a terminal inside a project: the TUI (Fase 35).
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Crea un proyecto Puerto nuevo
    #[command(name = "nuevo")]
    New {
        /// Nombre del proyecto (no lo pregunta)
        #[arg(value_name = "NOMBRE", long = "nombre")]
        name: Option<String>,
        /// Con base de datos (SQLx + Postgres) (no lo pregunta)
        #[arg(long, conflicts_with = "no_db")]
        db: bool,
        /// Sin base de datos, sin preguntar
        #[arg(long = "sin-db", conflicts_with = "db")]
        no_db: bool,
        /// Sin la entidad de demo Saludo (un proyecto vacío)
        #[arg(long = "sin-demo")]
        no_demo: bool,
        /// Sin el frontend web (`web/`: React + daisyUI sobre Bun)
        #[arg(long = "sin-web")]
        no_web: bool,
        /// Eventos de dominio (necesita --db): cada escritura registra un evento en un outbox, que
        /// sale por este transporte
        #[arg(value_name = "TRANSPORTE", long = "eventos", value_parser = ["db", "kafka"], conflicts_with = "no_db")]
        events: Option<String>,
        /// Auth: `oidc` comprueba los tokens de un proveedor OpenID Connect (Auth0, Keycloak;
        /// Keycloak corre en docker-compose.yml para desarrollo); `local` guarda las cuentas y las
        /// sesiones en la base de datos del proyecto (necesita --db)
        #[arg(value_name = "MODO", long, value_parser = ["oidc", "local"])]
        auth: Option<String>,
        /// Un SaaS con portada pública: la portada en `/` y la app debajo de --ruta-app (no lo
        /// pregunta)
        #[arg(long, conflicts_with_all = ["no_portada", "no_web"])]
        portada: bool,
        /// Sin portada: la app en `/`, sin preguntar
        #[arg(long = "sin-portada", conflicts_with = "portada")]
        no_portada: bool,
        /// Dónde va la app bajo la portada (por defecto /panel); implica --portada
        #[arg(value_name = "RUTA", long = "ruta-app", conflicts_with_all = ["no_portada", "no_web"])]
        app_path: Option<String>,
        /// Directorio donde se crea el proyecto (por defecto, el actual)
        #[arg(value_name = "DIRECTORIO", long = "destino")]
        destination: Option<PathBuf>,
    },
    /// Generadores de código para un proyecto Puerto que ya existe
    #[command(
        name = "generar",
        after_help = "Ejemplos:
  puerto generar scaffold Producto -- nombre:String precio:Precio:dinero
  puerto generar campo Producto -- stock:i64
  puerto generar caso-de-uso Producto publicar_producto
  puerto generar transicion Pedido cancelar --rol admin
  puerto generar --simular scaffold Pedido -- total:Total:dinero   # qué cambiaría, sin escribir

La sintaxis de los campos: puerto generar scaffold --help"
    )]
    Generate {
        /// Ejecuta el comando sobre una copia del proyecto y dice qué cambiaría (+ nuevo, ~
        /// cambiado, - borrado), sin escribir nada
        #[arg(long = "simular", global = true)]
        simulate: bool,
        #[command(subcommand)]
        action: Box<GenerateAction>,
    },
    /// Deshace el último `puerto generar …` (su ficha de .puerto/historial), sin pisar lo que
    /// cambiaste después: fusión a tres bandas, como `generar campo`. Otra vez, el anterior
    #[command(
        name = "deshacer",
        after_help = "Ejemplos:
  puerto generar scaffold Producto -- nombre:String
  puerto deshacer            # el proyecto, como antes del scaffold"
    )]
    Undo {
        /// Si algo no se puede fusionar, deshace el resto: deja marcas de conflicto en los que
        /// chocan y no borra los ficheros que creó y cambiaste
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Valida puerto.toml (tipos de los campos, nombres, coherencia con el código) y que nadie
    /// cambió a mano un fichero generado
    #[command(name = "validar")]
    Validate {
        /// El informe en JSON en stdout ({"valido", "entidades", "errores", "avisos"}), para un
        /// agente; sale con error si no es válido
        #[arg(long)]
        json: bool,
    },
    /// Lista las entidades y los casos de uso de puerto.toml
    #[command(name = "listar")]
    List,
    /// Lo que hay que hacer para subir el proyecto a la versión de esta CLI: los pasos y la guía de
    /// migración de cada versión, para el agente (la skill actualizar-puerto). No toca código
    #[command(name = "actualizar")]
    Update,
    /// Imprime el script de autocompletado de la shell
    Completions {
        /// La shell (bash, zsh, fish, powershell)
        shell: Shell,
    },
}

#[derive(Subcommand)]
enum GenerateAction {
    /// Todas las capas DDD de una entidad nueva (la base de datos sale de puerto.toml)
    #[command(
        after_help = scaffold_examples!(),
        after_long_help = concat!(fields_help!(), "\n\n", scaffold_examples!())
    )]
    Scaffold {
        /// Nombre de la entidad en PascalCase (p. ej. Producto, LineaPedido)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Sobrescribe una entidad ya generada, y pierde lo cambiado a mano en sus ficheros
        #[arg(long = "forzar")]
        force: bool,
        /// Proyectos con auth: los casos de uso cuyas rutas no piden token, separados por comas
        /// (p. ej. listar_productos,obtener_producto). Las demás rutas reciben `auth: BearerAuth`
        #[arg(value_name = "CASOS_DE_USO", long = "publico", value_delimiter = ',')]
        public: Vec<String>,
        /// Proyectos con auth: el rol que exige una ruta, caso_de_uso=rol, separados por comas
        /// (p. ej. crear_producto=admin,borrar_producto=admin): `#[requiere_rol]` en el handler
        #[arg(value_name = "CASO=ROL", long = "rol", value_delimiter = ',')]
        role: Vec<String>,
        /// Un único sobre varios campos, separados por comas (p. ej. jugador_id,partido_id): un
        /// índice único parcial en Postgres, que también comprueba el repositorio en memoria. Se
        /// puede repetir
        #[arg(value_name = "CAMPOS", long = "unico")]
        unique: Vec<String>,
        /// El orden de la lista, separado por comas, con `-` para descendente (p. ej.
        /// --orden=-puntos,nombre). Lo que no tiene valor va al final; después, lo más nuevo primero
        #[arg(
            value_name = "CAMPOS",
            long = "orden",
            value_delimiter = ',',
            allow_hyphen_values = true
        )]
        order: Vec<String>,
        /// Proyectos con auth: los campos que las rutas públicas solo dan a quien tiene sesión,
        /// separados por comas (p. ej. email,telefono). Solo campos de texto
        #[arg(value_name = "CAMPOS", long = "privado", value_delimiter = ',')]
        private: Vec<String>,
        /// Lo que pone `crear` en vez de pedirlo, separado por comas (p. ej. estado=Pendiente): una
        /// variante o un valor de su tipo. Actualizar sí lo cambia
        #[arg(
            value_name = "CAMPO=VALOR",
            long = "por-defecto",
            value_delimiter = ','
        )]
        defaults: Vec<String>,
        /// Los campos que ni crear ni actualizar piden, separados por comas: un String único que
        /// inventa el dominio (p. ej. codigo: `<Entidad>::generar_<campo>()`, en
        /// dominio/src/generados.rs) o, con --por-defecto, lo que solo cambian sus métodos (estado)
        #[arg(value_name = "CAMPOS", long = "generado", value_delimiter = ',')]
        generated: Vec<String>,
        /// Proyectos con auth: el campo Uuid de quien es cada fila (p. ej. comprador_id). Lo pone
        /// crear; obtener, actualizar y borrar solo dejan pasar a su propietario o a quien tiene el
        /// rol de la ruta, y listar le da a cada uno sus filas (todas, a quien tiene su rol)
        #[arg(value_name = "CAMPO", long = "propietario")]
        owner: Option<String>,
        /// Proyectos con auth, con --propietario: los casos de uso que solo alcanza su rol (--rol),
        /// separados por comas (p. ej. actualizar_entrada); su propietario no pasa
        #[arg(value_name = "CASOS_DE_USO", long = "solo-rol", value_delimiter = ',')]
        role_only: Vec<String>,
        /// El valor válido que usan los tests de un campo con objeto valor local, separados por
        /// comas (p. ej. cantidad=3): en vez de "example" o 42, uno que cumple su regla
        #[arg(value_name = "CAMPO=VALOR", long = "ejemplo", value_delimiter = ',')]
        examples: Vec<String>,
        /// Lo que se lee de una variante de un enum, campo.Variante=texto (p. ej. --textos
        /// 'estado.AlaVenta=A la venta'). Se puede repetir
        #[arg(value_name = "CAMPO.VARIANTE=TEXTO", long = "textos")]
        texts: Vec<String>,
        /// Los casos de uso que no genera, separados por comas: crear, actualizar o borrar (p. ej.
        /// --sin actualizar,borrar), ni sus rutas ni lo suyo en las pantallas. Un re-scaffold no los
        /// devuelve
        #[arg(value_name = "CASOS", long = "sin", value_delimiter = ',')]
        left_out: Vec<String>,
        /// El contexto que comparte con otras entidades, en snake_case (p. ej. pedido, para
        /// LineaPedido): su código va en un módulo de los crates de ese contexto. Sin él, la
        /// entidad tiene los suyos. Un re-scaffold la deja donde está
        #[arg(value_name = "CONTEXTO", long = "contexto")]
        context: Option<String>,
        /// Los campos, tras -- (p. ej. -- titulo:String precio:i64! nota:opt:String). La sintaxis
        /// entera, al final de --help
        #[arg(value_name = "CAMPOS", raw = true)]
        fields: Vec<String>,
    },
    /// Añade campos a una entidad que ya tiene código, sin pisar lo que escribiste en sus ficheros
    /// (con --db, también su migración)
    #[command(
        name = "campo",
        after_help = field_examples!(),
        after_long_help = concat!(fields_help!(), "\n\n", field_examples!())
    )]
    Field {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Los campos, tras --, con la sintaxis de `generar scaffold` (p. ej. -- stock:i64
        /// nota:opt:String)
        #[arg(value_name = "CAMPOS", raw = true)]
        fields: Vec<String>,
        /// Los campos, nuevos o de los que ya tiene, que ni crear ni actualizar piden, separados por
        /// comas: con --por-defecto, solo los cambian los métodos de la entidad (p. ej. estado);
        /// sin él, un String único que inventa el dominio
        #[arg(value_name = "CAMPOS", long = "generado", value_delimiter = ',')]
        generated: Vec<String>,
        /// El valor que crear pone a un campo, nuevo o de los que ya tiene, sin que la petición lo
        /// pida (p. ej. estado=Borrador), separados por comas; actualizar sí lo cambia
        #[arg(
            value_name = "CAMPO=VALOR",
            long = "por-defecto",
            value_delimiter = ','
        )]
        defaults: Vec<String>,
    },
    /// Añade un caso de uso a una entidad que ya existe
    #[command(name = "caso-de-uso")]
    UseCase {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "ENTIDAD")]
        entity: String,
        /// La acción del caso de uso en snake_case (p. ej. publicar_producto)
        #[arg(value_name = "ACCION")]
        action: String,
        /// Sin ruta: lo llama el worker u otro caso de uso. Sus params no llevan actor y
        /// Api<Entidad> no gana su campo
        #[arg(long = "interno")]
        internal: bool,
    },
    /// Añade una transición de estado a una entidad CRUD: su método en el dominio, su caso de uso,
    /// su ruta POST /<plural>/{id}/<verbo> y, con pantallas, su botón en el detalle
    #[command(
        name = "transicion",
        after_help = "Ejemplos:
  puerto generar transicion Pedido cancelar
  puerto generar transicion Pedido enviar --evento pedido_enviado --rol almacen
  puerto generar transicion Pedido caducar --interno      # la llama el worker"
    )]
    Transition {
        /// Nombre de la entidad en PascalCase (p. ej. Concierto)
        #[arg(value_name = "ENTIDAD")]
        entity: String,
        /// El verbo en snake_case e infinitivo (p. ej. cancelar): el método, y el caso de uso
        /// <verbo>_<entidad>
        #[arg(value_name = "VERBO")]
        verb: String,
        /// Proyectos creados con --eventos: el evento propio que emite (p. ej. concierto_cancelado);
        /// sin él, <entidad>_actualizado
        #[arg(value_name = "EVENTO", long = "evento")]
        event: Option<String>,
        /// Proyectos con auth: los roles que exige su ruta, separados por comas (p. ej. admin)
        #[arg(value_name = "ROLES", long = "rol", value_delimiter = ',')]
        roles: Vec<String>,
        /// Sin ruta ni botón: la llama el worker. Su caso de uso no lleva actor
        #[arg(long = "interno")]
        internal: bool,
        /// Proyectos con auth, entidades con propietario: solo la hace quien tiene su --rol; el
        /// propietario no pasa
        #[arg(long = "solo-rol", requires = "roles")]
        role_only: bool,
    },
    /// Declara un objeto valor compartido en puerto.toml (lo pueden usar varias entidades)
    #[command(
        name = "objeto-valor",
        after_help = "Ejemplos:
  puerto generar objeto-valor Email email
  puerto generar objeto-valor Precio dinero
  puerto generar objeto-valor Codigo String --ejemplo ABC-123
  puerto generar objeto-valor Direccion -- calle:String ciudad:String cp:opt:String"
    )]
    ValueObject {
        /// Nombre del objeto valor en PascalCase (p. ej. Email, Dinero)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// El tipo primitivo interno: String, i64, bool, f64, Uuid, DateTime. Sin él, sus campos
        /// tras --
        #[arg(value_name = "TIPO", required_unless_present = "fields")]
        inner_type: Option<String>,
        /// Un valor válido (String, i64, f64 o bool) que usan los tests de sus campos en vez de
        /// "example": p. ej. ana@ejemplo.es para un Email con regla de formato
        #[arg(value_name = "VALOR", long = "ejemplo")]
        example: Option<String>,
        /// Un objeto valor compuesto, en vez de un tipo: sus campos tras --, una columna cada uno
        /// (p. ej. -- calle:String ciudad:String cp:String). Primitivos y opt:<tipo>
        #[arg(value_name = "CAMPOS", raw = true, conflicts_with = "inner_type")]
        fields: Vec<String>,
    },
    /// Declara un evento de dominio propio de una entidad CRUD y regenera su eventos.rs
    /// (proyectos creados con --eventos)
    #[command(name = "evento")]
    Event {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "ENTIDAD")]
        entity: String,
        /// El tipo de evento en snake_case y en participio (p. ej. producto_publicado)
        #[arg(value_name = "NOMBRE")]
        name: String,
    },
    /// Añade un consumidor al worker: un manejador de eventos, sus tests y su entrada en el
    /// registro (proyectos creados con --eventos)
    #[command(name = "consumidor")]
    Consumer {
        /// Nombre del consumidor en snake_case (p. ej. avisar_producto_nuevo)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Los tipos de evento que maneja, separados por comas (p. ej. producto_creado,producto_publicado)
        #[arg(
            value_name = "EVENTOS",
            long = "tras",
            value_delimiter = ',',
            required = true
        )]
        on: Vec<String>,
        /// Los casos de uso que llama, separados por comas (p. ej. obtener_concierto,listar_entradas):
        /// un campo cada uno, que `construir` saca de `cableado`, y un doble en sus tests
        #[arg(value_name = "CASOS_DE_USO", long = "usa", value_delimiter = ',')]
        uses: Vec<String>,
    },
    /// Añade una tarea programada al worker: su fichero, su test y su entrada en el registro. Cada
    /// disparo lo ejecuta una sola réplica; uno perdido no se recupera y uno que falla no se
    /// reintenta. En un proyecto --db sin eventos, la primera escribe el worker
    #[command(name = "tarea-programada")]
    ScheduledTask {
        /// Nombre de la tarea en snake_case (p. ej. recordar_pedidos)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Cuándo se ejecuta: un cron de 5 campos, minuto hora día mes día-de-la-semana
        /// (p. ej. "0 9 * * 1-5", a las 9 de lunes a viernes; "*/15 * * * *", cada 15 minutos)
        #[arg(value_name = "EXPR", long = "cron", required = true)]
        cron: String,
        /// La zona en la que se lee el cron, un nombre IANA (p. ej. Europe/Madrid). Sin ella, UTC
        #[arg(value_name = "ZONA", long = "zona")]
        zone: Option<String>,
        /// Los casos de uso que llama, separados por comas (p. ej. listar_pedidos): un campo cada
        /// uno, que `construir` saca de `cableado`, y un doble en su test
        #[arg(value_name = "CASOS_DE_USO", long = "usa", value_delimiter = ',')]
        uses: Vec<String>,
    },
    /// Añade la bandeja de notificaciones de cada usuario: GET/POST/DELETE /notificaciones, su
    /// migración y, con web, la campana de la cabecera y la página /notificaciones. Un consumidor del
    /// worker notifica con NotificacionesPostgres (proyectos con auth y eventos)
    #[command(name = "notificaciones")]
    Notifications,
    /// Deja una notificación en la bandeja de un usuario tras unos eventos: el consumidor
    /// notificar_<nombre> del worker, una vez por evento. La primera instala la bandeja si falta
    /// (proyectos con auth y eventos)
    #[command(name = "notificacion")]
    Notification {
        /// Nombre de la notificación en snake_case: su tipo en la bandeja (p. ej. pedido_enviado)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Los tipos de evento tras los que se notifica, separados por comas (p. ej. pedido_actualizado)
        #[arg(
            value_name = "EVENTOS",
            long = "tras",
            value_delimiter = ',',
            required = true
        )]
        on: Vec<String>,
        /// El usuario a quien va: el propietario de la entidad o un campo ref:Usuario obligatorio
        /// de su snapshot (p. ej. comprador_id)
        #[arg(value_name = "CAMPO", long = "para", required = true)]
        to: String,
    },
    /// Añade un correo: su puerto, su implementación con plantillas y las plantillas (asunto.txt,
    /// cuerpo.html, cuerpo.txt). El primero añade además Mailpit, y SMTP_URL / MAIL_FROM a .env
    #[command(name = "correo")]
    Mail {
        /// Nombre del correo en snake_case (p. ej. bienvenida, pedido_enviado)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Proyectos creados con --eventos: el worker envía el correo tras estos tipos de evento,
        /// separados por comas (p. ej. cliente_creado). Sus campos salen de los snapshots
        #[arg(value_name = "EVENTOS", long = "tras", value_delimiter = ',')]
        on: Vec<String>,
        /// Con --tras: el campo String del snapshot que guarda el destinatario (p. ej. email)
        #[arg(value_name = "CAMPO", long = "para")]
        to: Option<String>,
        /// Los valores que muestra su texto, tras --: nombre:String plazas:i64 plan:opt:String.
        /// Solo primitivos y opt:<tipo>; el destinatario `para` siempre está. Sin campos: nombre:String
        #[arg(value_name = "CAMPOS", raw = true)]
        fields: Vec<String>,
    },
    /// Añade una herramienta: algo que Claude Code, o cualquier cliente de MCP, puede hacer en la app en
    /// nombre de alguien, con una de sus claves personales. Su fichero, su test y su entrada en
    /// /api/mcp, con los roles de las rutas de sus casos de uso. La primera trae las claves: su migración
    /// y /api/claves (proyectos con --auth local)
    #[command(name = "herramienta")]
    Tool {
        /// Nombre de la herramienta en snake_case, una tarea entera (p. ej. completar_tarea)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Los casos de uso a los que llama, separados por comas (p. ej.
        /// listar_mis_tareas,actualizar_tarea). Se guardan: de ellos salen los roles que pide
        #[arg(
            value_name = "CASOS_DE_USO",
            long = "usa",
            value_delimiter = ',',
            required = true
        )]
        uses: Vec<String>,
        /// Lo que hace con los datos. Sin decirlo: leer si todos son obtener_* o listar_*, confirmar si
        /// alguno es borrar_*, y si no, cambiar
        #[arg(value_name = "EFECTO", long = "efecto")]
        effect: Option<crate::puerto_toml::Effect>,
    },
    /// Solo la capa de dominio de una entidad nueva (empezar por el dominio)
    #[command(name = "dominio", after_long_help = fields_help!())]
    Domain {
        /// Nombre de la entidad en PascalCase (p. ej. Producto, LineaPedido)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Un único sobre varios campos, separados por comas (p. ej. jugador_id,partido_id). Se
        /// puede repetir
        #[arg(value_name = "CAMPOS", long = "unico")]
        unique: Vec<String>,
        /// El orden de la lista, separado por comas, con `-` para descendente (p. ej.
        /// --orden=-puntos,nombre). Lo que no tiene valor va al final; después, lo más nuevo primero
        #[arg(
            value_name = "CAMPOS",
            long = "orden",
            value_delimiter = ',',
            allow_hyphen_values = true
        )]
        order: Vec<String>,
        /// Proyectos con auth: los campos que las rutas públicas solo dan a quien tiene sesión,
        /// separados por comas (p. ej. email,telefono). Solo campos de texto
        #[arg(value_name = "CAMPOS", long = "privado", value_delimiter = ',')]
        private: Vec<String>,
        /// Lo que pone `crear` en vez de pedirlo, separado por comas (p. ej. estado=Pendiente): una
        /// variante o un valor de su tipo. Actualizar sí lo cambia
        #[arg(
            value_name = "CAMPO=VALOR",
            long = "por-defecto",
            value_delimiter = ','
        )]
        defaults: Vec<String>,
        /// Los campos que ni crear ni actualizar piden, separados por comas: un String único que
        /// inventa el dominio (p. ej. codigo: `<Entidad>::generar_<campo>()`, en
        /// dominio/src/generados.rs) o, con --por-defecto, lo que solo cambian sus métodos (estado)
        #[arg(value_name = "CAMPOS", long = "generado", value_delimiter = ',')]
        generated: Vec<String>,
        /// Proyectos con auth: el campo Uuid de quien es cada fila (p. ej. comprador_id). Lo pone
        /// crear; obtener, actualizar y borrar solo dejan pasar a su propietario o a quien tiene el
        /// rol de la ruta, y listar le da a cada uno sus filas (todas, a quien tiene su rol)
        #[arg(value_name = "CAMPO", long = "propietario")]
        owner: Option<String>,
        /// El contexto que comparte con otras entidades, en snake_case (p. ej. pedido, para
        /// LineaPedido): su código va en un módulo de los crates de ese contexto. Sin él, la
        /// entidad tiene los suyos
        #[arg(value_name = "CONTEXTO", long = "contexto")]
        context: Option<String>,
        /// Los campos, tras --. La misma sintaxis que `generar scaffold`. Se escriben en
        /// puerto.toml, así que `generar aplicacion/repositorio/presentacion` los ven.
        #[arg(value_name = "CAMPOS", raw = true)]
        fields: Vec<String>,
    },
    /// Solo la capa de aplicación de una entidad que ya existe
    #[command(name = "aplicacion")]
    Application {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Sobrescribe los ficheros de la capa que ya existen, y pierde lo cambiado a mano
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Solo la capa del repositorio (infraestructura) de una entidad que ya existe
    #[command(name = "repositorio")]
    Repository {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Sobrescribe los ficheros de la capa que ya existen, y pierde lo cambiado a mano
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Solo la capa de presentación de una entidad que ya existe (regenera bootstrap.rs)
    #[command(name = "presentacion")]
    Presentation {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Sobrescribe los ficheros de la capa que ya existen, y pierde lo cambiado a mano
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Solo las pantallas web de una entidad CRUD que ya existe (proyectos con web; regenera
    /// web/src/generado/)
    Web {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
        /// Sobrescribe los ficheros web de la entidad, y pierde lo cambiado a mano
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Instala un bloque del escaparate (https://puerto-rs.vercel.app/bloques): otra variante de una
    /// pantalla, una sección o un tema de web/. Sin argumento, lista el catálogo
    #[command(name = "web-bloque")]
    WebBlock {
        /// El bloque, `<hueco>/<variante>` (p. ej. marco/superior)
        #[arg(value_name = "BLOQUE")]
        id: Option<String>,
        /// La entidad que enseña un bloque del escaparate (p. ej. Concierto): una con la lista
        /// pública
        #[arg(value_name = "ENTIDAD")]
        entity: Option<String>,
        /// Sobrescribe el fichero del hueco, y pierde lo cambiado a mano
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Crea una migración SQLx nueva
    #[command(name = "migracion")]
    Migration {
        /// Nombre de la migración en snake_case (p. ej. anadir_stock_a_productos)
        #[arg(value_name = "NOMBRE")]
        name: String,
    },
    /// Hace que guardar una entidad que otro cambió desde que se leyó sea un conflicto (409) y no la
    /// pise: en una de antes de la 0.37 (las nuevas ya lo hacen), sin tocar lo que escribiste
    #[command(name = "bloqueo-optimista")]
    OptimisticLock {
        /// Nombre de la entidad en PascalCase (p. ej. Producto)
        #[arg(value_name = "NOMBRE")]
        name: String,
    },
    /// Lleva el ciclo de la cuenta local (restablecer y cambiar la contraseña, verificar el email,
    /// el perfil) a un proyecto --auth local de antes de la 0.34: su migración, sus casos de uso,
    /// sus correos y su web. Lo hace sobre una copia y lista los ficheros tuyos que cambiaría;
    /// `puerto deshacer` lo revierte
    #[command(name = "ciclo-cuenta")]
    AccountCycle {
        /// Sobrescribe sin preguntar los ficheros que ya existen y cambian (los tuyos que
        /// escribió Puerto: registrar_usuario.rs, rest/src/auth/, web/src/auth/…)
        #[arg(long = "forzar")]
        force: bool,
    },
    /// Regenera el cableado (presentacion/cableado, presentacion/api/src/generado/bootstrap.rs)
    /// desde puerto.toml
    Bootstrap {
        /// Lo escribe aunque puerto.toml declare entidades cuyo código no está en disco
        #[arg(long = "permitir-faltantes")]
        allow_missing: bool,
    },
    /// Escribe los snippets de tu editor (.zed/snippets/ o .vscode/puerto*.code-snippets)
    Snippets {
        /// Tu editor. Los de vscode los carga también nvim, con LuaSnip
        #[arg(value_name = "zed|vscode", long, hide_possible_values = true)]
        ide: snippets::Ide,
    },
}

// ── Shared CLI plumbing ───────────────────────────────────────────────────────

/// Parse the trailing `-- name:Type …` arguments into validated `Field`s.
///
/// Shared by `generar scaffold` and `generar dominio` so the two cannot drift: parse, resolve
/// shared-VO type inference against puerto.toml, then type-check against the registry.
fn parse_cli_fields(
    cwd: &std::path::Path,
    raw: &[String],
) -> Result<Vec<puerto_toml::Field>, Box<dyn std::error::Error>> {
    let mut parsed: Vec<puerto_toml::Field> = raw
        .iter()
        .map(|s| puerto_toml::parse_field_arg(s))
        .collect::<Result<_, _>>()?;

    let config = puerto_toml::read(cwd).ok();
    if let Some(config) = &config {
        parsed = puerto_toml::apply_shared_vo_inference(parsed, &config.value_object);
    }
    let shared: Vec<&str> = config
        .iter()
        .flat_map(|c| &c.value_object)
        .map(|vo| vo.name.as_str())
        .collect();
    for (arg, field) in raw.iter().zip(&parsed) {
        puerto_toml::check_field_type(arg, field, &shared)?;
    }
    generators::types::validate_fields(&parsed)?;
    validation::validate_unique_field_names(&parsed)?;
    Ok(parsed)
}

// ── Entry point ───────────────────────────────────────────────────────────────

/// clap's own text, the fixed pieces of its help and its errors, in the order they are replaced: a
/// phrase that contains another goes first.
const CLAP_EN_CASTELLANO: &[(&str, &str)] = &[
    ("Usage:", "Uso:"),
    ("Commands:", "Comandos:"),
    ("Arguments:", "Argumentos:"),
    ("Options:", "Opciones:"),
    ("[OPTIONS]", "[OPCIONES]"),
    ("<COMMAND>", "<COMANDO>"),
    ("[COMMAND]", "[COMANDO]"),
    ("[possible values: ", "[valores posibles: "),
    ("[subcommands: ", "[subcomandos: "),
    (
        "Print this message or the help of the given subcommand(s)",
        "Muestra esta ayuda o la de los subcomandos dados",
    ),
    (
        "Print help (see more with '--help')",
        "Muestra la ayuda (más con '--help')",
    ),
    (
        "Print help (see a summary with '-h')",
        "Muestra la ayuda (un resumen con '-h')",
    ),
    ("Print help", "Muestra la ayuda"),
    ("Print version", "Muestra la versión"),
    (
        "' cannot be used multiple times",
        "' no se puede usar varias veces",
    ),
    ("' cannot be used with", "' no se puede usar con"),
    ("the argument '", "el argumento '"),
    ("the subcommand '", "el subcomando '"),
    (
        " one or more of the other specified arguments",
        " uno o más de los otros argumentos",
    ),
    (
        "equal sign is needed when assigning values to '",
        "hace falta un signo igual para dar valores a '",
    ),
    ("a value is required for '", "hace falta un valor para '"),
    ("' but none was supplied", "', y no se ha dado ninguno"),
    ("invalid value '", "valor inválido '"),
    ("unexpected value '", "valor inesperado '"),
    ("' found; no more were expected", "'; no se esperaban más"),
    ("unexpected argument '", "argumento inesperado '"),
    ("unrecognized subcommand '", "subcomando desconocido '"),
    ("' for '", "' para '"),
    ("' found", "'"),
    (
        "the following required arguments were not provided:",
        "faltan estos argumentos obligatorios:",
    ),
    (
        "' requires a subcommand but one was not provided",
        "' necesita un subcomando, y no se ha dado ninguno",
    ),
    (
        " a similar argument exists: ",
        " hay un argumento parecido: ",
    ),
    (
        " a similar subcommand exists: ",
        " hay un subcomando parecido: ",
    ),
    (" a similar value exists: ", " hay un valor parecido: "),
    (
        " some similar arguments exist: ",
        " hay argumentos parecidos: ",
    ),
    (
        " some similar subcommands exist: ",
        " hay subcomandos parecidos: ",
    ),
    (" some similar values exist: ", " hay valores parecidos: "),
    ("to pass '", "para pasar '"),
    ("' as a value, use '", "' como valor, usa '"),
    ("tip:", "consejo:"),
    (
        "For more information, try '",
        "Para más información, prueba '",
    ),
];

/// `text` with clap's fixed English pieces replaced. Anything it does not know stays as it was.
fn clap_en_castellano(text: &str) -> String {
    CLAP_EN_CASTELLANO
        .iter()
        .fold(text.to_string(), |text, (en, es)| text.replace(en, es))
}

/// What `Error::exit` does — help and version to stdout, errors to stderr, colours only on a
/// terminal — with the text in Spanish.
fn exit_with(e: clap::Error) -> ! {
    use std::io::IsTerminal;
    let to_stderr = e.use_stderr();
    let terminal = if to_stderr {
        std::io::stderr().is_terminal()
    } else {
        std::io::stdout().is_terminal()
    };
    let rendered = e.render();
    let text = if terminal {
        rendered.ansi().to_string()
    } else {
        rendered.to_string()
    };
    let text = clap_en_castellano(&text);
    if to_stderr {
        eprint!("{text}");
    } else {
        print!("{text}");
    }
    std::process::exit(e.exit_code());
}

fn main() {
    let cli = Cli::try_parse().unwrap_or_else(|e| exit_with(e));
    let result = match cli.command {
        Some(command) => run(command),
        None => explore(),
    };
    if let Err(e) = result {
        eprintln!(
            "{}",
            diagnostics::paint("error", &e.to_string(), diagnostics::use_color())
        );
        std::process::exit(1);
    }
}

/// `puerto` alone: the TUI in a terminal inside a project; the help anywhere else.
fn explore() -> Result<(), Box<dyn std::error::Error>> {
    use std::io::IsTerminal;
    let cwd = std::env::current_dir()?;
    let terminal = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if terminal && cwd.join("puerto.toml").is_file() {
        return tui::run(&cwd);
    }
    print!(
        "{}",
        clap_en_castellano(&Cli::command().render_help().to_string())
    );
    Ok(())
}

fn run(command: Commands) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        Commands::New {
            name,
            db,
            no_db,
            no_demo,
            no_web,
            events,
            auth,
            portada,
            no_portada,
            app_path,
            destination,
        } => {
            let options = commands::new::NewOptions {
                db,
                no_db,
                no_demo,
                no_web,
                events,
                auth,
                portada,
                no_portada,
                app_path,
            };
            // 36.6: what to run after its migrations goes in the next steps, once.
            generators::migration::skip_schema_hint();
            commands::new::new_project(name, options, destination).map(|path| {
                format_after_generation(&path);
                let project_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                let web = path.join("web").is_dir();
                println!("├── nucleo/          (objetos valor compartidos)");
                println!("├── contextos/       (un crate por contexto y capa)");
                println!("├── presentacion/    (los binarios y su cableado)");
                if web {
                    println!("├── web/             (el frontend React)");
                }
                println!("└── Cargo.toml");
                println!("✓ Proyecto '{project_name}' creado.\n");
                println!("Siguientes pasos:");
                println!("  cd {project_name}");
                println!("  devenv shell       # las herramientas (o `direnv allow`, una vez)");
                if crate::puerto_toml::read(&path).is_ok_and(|c| c.project.db) {
                    println!("  task sqlx:migrate && task sqlx:prepare   # el esquema, en la base de datos");
                }
                println!("  task run");
                if web {
                    println!("  task web:dev       # en otra terminal; instala el frontend si hace falta");
                }
                println!();
                println!("Docs de la API en:     http://localhost:8080");
                if web {
                    println!("Frontend en:           http://localhost:5173");
                    let config = crate::puerto_toml::read(&path).ok();
                    if let Some(project) = config.map(|c| c.project).filter(|p| p.portada) {
                        println!(
                            "La app, bajo la portada: http://localhost:5173{}",
                            project.app_path()
                        );
                    }
                }
                println!("Añade una entidad con: puerto generar scaffold <Nombre>");
                println!(
                    "Y para lo demás:       README.md y https://puerto-rs.vercel.app/docs/start/recetas/"
                );
                use crate::generators::ports;
                for warning in ports::taken(&path, ports::PROJECT_PORTS) {
                    eprintln!("{warning}");
                }
                if web && ports::is_taken(ports::WEB_PORT) {
                    eprintln!(
                        "aviso: el puerto {} está ocupado; `task web:dev` usará el siguiente libre",
                        ports::WEB_PORT
                    );
                }
            })
        }
        Commands::Generate { simulate, action } => {
            let cwd = std::env::current_dir()?;
            if !simulate {
                // Its record for `puerto deshacer` (37.6), only inside a project: the photo reads
                // the whole directory.
                if !cwd.join("puerto.toml").is_file() {
                    return run_generate(*action, &cwd);
                }
                let args: Vec<String> = std::env::args().skip(1).collect();
                return history::record(&cwd, &tui::forms::command_line(&args), || {
                    run_generate(*action, &cwd)
                });
            }
            commands::list::require_puerto_project(&cwd)?;
            let args = commands::simulate::without_simulate(std::env::args().skip(1).collect());
            let changes = commands::simulate::simulate(&cwd, |copy| {
                commands::simulate::run_cli_in(copy, &args)
            })?;
            println!("Simulación: no se ha escrito nada. El comando cambiaría:\n");
            print!("{}", commands::simulate::report(&changes));
            Ok(())
        }
        Commands::Undo { force } => {
            let cwd = std::env::current_dir()?;
            commands::list::require_puerto_project(&cwd)?;
            print!("{}", history::undo(&cwd, force)?);
            Ok(())
        }
        Commands::Update => {
            let cwd = std::env::current_dir()?;
            commands::update::run_update(&cwd)
        }
        Commands::List => {
            let cwd = std::env::current_dir()?;
            commands::list::run_list(&cwd)
        }
        Commands::Validate { json } => {
            let cwd = std::env::current_dir()?;
            if json {
                commands::validate::run_validate_json(&cwd)
            } else {
                commands::validate::run_validate(&cwd)
            }
        }
        Commands::Completions { shell } => {
            clap_complete::generate(shell, &mut Cli::command(), "puerto", &mut std::io::stdout());
            Ok(())
        }
    }
}

/// `puerto generar <action>` in the project at `cwd`.
fn run_generate(
    action: GenerateAction,
    cwd: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        GenerateAction::Scaffold {
            name,
            force,
            public,
            role,
            unique,
            order,
            private,
            defaults,
            generated,
            owner,
            role_only,
            examples,
            texts,
            left_out,
            context,
            fields,
        } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| parse_cli_fields(cwd, &fields))
                .and_then(|parsed| {
                    let access = scaffold::ScaffoldAccess::from_args(&public, &role)?
                        .with_role_only(&role_only);
                    let shape = scaffold::EntityShape::from_args(&unique, &order, &private)
                        .with_server_set(&defaults, &generated)
                        .with_owner(owner)
                        .with_examples(&examples)
                        .with_texts(&texts)
                        .with_left_out(&left_out)
                        .with_context(context);
                    scaffold::run_scaffold_with_options(
                        &name, cwd, &parsed, policy, &access, &shape,
                    )
                })
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::UseCase {
            entity,
            action,
            internal,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| commands::list::require_entity(cwd, &entity, "scaffold"))
            .and_then(|_| scaffold::run_use_case_with(&entity, &action, internal, cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Event { entity, name } => commands::list::require_puerto_project(cwd)
            .and_then(|_| commands::list::require_entity(cwd, &entity, "scaffold"))
            .and_then(|_| scaffold::run_generate_event(&entity, &name, cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Transition {
            entity,
            verb,
            event,
            roles,
            internal,
            role_only,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| commands::list::require_entity(cwd, &entity, "scaffold"))
            .and_then(|_| {
                scaffold::run_generate_transition(
                    &entity,
                    &verb,
                    event.as_deref(),
                    &roles,
                    internal,
                    role_only,
                    cwd,
                )
            })
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Consumer { name, on, uses } => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_generate_consumer_with(&name, &on, &uses, cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::ScheduledTask {
            name,
            cron,
            zone,
            uses,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| {
                scaffold::run_generate_scheduled_task(&name, &cron, zone.as_deref(), &uses, cwd)
            })
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Notifications => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_generate_notifications(cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::AccountCycle { force } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| crate::generators::auth::run_generate_account_cycle(cwd, policy))
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::Notification { name, on, to } => {
            commands::list::require_puerto_project(cwd)
                .and_then(|_| scaffold::run_generate_notification(&name, &on, &to, cwd))
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::Mail {
            name,
            on,
            to,
            fields,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_generate_mail_on(&name, &fields, &on, to.as_deref(), cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Tool { name, uses, effect } => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_generate_tool(&name, &uses, effect, cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Bootstrap { allow_missing } => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_bootstrap_command(cwd, allow_missing))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Migration { name } => commands::list::require_puerto_project(cwd)
            .and_then(|_| scaffold::run_generate_migration(&name, cwd)),
        GenerateAction::Snippets { ide } => {
            commands::list::require_puerto_project(cwd).and_then(|_| snippets::run(cwd, ide))
        }
        GenerateAction::Domain {
            name,
            unique,
            order,
            private,
            defaults,
            generated,
            owner,
            context,
            fields,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| parse_cli_fields(cwd, &fields))
            .and_then(|parsed| {
                let shape = scaffold::EntityShape::from_args(&unique, &order, &private)
                    .with_server_set(&defaults, &generated)
                    .with_owner(owner)
                    .with_context(context);
                scaffold::run_generate_domain_with(&name, cwd, &parsed, &shape)
            })
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Field {
            name,
            fields,
            generated,
            defaults,
        } => commands::list::require_puerto_project(cwd)
            .and_then(|_| commands::list::require_entity(cwd, &name, "scaffold"))
            .and_then(|_| parse_cli_fields(cwd, &fields))
            .and_then(|parsed| {
                let server_set =
                    scaffold::EntityShape::default().with_server_set(&defaults, &generated);
                crate::generators::add_field::run_add_fields(&name, cwd, &parsed, &server_set)
            })
            .map(|()| format_after_generation(cwd)),
        GenerateAction::OptimisticLock { name } => commands::list::require_puerto_project(cwd)
            .and_then(|_| crate::generators::add_field::run_optimistic_lock(&name, cwd))
            .map(|()| format_after_generation(cwd)),
        GenerateAction::Application { name, force } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| commands::list::require_entity(cwd, &name, "dominio"))
                .and_then(|_| scaffold::run_generate_application(&name, cwd, policy))
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::Repository { name, force } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| commands::list::require_entity(cwd, &name, "dominio"))
                .and_then(|_| scaffold::run_generate_repository(&name, cwd, policy))
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::Presentation { name, force } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| commands::list::require_entity(cwd, &name, "dominio"))
                .and_then(|_| scaffold::run_generate_presentation(&name, cwd, policy))
                .map(|()| format_after_generation(cwd))
        }
        GenerateAction::Web { name, force } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| commands::list::require_entity(cwd, &name, "scaffold"))
                .and_then(|_| scaffold::run_generate_web(&name, cwd, policy))
        }
        GenerateAction::WebBlock { id: None, .. } => {
            println!("Bloques de web/ (puerto generar web-bloque <hueco>/<variante>):\n");
            print!("{}", crate::generators::blocks::catalog_text());
            println!("\nCómo se ve cada uno: https://puerto-rs.vercel.app/bloques");
            Ok(())
        }
        GenerateAction::WebBlock {
            id: Some(id),
            entity,
            force,
        } => {
            let policy = if force {
                crate::generators::conflict::OverwritePolicy::Force
            } else {
                crate::generators::conflict::OverwritePolicy::Ask
            };
            commands::list::require_puerto_project(cwd)
                .and_then(|_| match &entity {
                    Some(entity) => commands::list::require_entity(cwd, entity, "scaffold"),
                    None => Ok(()),
                })
                .and_then(|_| {
                    crate::generators::blocks::run_install_for(&id, entity.as_deref(), cwd, policy)
                })
                .map(|installed| {
                    for path in &installed.files {
                        if installed.written.contains(path) {
                            println!("✓ {}", path.display());
                        } else {
                            println!("= {}  (ya lo tenía)", path.display());
                        }
                    }
                    for line in &installed.missing {
                        eprintln!("⚠ {line}");
                    }
                })
        }
        GenerateAction::ValueObject {
            name,
            inner_type,
            example,
            fields,
        } => commands::list::require_puerto_project(cwd).and_then(|_| match inner_type {
            Some(inner_type) => {
                scaffold::run_value_object(&name, &inner_type, example.as_deref(), cwd)
            }
            None => scaffold::run_composite_value_object(&name, &fields, example.as_deref(), cwd),
        }),
    }
}

#[cfg(test)]
mod tests;
