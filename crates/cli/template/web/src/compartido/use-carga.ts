import { type DependencyList, useCallback, useEffect, useRef, useState } from "react";

export type EstadoCarga<T> =
  | { estado: "cargando" }
  | { estado: "error"; error: unknown }
  | { estado: "listo"; datos: T };

/**
 * Ejecuta `cargar` al montar y cada vez que cambian `deps`; `recargar()` lo ejecuta otra vez.
 * `refrescar()` también, pero sin pasar por `cargando`: los datos siguen a la vista hasta que llegan
 * los nuevos (lo que usa una pantalla en vivo). Un resultado que llega después de que cambien las
 * entradas (o de desmontar) se descarta.
 */
export function useCarga<T>(
  cargar: () => Promise<T>,
  deps: DependencyList,
): EstadoCarga<T> & { recargar: () => void; refrescar: () => void } {
  const [estado, setEstado] = useState<EstadoCarga<T>>({ estado: "cargando" });
  const [intento, setIntento] = useState(0);
  const enSilencio = useRef(false);

  // biome-ignore lint/correctness/useExhaustiveDependencies: las `deps` de quien llama deciden cuándo cambia `cargar`
  useEffect(() => {
    let vigente = true;
    if (!enSilencio.current) setEstado({ estado: "cargando" });
    enSilencio.current = false;
    cargar().then(
      (datos) => {
        if (vigente) setEstado({ estado: "listo", datos });
      },
      (error: unknown) => {
        if (vigente) setEstado({ estado: "error", error });
      },
    );
    return () => {
      vigente = false;
    };
  }, [...deps, intento]);

  const recargar = useCallback(() => setIntento((n) => n + 1), []);
  const refrescar = useCallback(() => {
    enSilencio.current = true;
    setIntento((n) => n + 1);
  }, []);
  return { ...estado, recargar, refrescar };
}
