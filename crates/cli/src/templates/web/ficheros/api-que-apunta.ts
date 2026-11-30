import { type ClienteApi, crearClienteApi } from "../api/cliente";

/** Un `ClienteApi` que apunta cada petición en `peticiones` y responde `respuesta` (un JSON). */
export function apiQueApunta(respuesta: unknown) {
  const peticiones: Request[] = [];
  const api: ClienteApi = crearClienteApi({
    baseUrl: "http://localhost/api",
    fetch: async (peticion: Request) => {
      peticiones.push(peticion);
      return Response.json(respuesta);
    },
  });
  return { api, peticiones };
}
