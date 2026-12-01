import { Link, useLocation } from "wouter";
import { desenvolver } from "../api/http";
import { useAuth } from "../auth/auth";
import { useEnVivo } from "../compartido/en-vivo";
import { useCarga } from "../compartido/use-carga";
import { useDependencias } from "../dependencias";

/** Más de estas se leen «99+». */
const MAXIMO = 99;

/**
 * La campana de la cabecera (ADR-0037 de Puerto): lleva a la bandeja y dice cuántas notificaciones
 * son nuevas, al día con cada aviso. Sin sesión no se pinta.
 */
export function Campana() {
  const { usuario } = useAuth();
  return usuario === null ? null : <CampanaConSesion />;
}

function CampanaConSesion() {
  const { api } = useDependencias();
  const [ubicacion] = useLocation();
  const enLaBandeja = ubicacion === "/notificaciones";
  // Al salir de la bandeja se vuelve a pedir: las que se vieron allí ya no son nuevas.
  const nuevas = useCarga(() => desenvolver(api.GET("/notificaciones/nuevas")), [api, enLaBandeja]);
  useEnVivo("notificacion", nuevas.refrescar);
  const total = nuevas.estado === "listo" && !enLaBandeja ? nuevas.datos.total : 0;

  return (
    <Link
      href="/notificaciones"
      className="btn btn-ghost btn-circle"
      aria-label={total > 0 ? `Notificaciones: ${total} nuevas` : "Notificaciones"}
    >
      <div className="indicator">
        <svg
          xmlns="http://www.w3.org/2000/svg"
          viewBox="0 0 24 24"
          className="size-6"
          fill="none"
          stroke="currentColor"
          aria-hidden="true"
        >
          <path
            strokeLinecap="round"
            strokeLinejoin="round"
            strokeWidth="2"
            d="M15 17h5l-1.4-1.4a2 2 0 0 1-.6-1.4V11a6 6 0 1 0-12 0v3.2a2 2 0 0 1-.6 1.4L4 17h5m6 0a3 3 0 1 1-6 0"
          />
        </svg>
        {total > 0 && (
          <span className="badge badge-primary badge-xs indicator-item">
            {total > MAXIMO ? `${MAXIMO}+` : total}
          </span>
        )}
      </div>
    </Link>
  );
}
