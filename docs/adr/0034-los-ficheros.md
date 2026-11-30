# 0034 — Los ficheros: un campo `fichero`, un almacén por URL y una ruta por campo

**Estado:** Aceptada (2026-11-30). Especificación: `PLAN.md` § Fase 38. Se apoya en la ADR-0017
(los puertos en `puerto-nucleo`, los adaptadores en su crate) y en la ADR-0020 (el mismo reparto
para el correo).

## Contexto

Una entidad con una foto, un PDF o unos anexos es de lo primero que pide una aplicación de verdad, y
Puerto no tenía forma de guardarlos. Los frameworks con los que se compara coinciden en casi todo:

| | Dónde van los bytes | Qué guarda la fila | Cómo llega el fichero | Cómo se sirve | Tests |
|---|---|---|---|---|---|
| Rails (Active Storage) | un *service* por entorno en `storage.yml`: Disk, S3 (y compatibles por `endpoint`), GCS, Mirror | nada: `active_storage_blobs` (clave, nombre, tipo, tamaño, checksum) y una tabla polimórfica de *attachments* | en el formulario (`has_one_attached :avatar`, `avatar:attachment` en el generador) o subido antes, directo al bucket, y referenciado con un `signed_id` | privado por defecto: una URL firmada que redirige al bucket o que la app hace de proxy; `attachment` forzado en los tipos que darían XSS | Disk en un directorio temporal |
| Laravel (Storage) | *disks* en `filesystems.php` desde el entorno: local, público, S3 (y compatibles por `AWS_ENDPOINT`) | la ruta, en una columna normal | `$request->file('avatar')->store('avatars')`: nombre aleatorio (`hashName`), extensión por el MIME; el nombre del cliente «no es seguro» | `url()` en lo público, `temporaryUrl()` en lo privado; `temporaryUploadUrl()` para subir directo | `Storage::fake()` |
| loco.rs (`storage`) | un `StoreDriver` sobre OpenDAL, cableado en código: local, memoria, S3, Azure, GCS; `null` por defecto (falla pronto) | lo que decida el controlador | el controlador lee el `Multipart` a mano y llama a `upload` | `download` / `download_stream`; `presign_get` y `presign_put` | el driver en memoria |

En lo que coinciden: **un almacén con motores intercambiables** elegidos por configuración (disco en
desarrollo, S3 en producción, memoria en los tests); **la clave la pone el servidor**, nunca el
nombre que manda el cliente; **la fila guarda la clave y unos metadatos**, no los bytes; y **lo
privado se sirve pasando por un permiso** (una firma o un controlador autenticado), con cuidado de
no servir HTML o SVG subidos como si fueran de la aplicación. Lo demás (variantes de imagen,
vistas previas, subida directa al bucket, réplica entre motores) es lo que cada uno añade encima.

## Decisión

Decidido con Sergio el 2026-11-30.

### 1. Un tipo de campo: `foto:fichero` y `anexos:vec:fichero`

Como el `avatar:attachment` de Rails, el fichero es un campo de la entidad y no una entidad aparte.
En el dominio es `Option<Fichero>` o `Vec<Fichero>`; `Fichero { id, nombre, tipo_contenido, tamano }`
vive en `puerto-nucleo`, junto a los demás tipos que el dominio importa. Siempre es opcional: la
entidad existe antes que su fichero (§ 3). La fila lo guarda en una columna `JSONB`, como un `map`:
sin la tabla polimórfica de Rails, que obliga a una migración al renombrar una clase y que en Puerto
no hace falta, porque cada campo sabe de qué entidad es.

### 2. Un puerto, `AlmacenFicheros`, y un adaptador elegido por una URL

`puerto_nucleo::ficheros::AlmacenFicheros` (`guardar`, `leer`, `borrar` por clave), con su doble en
memoria tras la feature `pruebas`, como el `Storage::fake` de Laravel o el driver `mem` de loco. El
adaptador, en el crate nuevo `puerto-ficheros`, es uno solo sobre `object_store`: `FICHEROS_URL`
elige el motor (`file://./ficheros` en desarrollo, `s3://<bucket>` con las `AWS_*` de siempre en
producción, que vale también para R2 o MinIO). Es la idea de los *disks* de Laravel con una sola
variable: Puerto no tiene un fichero de configuración, y una URL ya dice el motor y el sitio. S3 va
tras una feature del crate, para no compilar el cliente de AWS en un proyecto que no lo usa.

