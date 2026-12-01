import { useEffect, useState } from "react";
import { Link, useLocation, useSearch } from "wouter";
import { desenvolver, TAMANO_PAGINA } from "../api/http";
import { useEnVivo } from "../compartido/en-vivo";
import { formatearFechaHora } from "../compartido/formularios";
import { AlertaError } from "../compartido/ui/alerta-error";
import { DialogoConfirmar } from "../compartido/ui/dialogo-confirmar";
import { busquedaPagina, desplazamientoDeUrl, Paginacion } from "../compartido/ui/paginacion";
import { SinElementos } from "../compartido/ui/sin-elementos";
import { useCarga } from "../compartido/use-carga";
import { useDependencias } from "../dependencias";

/**
 * La bandeja (ADR-0037 de Puerto): las notificaciones de quien usa la app, la más reciente primero
 * y las nuevas en otro color. Al pintarlas, la API apunta hasta dónde las vio: la próxima vez ya no
 * son nuevas, pero mientras sigue aquí conservan su color.
 */
export function PaginaNotificaciones() {
  const { api } = useDependencias();
  const [ubicacion, navegar] = useLocation();
  const desplazamiento = desplazamientoDeUrl(useSearch(), TAMANO_PAGINA);
  const irA = (siguiente: number) => navegar(ubicacion + busquedaPagina(siguiente, TAMANO_PAGINA));
  const consulta = { limite: TAMANO_PAGINA, desplazamiento };
  const notificaciones = useCarga(
    () => desenvolver(api.GET("/notificaciones", { params: { query: consulta } })),
    [api, desplazamiento],
  );
  useEnVivo("notificacion", notificaciones.refrescar);
  const [fallo, setFallo] = useState<unknown>(null);
  const [confirmando, setConfirmando] = useState(false);

  // La más reciente de las nuevas que se pintan: hasta ahí las vio.
  const vistasHasta =
    notificaciones.estado === "listo"
      ? notificaciones.datos.elementos.find((n) => n.nueva)?.creadaEn
      : undefined;
  useEffect(() => {
    if (vistasHasta === undefined) return;
    // Si falla, la próxima vez seguirán siendo nuevas: no hay nada que enseñar.
    api.POST("/notificaciones/vistas", { body: { hasta: vistasHasta } }).catch(() => {});
  }, [api, vistasHasta]);

  async function borrar(llamada: () => Promise<unknown>) {
    setFallo(null);
    try {
      await llamada();
      notificaciones.refrescar();
    } catch (error) {
      setFallo(error);
    }
  }

  return (
    <section className="space-y-4">
      <div className="flex items-center justify-between">
        <h1 className="text-2xl font-bold">Notificaciones</h1>
        {notificaciones.estado === "listo" && notificaciones.datos.total > 0 && (
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={() => setConfirmando(true)}
          >
            Borrar todas
          </button>
        )}
      </div>
      {fallo !== null && <AlertaError error={fallo} />}
      {notificaciones.estado === "cargando" && <span className="loading loading-spinner" />}
      {notificaciones.estado === "error" && <AlertaError error={notificaciones.error} />}
      {notificaciones.estado === "listo" && notificaciones.datos.elementos.length === 0 && (
        <SinElementos mensaje="No tienes notificaciones." />
      )}
      {notificaciones.estado === "listo" && notificaciones.datos.elementos.length > 0 && (
        <ul className="list rounded-box bg-base-100">
          {notificaciones.datos.elementos.map((notificacion) => (
            <li
              key={notificacion.id}
              className={notificacion.nueva ? "list-row bg-primary/10" : "list-row"}
            >
              <div className="list-col-grow">
                {notificacion.enlace ? (
                  <Link href={notificacion.enlace} className="link link-hover">
                    {notificacion.mensaje}
                  </Link>
                ) : (
                  notificacion.mensaje
                )}
                <div className="text-xs opacity-60">
                  {formatearFechaHora(notificacion.creadaEn)}
                </div>
              </div>
              {notificacion.nueva && <span className="badge badge-primary badge-sm">Nueva</span>}
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={`Borrar «${notificacion.mensaje}»`}
                onClick={() =>
                  void borrar(() =>
                    desenvolver(
                      api.DELETE("/notificaciones/{id}", {
                        params: { path: { id: notificacion.id } },
                      }),
                    ),
                  )
                }
              >
                Borrar
              </button>
            </li>
          ))}
        </ul>
      )}
      {notificaciones.estado === "listo" && (
        <Paginacion
          total={notificaciones.datos.total}
          limite={TAMANO_PAGINA}
          desplazamiento={desplazamiento}
          alCambiarDesplazamiento={irA}
        />
      )}
      <DialogoConfirmar
        abierto={confirmando}
        mensaje="¿Borrar todas las notificaciones?"
        textoConfirmar="Borrar todas"
        alConfirmar={() => {
          setConfirmando(false);
          void borrar(() => desenvolver(api.DELETE("/notificaciones")));
        }}
        alCancelar={() => setConfirmando(false)}
      />
    </section>
  );
}
