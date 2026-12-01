import { useEffect, useState } from "react";
import { useDependencias } from "../../dependencias";

/** Cuánto se queda a la vista un aviso. */
const DURACION_MS = 5_000;

interface AvisoVisible {
  clave: number;
  mensaje: string;
}

/**
 * Los avisos en vivo que traen un mensaje (ADR-0037 de Puerto): «Tu exportación está lista». Cada
 * uno sale abajo a la derecha durante `duracionMs` y se va solo; un aviso sin mensaje (el de una
 * entidad que cambió) no sale.
 */
export function Avisos({ duracionMs = DURACION_MS }: { duracionMs?: number }) {
  const { enVivo } = useDependencias();
  const [avisos, setAvisos] = useState<AvisoVisible[]>([]);

  useEffect(() => {
    let siguiente = 0;
    return enVivo?.suscribir(({ mensaje }) => {
      if (!mensaje) return;
      const clave = siguiente++;
      setAvisos((actuales) => [...actuales, { clave, mensaje }]);
      setTimeout(() => {
        setAvisos((actuales) => actuales.filter((aviso) => aviso.clave !== clave));
      }, duracionMs);
    });
  }, [enVivo, duracionMs]);

  if (avisos.length === 0) return null;
  return (
    <div className="toast toast-end">
      {avisos.map(({ clave, mensaje }) => (
        <div key={clave} role="status" className="alert alert-info">
          <span>{mensaje}</span>
        </div>
      ))}
    </div>
  );
}