`object_store` y no OpenDAL (lo que usa loco): cubre los motores que Puerto ofrece (disco, memoria,
S3, y GCS y Azure si se piden más adelante) con menos dependencias, y su `parse_url` es justo la
elección por URL.

### 3. Una ruta por campo, después de crear la entidad

`PUT|GET|DELETE /<plural>/{id}/<campo>` (en un `vec:`, `POST /<plural>/{id}/<campo>` y
`GET|DELETE /<plural>/{id}/<campo>/{id_fichero}`), cada una con su caso de uso
(`subir_<campo>_<entidad>`, `descargar_<campo>_<entidad>`, `quitar_<campo>_<entidad>`). Crear y
editar siguen siendo JSON. Se descartaron:

- **Multipart en crear y editar** (lo que hace Laravel en un formulario): cambia la forma de las
  peticiones, los DTO, los tests de rutas y los formularios de toda entidad con un fichero, y un
  fallo de validación pierde el fichero ya subido (el mismo problema que Rails documenta).
- **Subir aparte y referenciarlo en el JSON** (el `signed_id` de Rails): pide firmar referencias y
  limpiar los ficheros que nunca se adjuntan («purge unattached»), y un cliente podría apuntar a un
  fichero ajeno si la referencia no está firmada.

La ruta por campo no deja huérfanos (el fichero se guarda y se adjunta en el mismo caso de uso), no
necesita firmas, y su permiso es el de la entidad: subir y quitar, los de `actualizar_<entidad>`;
descargar, los de `obtener_<entidad>` (roles, `--publico`, propietario). Es lo que Rails recomienda
cuando los ficheros no deben ser públicos («Authenticated Controllers»).

El fichero va tal cual en el cuerpo, no en un multipart: `Content-Type` es su tipo y `?nombre=` su
nombre. Al implementarlo se vio que el `Upload` de poem-openapi vuelca el multipart a un fichero
temporal antes de llegar al handler, así que un límite de tamaño ahí llega tarde; un `Binary<Body>`
se lee perezoso, y `puerto_web::ficheros::leer_subida` corta en cuanto pasa del máximo, cuente o no
la petición su `Content-Length`. Para el cliente es también lo más simple: el `File` del input es el
cuerpo.

### 4. Lo que no se negocia

- La clave la pone el servidor: `<contexto>/<campo>/<id>` con un `Uuid` v7. El nombre del cliente
  se limpia (sin rutas ni caracteres de control, 255 bytes como mucho) y solo se usa en
  `Content-Disposition`.
- Un tamaño máximo (`FICHEROS_TAMANO_MAXIMO`, 10 MiB por defecto) que se comprueba antes de leer el
  cuerpo.
- Al servir: `X-Content-Type-Options: nosniff` siempre, y en línea solo los tipos de una lista
  corta (PNG, JPEG, GIF, WebP, PDF); todo lo demás sale como `application/octet-stream` con
  `Content-Disposition: attachment`. Así un HTML o un SVG subidos no se ejecutan en el origen de la
  aplicación, sin tener que adivinar el tipo por el contenido.

## Consecuencias

- `cableado::<c>::construir` no cambia: el worker no necesita un almacén. Los casos de uso de los
  ficheros salen de `construir_con_ficheros(…, almacen)`, sobre las mismas dependencias que los
  CRUD (en memoria, el mismo repositorio).
- El snapshot de los eventos no lleva los ficheros: es un contrato público, y un consumidor que los
  necesite lee la entidad.
- La web hace dos peticiones: crea la entidad y luego sube el fichero desde el detalle. Como la API
  pide un `Bearer`, un `<img src>` no basta: la web descarga el fichero con su token y lo enseña con
  `URL.createObjectURL`.
- Los bytes pasan por la API. Para ficheros grandes o muchas descargas, la subida y la descarga
  directas al bucket (URLs prefirmadas, como `presign_put` en loco o `temporaryUploadUrl` en
  Laravel) son la siguiente fase, sobre el mismo campo y el mismo puerto.
- Un borrado lógico conserva los ficheros. Si falla el borrado de un fichero sustituido, queda
  huérfano en el almacén (se registra un `warn`); limpiarlos queda fuera, como en Rails.
- Fuera de esta fase: variantes y miniaturas, vistas previas, tipos permitidos por campo, un tamaño
  por campo, réplica entre motores, GCS y Azure.
