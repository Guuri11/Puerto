import type { ClienteApi, Esquemas } from "./cliente";

/**
 * Lo que llega por `GET /en-vivo`: que algo cambió (`producto_actualizado`), no cómo quedó. La
 * fuente añade `reconectado` cuando la conexión vuelve tras cortarse.
 */
export type AvisoEnVivo = Esquemas["AvisoEnVivo"];

export interface FuenteEnVivo {
  /** `oyente` recibe cada aviso hasta que se llama a la función que devuelve. */
  suscribir(oyente: (aviso: AvisoEnVivo) => void): () => void;
}

/** Cuánto esperar antes de cada intento de volver a conectar; el último se repite. */
const ESPERAS_MS = [1_000, 2_000, 5_000, 10_000, 30_000];

const dormir = (ms: number) => new Promise<void>((resolver) => setTimeout(resolver, ms));

/**
 * Los avisos en vivo (ADR-0037 de Puerto): una sola conexión a `GET /en-vivo` para toda la app, que
 * se abre con el primer oyente y dura lo que la app. Va por el cliente tipado, así que lleva la
 * sesión del middleware bearer (`EventSource` no deja poner la cabecera). Si el flujo termina o
 * falla, vuelve a conectar y avisa `reconectado`: lo que cambió entre medias, se recarga.
 */
export function fuenteEnVivo(api: ClienteApi, esperar = dormir): FuenteEnVivo {
  const oyentes = new Set<(aviso: AvisoEnVivo) => void>();
  let abierta = false;
  const repartir = (aviso: AvisoEnVivo) => {
    for (const oyente of oyentes) oyente(aviso);
  };

  async function escuchar() {
    let conectada = false;
    let fallos = 0;
    for (;;) {
      try {
        const { data } = await api.GET("/en-vivo", { parseAs: "stream" });
        if (data) {
          if (conectada) repartir({ tipo: "reconectado" });
          conectada = true;
          fallos = 0;
          await leerAvisos(data, repartir);
        }
      } catch {
        // La red o la API fallaron, o el flujo se cortó: se vuelve a intentar.
      }
      await esperar(ESPERAS_MS[Math.min(fallos, ESPERAS_MS.length - 1)] ?? 30_000);
      fallos++;
    }
  }

  return {
    suscribir(oyente) {
      oyentes.add(oyente);
      if (!abierta) {
        abierta = true;
        void escuchar();
      }
      return () => {
        oyentes.delete(oyente);
      };
    },
  };
}

/** Reparte cada `data:` de un flujo SSE hasta que termina; un aviso puede llegar en varios trozos. */
async function leerAvisos(
  flujo: ReadableStream<Uint8Array>,
  repartir: (aviso: AvisoEnVivo) => void,
): Promise<void> {
  const lector = flujo.getReader();
  const decodificador = new TextDecoder();
  let pendiente = "";
  for (;;) {
    const { done, value } = await lector.read();
    if (done) return;
    // `stream`: un carácter partido entre dos trozos se completa con el siguiente.
    pendiente += decodificador.decode(value, { stream: true });
    const eventos = pendiente.split("\n\n");
    pendiente = eventos.pop() ?? "";
    for (const evento of eventos) {
      const datos = evento
        .split("\n")
        .filter((linea) => linea.startsWith("data:"))
        .map((linea) => linea.slice("data:".length).trimStart())
        .join("\n");
      if (datos !== "") repartir(JSON.parse(datos) as AvisoEnVivo);
    }
  }
}
