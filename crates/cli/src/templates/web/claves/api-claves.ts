import createClient from "openapi-fetch";
import type { Esquemas } from "../api/cliente";
import type { paths } from "../api/esquema";

type Clave = Esquemas["DtoClave"];
type Uso = Esquemas["DtoUso"];

/** El token de cualquier clave que crea {@link apiClaves}. */
export const TOKEN_CLAVE = "un-token-que-solo-se-ve-una-vez";

/** Una clave vigente que solo lee; en `cambios`, lo que importa al test. */
export function clave(cambios: Partial<Clave> = {}): Clave {
  return {
    id: crypto.randomUUID(),
    nombre: "Portátil",
    puedeCambiar: false,
    creadaEn: "2026-12-01T10:00:00Z",
    expiraEn: "2999-12-31T10:00:00Z",
    ...cambios,
  };
}

/** Un uso que salió bien; en `cambios`, lo que importa al test. */
export function uso(cambios: Partial<Uso> = {}): Uso {
  return {
    id: crypto.randomUUID(),
    nombreClave: "Portátil",
    herramienta: "completar_tarea",
    argumentos: { titulo: "Comprar pan" },
    empezadoEn: "2026-12-01T10:00:00Z",
    terminadoEn: "2026-12-01T10:00:01Z",
    resultado: "hecho",
    ...cambios,
  };
}

/**
 * Una API con esas claves y esos usos en memoria, que responde `/claves` como la de verdad y apunta
 * cada petición en `peticiones`: `POST /claves {"nombre":"…"}`.
 */
export function apiClaves({ claves = [], usos = [] }: { claves?: Clave[]; usos?: Uso[] } = {}) {
  let guardadas = [...claves];
  const peticiones: string[] = [];
  const api = createClient<paths>({
    baseUrl: "http://localhost/api",
    fetch: async (peticion: Request) => {
      const ruta = new URL(peticion.url).pathname.replace(/^\/api/, "");
      const cuerpo = await peticion.text();
      peticiones.push(`${peticion.method} ${ruta}${cuerpo === "" ? "" : ` ${cuerpo}`}`);
      if (ruta === "/claves/usos") {
        return Response.json({
          elementos: usos,
          total: usos.length,
          limite: 20,
          desplazamiento: 0,
        });
      }
      if (peticion.method === "POST") {
        const { nombre, puedeCambiar } = JSON.parse(cuerpo);
        const creada = clave({ nombre, puedeCambiar });
        guardadas = [creada, ...guardadas];
        return Response.json({ clave: creada, token: TOKEN_CLAVE }, { status: 201 });
      }
      if (peticion.method === "DELETE") {
        guardadas = guardadas.filter((c) => ruta !== `/claves/${c.id}`);
        return new Response(null, { status: 204 });
      }
      return Response.json(guardadas);
    },
  });
  return { api, peticiones };
}
