# Frontend (`web/`) — instrucciones para agentes

React 19 + daisyUI 5 (Tailwind v4) sobre Bun. Enrutado con wouter, estado del servidor con
`useCarga`, `<form>` y `<dialog>` nativos. La spec OpenAPI del backend es el contrato entre las dos
mitades: las pantallas usan sus tipos y su cliente, sin modelo propio. Todo va en castellano, como
el backend; los textos de la interfaz no llevan artículos que dependan del género de una entidad
(«Crear producto», «¿Borrar producto?»).

## Qué hay en `src/`

El frontend es la capa de presentación: los contenedores llaman a la API y las vistas pintan lo que
reciben. No hay dominio, casos de uso ni adaptadores propios; las reglas viven en el backend.

| Directorio | Contiene |
|---|---|
| `api/` | `cliente.ts` (`crearClienteApi`, `ClienteApi`, `Esquemas`: los DTO por nombre), `http.ts` (`desenvolver`, `ErrorApi`, `TAMANO_PAGINA`) y `esquema.d.ts` (generado) |
| `contextos/<entidad>/` | `contenedores/` (estado y llamadas a la API, con sus tests), `vistas/` (solo props) y `mensajes.ts` |
| `marca/` | `marca.ts` (nombre, eslogan, logo) y `tema.css` (los colores de la marca sobre los temas claro y oscuro de daisyUI): tuyos, Puerto no los vuelve a escribir. El logo es `public/logo.svg` |
| `paginas/` | las páginas que no son de una entidad (el panel, página no encontrada, la portada) |
| `portada/` | con `portada/producto`: las secciones de la portada, una por fichero |
| `compartido/` | `formularios.ts` (texto del formulario ↔ valores de la API), `use-carga.ts` y `ui/` (componentes compartidos) |
| `generado/` | la raíz de composición y la tabla de rutas: **las reescribe Puerto** |
| `pruebas/` | `renderizarPantalla`, la API falsa y una madre por entidad: solo para los tests |

Un contenedor recibe el cliente con `useDependencias()` y lo desenvuelve con `desenvolver`, que
rechaza con un `ErrorApi` cuyo `codigo` es el `RespuestaError.codigo` de la API:

```tsx
const { api } = useDependencias();
const producto = useCarga(
  () => desenvolver(api.GET("/productos/{id}", { params: { path: { id } } })),
  [api, id],
);
```

Una vista recibe los DTO como props (`Esquemas["DtoProducto"]`) y nunca llama a la API.
`bun run lint:arch` (dependency-cruiser) falla si una vista importa el cliente, `useDependencias`
o `useCarga`, si algo fuera de `generado/dependencias.ts` y `pruebas/` construye el cliente, o si
el código de la app importa `pruebas/`.

## Las pantallas de una entidad

`puerto generar scaffold <Nombre>` escribe, junto a las capas de Rust, las pantallas de una entidad
CRUD (`puerto generar web <Nombre>` las escribe solas, para una entidad que ya está en
`puerto.toml`):

```
src/contextos/<entidad>/
  mensajes.ts                       código de la API → texto + campo del formulario
  contenedores/                     lista · detalle · formulario (crear + editar): estado y llamadas (+ tests)
    lista-<entidad>.tsx             ContenedorLista<Entidad>
    <verbo>-<entidad>.tsx           Boton<Verbo><Entidad>: una transición (`puerto generar transicion`), en el detalle
                                    (con `--propietario`, `ContenedorLista<Entidad> propias` es «Mis …», en
                                    `/mis_<plural>`, y Editar/Borrar se ven para el propietario o con el rol)
  vistas/                           lista · detalle · formulario: solo props
    lista-<entidad>.tsx             VistaLista<Entidad>
src/pruebas/<entidad>.ts            Madre<Entidad> (peticion / aleatorio) + coleccion<Entidad> para la API falsa
```

Los campos del formulario guardan texto; `src/compartido/formularios.ts` lo convierte a lo que
manda la API y de vuelta: un campo opcional vacío no se manda (`textoOpcional`…), y uno ausente
llega como `null` (`textoDe`, `?? "—"`); listas separadas por comas, líneas `clave=valor`,
`datetime-local` en hora local. Un objeto valor enum es el `string` de la API: el `<select>` ofrece
sus variantes.

Las listas van paginadas: el contenedor pide `{ limite: TAMANO_PAGINA, desplazamiento }`, guarda la
página en la URL (`?pagina=2`) y pinta `compartido/ui/paginacion.tsx` con lo que respondió la API
(`elementos`, `total`, `limite`, `desplazamiento`). La API limita el tamaño de página a 100, pida lo
que pida la pantalla.

Rutas: `/<plural>`, `/<plural>/nuevo`, `/<plural>/:id`, `/<plural>/:id/editar`.

El marco (`compartido/ui/marco.tsx`) pone la marca y el menú en un lateral; cada entidad es una
entrada de `entradasMenu` y una tarjeta del panel (`paginas/panel.tsx`, en `/`), que muestra el
`total` de su lista (`contarTotal(api.GET("/<plural>", PAGINA_DE_UNO))`, generado en
`generado/rutas.tsx`).

