import { describe, expect, test } from "bun:test";
import { waitFor } from "@testing-library/react";
import createClient from "openapi-fetch";
import { type AvisoEnVivo, fuenteEnVivo } from "./en-vivo";
import type { paths } from "./esquema";

/** Una API cuyo `GET /en-vivo` es un flujo que escribe el test, uno por conexión. */
function apiEnVivo() {
  const flujos: ReadableStreamDefaultController<Uint8Array>[] = [];
  // Sin `crearClienteApi`: solo `generado/dependencias.ts` y `pruebas/` lo construyen.
  const api = createClient<paths>({
    baseUrl: "http://localhost/api",
    fetch: async () =>
      new Response(
        new ReadableStream<Uint8Array>({
          start: (flujo) => {
            flujos.push(flujo);
          },
        }),
        { headers: { "Content-Type": "text/event-stream" } },
      ),
  });
  const codificador = new TextEncoder();
  const escribir = (texto: string) => flujos[flujos.length - 1]?.enqueue(codificador.encode(texto));
  return { api, flujos, escribir };
}

const PRODUCTO_CREADO = { tipo: "producto_creado", agregado: "producto", id: "p1" };
const SSE_PRODUCTO_CREADO = `data: ${JSON.stringify(PRODUCTO_CREADO)}\n\n`;

describe("fuenteEnVivo", () => {
  test("debería dar cada aviso a su oyente, aunque llegue en dos trozos", async () => {
    // Preparar
    const { api, flujos, escribir } = apiEnVivo();
    const recibidos: AvisoEnVivo[] = [];
    fuenteEnVivo(api).suscribir((aviso) => recibidos.push(aviso));
    await waitFor(() => expect(flujos).toHaveLength(1));

    // Actuar
    escribir(SSE_PRODUCTO_CREADO.slice(0, 20));
    escribir(SSE_PRODUCTO_CREADO.slice(20));

    // Comprobar
    await waitFor(() => expect(recibidos).toEqual([PRODUCTO_CREADO]));
  });

  test("debería abrir una sola conexión para dos oyentes", async () => {
    // Preparar
    const { api, flujos, escribir } = apiEnVivo();
    const fuente = fuenteEnVivo(api);
    const primero: AvisoEnVivo[] = [];
    const segundo: AvisoEnVivo[] = [];
    fuente.suscribir((aviso) => primero.push(aviso));
    fuente.suscribir((aviso) => segundo.push(aviso));
    await waitFor(() => expect(flujos).toHaveLength(1));

    // Actuar
    escribir(SSE_PRODUCTO_CREADO);

    // Comprobar
    await waitFor(() => expect(segundo).toEqual([PRODUCTO_CREADO]));
    expect(primero).toEqual([PRODUCTO_CREADO]);
    expect(flujos).toHaveLength(1);
  });

  test("debería dejar de avisar a un oyente que se fue", async () => {
    // Preparar
    const { api, flujos, escribir } = apiEnVivo();
    const fuente = fuenteEnVivo(api);
    const ido: AvisoEnVivo[] = [];
    const queda: AvisoEnVivo[] = [];
    const irse = fuente.suscribir((aviso) => ido.push(aviso));
    fuente.suscribir((aviso) => queda.push(aviso));
    await waitFor(() => expect(flujos).toHaveLength(1));

    // Actuar
    irse();
    escribir(SSE_PRODUCTO_CREADO);

    // Comprobar
    await waitFor(() => expect(queda).toEqual([PRODUCTO_CREADO]));
    expect(ido).toEqual([]);
  });

  test("debería volver a conectar cuando se corta, y avisar de que volvió", async () => {
    // Preparar
    const { api, flujos } = apiEnVivo();
    const recibidos: AvisoEnVivo[] = [];
    fuenteEnVivo(api, async () => {}).suscribir((aviso) => recibidos.push(aviso));
    await waitFor(() => expect(flujos).toHaveLength(1));

    // Actuar
    flujos[0]?.close();

    // Comprobar
    await waitFor(() => expect(recibidos).toEqual([{ tipo: "reconectado" }]));
    expect(flujos).toHaveLength(2);
  });
});
