import createClient from "openapi-fetch";
import type { Esquemas } from "../api/cliente";
import type { paths } from "../api/esquema";

type Notificacion = Esquemas["DtoNotificacion"];

/** Una notificación nueva; en `cambios`, lo que importa al test. */
export function notificacion(cambios: Partial<Notificacion> = {}): Notificacion {
  return {
    id: crypto.randomUUID(),
    tipo: "pedido_enviado",
    mensaje: "Tu pedido va de camino",
    creadaEn: "2026-12-01T10:00:00Z",
    nueva: true,
    ...cambios,
  };
}

/**
 * Una API con la bandeja `semilla` en memoria, que responde `/notificaciones` como la de verdad y
 * apunta cada petición en `peticiones`: `POST /notificaciones/vistas {"hasta":"…"}`.
 */
export function apiNotificaciones(semilla: Notificacion[] = []) {
  let bandeja = [...semilla];
  const peticiones: string[] = [];
  const sinContenido = () => new Response(null, { status: 204 });
  const api = createClient<paths>({
    baseUrl: "http://localhost/api",
    fetch: async (peticion: Request) => {
      const ruta = new URL(peticion.url).pathname.replace(/^\/api/, "");
      const cuerpo = await peticion.text();
      peticiones.push(`${peticion.method} ${ruta}${cuerpo === "" ? "" : ` ${cuerpo}`}`);
      if (peticion.method === "GET" && ruta === "/notificaciones/nuevas") {
        return Response.json({ total: bandeja.filter((n) => n.nueva).length });
      }
      if (peticion.method === "GET") {
        return Response.json({
          elementos: bandeja,
          total: bandeja.length,
          limite: 20,
          desplazamiento: 0,
        });
      }
      if (peticion.method === "DELETE") {
        bandeja = bandeja.filter(
          (n) => ruta !== "/notificaciones" && ruta !== `/notificaciones/${n.id}`,
        );
      }
      return sinContenido();
    },
  });
  return { api, peticiones };
}
