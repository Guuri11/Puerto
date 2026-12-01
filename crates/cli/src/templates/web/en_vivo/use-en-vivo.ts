import { useEffect } from "react";
import { useDependencias } from "../dependencias";

/**
 * Vuelve a cargar lo que enseña una pantalla cuando cambia (ADR-0037 de Puerto): llama a
 * `recargar` con cada aviso de `agregado` (con `id`, solo con los de ese) y cuando la conexión en
 * vivo vuelve tras cortarse: `useEnVivo("producto", productos.refrescar)`. Sin `enVivo` en las
 * dependencias (los tests de las pantallas no lo dan) no hace nada.
 */
export function useEnVivo(agregado: string, recargar: () => void, id?: string): void {
  const { enVivo } = useDependencias();
  useEffect(
    () =>
      enVivo?.suscribir((aviso) => {
        const suyo = aviso.agregado === agregado && (id === undefined || aviso.id === id);
        if (suyo || aviso.tipo === "reconectado") recargar();
      }),
    [enVivo, agregado, id, recargar],
  );
}