Con portada (`[proyecto] portada`), `main.tsx` monta `paginas/portada.tsx` en `/` y la app debajo de
`rutaApp` (`generado/rutas.tsx`, de `[proyecto] ruta_app`); dentro de la app las rutas son
relativas, así que ninguna pantalla nombra `rutaApp`. Las pantallas base, la portada y el tema
tienen otras variantes: `puerto generar web-bloque` las lista, y cada una cumple el contrato de su
hueco (el mismo export, las mismas props, los textos que buscan sus tests).

## Ficheros generados

- **Los mensajes de error** viven en `src/contextos/<entidad>/mensajes.ts`, generado a partir de la
  lista de errores del backend: `aProblema(codigo)` responde el texto y el campo del formulario al
  que se refiere. El formulario lo muestra bajo ese campo (`ErrorCampo`, `aria-invalid`), y
  cualquier otro en la alerta; un código desconocido se muestra tal cual. Un re-scaffold forzado lo
  reescribe.
- **Referencias** (`cliente_id:ref:Cliente`): el campo del formulario es un `<select>` con los 100
  primeros elementos del destino (`LIMITE_PAGINA_MAXIMO`), que carga el contenedor del formulario y
  que se etiquetan con su primer campo de texto obligatorio; el detalle enlaza con la página del
  destino (`compartido/ui/enlace-referencia.tsx`), con la etiqueta que carga su contenedor. Un
  destino que no existe responde `pedido.validacion.cliente_id_no_encontrado`, que se muestra bajo
  el select.
- **No edites nunca a mano `src/generado/`**: `dependencias.ts` (la raíz de composición),
  `rutas.tsx` (la tabla de rutas) y `textos.ts` (lo que se lee de cada variante de los enums: se
  cambia en `textos` del campo, en `puerto.toml`) se reescriben a partir de `puerto.toml` con
  `puerto generar scaffold`, `puerto generar web` y `puerto generar bootstrap`. Una pantalla propia
  lleva su ruta en **`src/rutas.tsx`** (`rutasPropias`, cada `<Route>` con su `key`): es tuyo, se
  comprueba antes que las rutas generadas y nunca se reescribe.
- **No edites nunca a mano `src/api/esquema.d.ts`**: son los tipos de red, generados por
  `openapi-typescript` a partir de `../docs/api/openapi.json`. **`task web:sync`** (en la raíz del
  proyecto) vuelve a exportar la spec desde el código Rust, los regenera y formatea `web/` con
  Biome; ejecútalo tras un scaffold y tras cualquier cambio de DTO o de ruta. Hasta entonces
  `bun run typecheck` falla en la pantalla que ya no coincide con la API.
- Todo lo demás es tuyo una vez escrito, incluidos `src/api/cliente.ts` y `src/pruebas/api-falsa.ts`,
  que se escriben con la primera entidad.
- **En vivo** (proyectos con eventos, ADR-0037 de Puerto): con la primera entidad se escriben
  `src/api/en-vivo.ts` (`fuenteEnVivo`: una sola conexión a `GET /api/en-vivo` para toda la app,
  por el cliente tipado, que vuelve a conectar sola), `src/compartido/en-vivo.ts` y
  `src/compartido/ui/avisos.tsx`. Una pantalla que enseña algo que puede cambiar otro lo recarga
  con `useEnVivo("producto", producto.refrescar, id)`: la lista y el detalle generados ya lo hacen.
  `refrescar` (de `useCarga`) vuelve a pedir sin pasar por «cargando», así que la pantalla no
  parpadea. `Avisos` enseña unos segundos los avisos con mensaje que manda el worker. Los tests de
  pantallas no dan `enVivo`, y sin él `useEnVivo` no hace nada.
- **La bandeja** (`puerto generar notificaciones`): `src/notificaciones/` (la campana de la cabecera,
  que el marco recibe en `acciones`, y la página `/notificaciones`) y `src/pruebas/api-notificaciones.ts`,
  tuyos una vez escritos.
- **Las claves personales** (la primera `puerto generar herramienta`): `src/claves/`, la página
  `/perfil/claves`, y `src/pruebas/api-claves.ts`, tuyos una vez escritos. El token de una clave solo
  llega al crearla: nunca lo guardes en el navegador.

## Convenciones

- **Nada de copiar en el cliente la validación del dominio.** La autoridad es el servidor: muestra
  el código de error que responde (`producto.validacion.nombre_vacio`) con `AlertaError`. En HTML,
  solo `required` / `type`.
- **TDD con `bun test`** (happy-dom + Testing Library). Un test de pantalla la pinta con
  `renderizarPantalla(pantalla, { api: apiFalsa([coleccionProducto([...])]) })`: la API falsa
  responde como la generada (páginas, `404` con `<entidad>.no_encontrado`, `201`/`200`/`204`), y su
  segundo argumento (`{ "POST /productos": "producto.duplicado" }`) responde ese código. Los nombres
  de test dicen lo que ve el usuario (`debería mostrar el código del error cuando…`), con
  `// Preparar` / `// Actuar` / `// Comprobar`.
- Los estilos son clases de daisyUI (`btn`, `card`, `alert`, `modal`); sin librería de componentes.

## Comprueba antes de terminar

```bash
task web:test   # bun test
task web:lint   # tsc + Biome + dependency-cruiser
```

`task test` y `task lint` en la raíz del proyecto también los ejecutan.
