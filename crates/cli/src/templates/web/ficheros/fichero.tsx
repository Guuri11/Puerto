import { useEffect, useState } from "react";
import { AlertaError } from "./alerta-error";

/** Un fichero como lo enseña la API (`DtoFichero`): su contenido se pide aparte. */
export interface DatosFichero {
  id: string;
  nombre: string;
  tipoContenido: string;
  tamano: number;
}

/** Las imágenes que la API sirve en línea: las que se pueden enseñar aquí. */
const IMAGENES = ["image/png", "image/jpeg", "image/gif", "image/webp"];

function esImagen(fichero: DatosFichero): boolean {
  const esencia = fichero.tipoContenido.split(";")[0] ?? "";
  return IMAGENES.includes(esencia.trim().toLowerCase());
}

/** El tamaño de un fichero para leerlo: `512 B`, `12 KB`, `3,4 MB`. */
export function tamanoLegible(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${(bytes / (1024 * 1024)).toLocaleString("es", { maximumFractionDigits: 1 })} MB`;
}

/** Guarda `contenido` en el equipo con `nombre`, como un enlace de descarga. */
function guardar(contenido: Blob, nombre: string) {
  const url = URL.createObjectURL(contenido);
  const enlace = document.createElement("a");
  enlace.href = url;
  enlace.download = nombre;
  enlace.click();
  URL.revokeObjectURL(url);
}

/**
 * Una imagen, cargada con `descargar`: la API pide la sesión, y un `<img src>` no la manda. Su URL
 * se libera al desmontar.
 */
function VistaPrevia({
  fichero,
  descargar,
}: {
  fichero: DatosFichero;
  descargar: () => Promise<Blob>;
}) {
  const [url, setUrl] = useState<string | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: se carga una vez por fichero, no por cada `descargar` que crea quien la pinta
  useEffect(() => {
    let vigente = true;
    let creada: string | null = null;
    descargar().then(
      (contenido) => {
        if (!vigente) return;
        creada = URL.createObjectURL(contenido);
        setUrl(creada);
      },
      () => setUrl(null),
    );
    return () => {
      vigente = false;
      if (creada !== null) URL.revokeObjectURL(creada);
    };
  }, [fichero.id]);

  if (url === null) return <span className="loading loading-spinner" />;
  return <img src={url} alt={fichero.nombre} className="max-h-48 rounded" />;
}

/** Un fichero: su vista previa si es una imagen, su nombre (que lo descarga), y quitarlo. */
function Fichero({
  fichero,
  descargar,
  quitar,
  alFallar,
}: {
  fichero: DatosFichero;
  descargar: () => Promise<Blob>;
  quitar?: () => Promise<void>;
  alFallar: (error: unknown) => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2">
      {esImagen(fichero) && <VistaPrevia fichero={fichero} descargar={descargar} />}
      <button
        type="button"
        className="link"
        onClick={() =>
          descargar().then((contenido) => guardar(contenido, fichero.nombre), alFallar)
        }
      >
        {fichero.nombre}
      </button>
      <span className="text-sm opacity-70">{tamanoLegible(fichero.tamano)}</span>
      {quitar !== undefined && (
        <button type="button" className="btn btn-sm" onClick={() => quitar().catch(alFallar)}>
          Quitar
        </button>
      )}
    </div>
  );
}

/** El input que sube el fichero que se elige, en cuanto se elige. */
function Subir({
  etiqueta,
  subir,
  alFallar,
}: {
  etiqueta: string;
  subir: (archivo: File) => Promise<void>;
  alFallar: (error: unknown) => void;
}) {
  const [subiendo, setSubiendo] = useState(false);
  return (
    <input
      type="file"
      className="file-input file-input-sm"
      aria-label={`Subir ${etiqueta}`}
      disabled={subiendo}
      onChange={async (evento) => {
        const entrada = evento.currentTarget;
        const archivo = entrada.files?.[0];
        entrada.value = "";
        if (archivo === undefined) return;
        setSubiendo(true);
        try {
          await subir(archivo);
        } catch (error) {
          alFallar(error);
        } finally {
          setSubiendo(false);
        }
      }}
    />
  );
}

/**
 * Un campo `fichero` en el detalle (ADR-0034 de Puerto): el fichero, o «—», y, con `subir` y
 * `quitar` (quien puede editar), cambiarlo. `mensaje` dice lo que significa un error de la API.
 */
export function CampoFichero({
  etiqueta,
  fichero,
  descargar,
  subir,
  quitar,
  mensaje,
}: {
  etiqueta: string;
  fichero: DatosFichero | null | undefined;
  descargar: () => Promise<Blob>;
  subir?: (archivo: File) => Promise<void>;
  quitar?: () => Promise<void>;
  mensaje?: (error: unknown) => string;
}) {
  const [fallo, setFallo] = useState<unknown>(null);
  const alFallar = (error: unknown) => setFallo(() => error);
  return (
    <div className="space-y-2">
      <h2 className="font-semibold">{etiqueta}</h2>
      {fallo !== null && <AlertaError error={fallo} mensaje={mensaje?.(fallo)} />}
      {fichero == null ? (
        <p>—</p>
      ) : (
        <Fichero fichero={fichero} descargar={descargar} quitar={quitar} alFallar={alFallar} />
      )}
      {subir !== undefined && <Subir etiqueta={etiqueta} subir={subir} alFallar={alFallar} />}
    </div>
  );
}

/** Un campo `vec:fichero` en el detalle: sus ficheros, uno a uno, y añadir y quitar. */
export function CampoFicheros({
  etiqueta,
  ficheros,
  descargar,
  subir,
  quitar,
  mensaje,
}: {
  etiqueta: string;
  ficheros: DatosFichero[];
  descargar: (id: string) => Promise<Blob>;
  subir?: (archivo: File) => Promise<void>;
  quitar?: (id: string) => Promise<void>;
  mensaje?: (error: unknown) => string;
}) {
  const [fallo, setFallo] = useState<unknown>(null);
  const alFallar = (error: unknown) => setFallo(() => error);
  return (
    <div className="space-y-2">
      <h2 className="font-semibold">{etiqueta}</h2>
      {fallo !== null && <AlertaError error={fallo} mensaje={mensaje?.(fallo)} />}
      {ficheros.length === 0 ? (
        <p>—</p>
      ) : (
        <ul className="space-y-1">
          {ficheros.map((fichero) => (
            <li key={fichero.id}>
              <Fichero
                fichero={fichero}
                descargar={() => descargar(fichero.id)}
                quitar={quitar && (() => quitar(fichero.id))}
                alFallar={alFallar}
              />
            </li>
          ))}
        </ul>
      )}
      {subir !== undefined && <Subir etiqueta={etiqueta} subir={subir} alFallar={alFallar} />}
    </div>
  );
}
