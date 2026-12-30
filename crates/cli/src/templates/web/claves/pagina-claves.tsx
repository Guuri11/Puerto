import { useState } from "react";
import { useLocation, useSearch } from "wouter";
import type { Esquemas } from "../api/cliente";
import { desenvolver, TAMANO_PAGINA } from "../api/http";
import { formatearFechaHora } from "../compartido/formularios";
import { AlertaError } from "../compartido/ui/alerta-error";
import { DialogoConfirmar } from "../compartido/ui/dialogo-confirmar";
import { busquedaPagina, desplazamientoDeUrl, Paginacion } from "../compartido/ui/paginacion";
import { SinElementos } from "../compartido/ui/sin-elementos";
import { useCarga } from "../compartido/use-carga";
import { useDependencias } from "../dependencias";

type Clave = Esquemas["DtoClave"];

/** Cómo acabó lo que hizo un asistente; sin resultado, está en marcha o se cortó a medias. */
const RESULTADOS: Record<string, string> = {
  pendiente: "Espera tu respuesta",
  hecho: "Hecho",
  error: "Falló",
  denegado: "Sin permiso",
  rechazado: "Dijiste que no",
};

/** Lo que se pega en una terminal para que Claude Code use la app con esa clave. */
function ordenConectar(token: string): string {
  return `claude mcp add --transport http {{ proyecto }} ${window.location.origin}/api/mcp --header "Authorization: Bearer ${token}"`;
}

/**
 * Las claves personales (ADR-0044 de Puerto): con una, un asistente usa la app en nombre de quien la
 * creó. Su token solo se ve al crearla.
 */
export function PaginaClaves() {
  const { api } = useDependencias();
  const claves = useCarga(() => desenvolver(api.GET("/claves")), [api]);
  const [token, setToken] = useState<string | null>(null);
  const [revocando, setRevocando] = useState<Clave | null>(null);
  const [fallo, setFallo] = useState<unknown>(null);

  async function revocar({ id }: Clave) {
    setRevocando(null);
    setFallo(null);
    try {
      await desenvolver(api.DELETE("/claves/{id}", { params: { path: { id } } }));
      claves.refrescar();
    } catch (error) {
      setFallo(error);
    }
  }

  return (
    <section className="mx-auto max-w-3xl space-y-6">
      <div className="space-y-2">
        <h1 className="text-3xl font-bold">Claves personales</h1>
        <p>Con una clave, un asistente como Claude Code usa la app en tu nombre.</p>
      </div>
      <FormularioClave
        alCrear={(nuevo) => {
          setToken(nuevo);
          claves.refrescar();
        }}
      />
      {token !== null && <ClaveCreada token={token} />}
      {fallo !== null && <AlertaError error={fallo} />}
      {claves.estado === "cargando" && <span className="loading loading-spinner" />}
      {claves.estado === "error" && <AlertaError error={claves.error} />}
      {claves.estado === "listo" && claves.datos.length === 0 && (
        <SinElementos mensaje="No tienes claves." />
      )}
      {claves.estado === "listo" && claves.datos.length > 0 && (
        <ul className="list rounded-box bg-base-100">
          {claves.datos.map((clave) => (
            <li key={clave.id} className="list-row">
              <div className="list-col-grow">
                <span className="font-semibold">{clave.nombre}</span>
                <div className="text-xs opacity-60">
                  {clave.puedeCambiar ? "Lee y hace cambios" : "Solo lee"} · {caducidad(clave)} ·{" "}
                  {clave.usadaEn ? `Usada el ${formatearFechaHora(clave.usadaEn)}` : "Sin usar"}
                </div>
              </div>
              <button
                type="button"
                className="btn btn-ghost btn-sm"
                aria-label={`Revocar «${clave.nombre}»`}
                onClick={() => setRevocando(clave)}
              >
                Revocar
              </button>
            </li>
          ))}
        </ul>
      )}
      <LoQueHanHecho />
      <DialogoConfirmar
        abierto={revocando !== null}
        mensaje={`¿Revocar «${revocando?.nombre ?? ""}»? Quien la use dejará de poder entrar.`}
        textoConfirmar="Revocar"
        alConfirmar={() => {
          if (revocando !== null) void revocar(revocando);
        }}
        alCancelar={() => setRevocando(null)}
      />
    </section>
  );
}

function caducidad({ expiraEn }: Clave): string {
  const caducada = new Date(expiraEn) < new Date();
  return `${caducada ? "Caducó" : "Caduca"} el ${formatearFechaHora(expiraEn)}`;
}

function FormularioClave({ alCrear }: { alCrear: (token: string) => void }) {
  const { api } = useDependencias();
  const [nombre, setNombre] = useState("");
  const [puedeCambiar, setPuedeCambiar] = useState(false);
  const [dias, setDias] = useState("90");
  const [enviando, setEnviando] = useState(false);
  const [fallo, setFallo] = useState<unknown>(null);

  async function crear() {
    setEnviando(true);
    setFallo(null);
    try {
      const body = { nombre, puedeCambiar, dias: Number(dias) };
      const creada = await desenvolver(api.POST("/claves", { body }));
      setNombre("");
      setPuedeCambiar(false);
      alCrear(creada.token);
    } catch (error) {
      setFallo(error);
    } finally {
      setEnviando(false);
    }
  }

  return (
    <form
      className="card bg-base-100 shadow-sm"
      onSubmit={(event) => {
        event.preventDefault();
        void crear();
      }}
    >
      <div className="card-body gap-2">
        <h2 className="card-title">Nueva clave</h2>
        {fallo !== null && <AlertaError error={fallo} />}
        <label className="fieldset">
          <span className="fieldset-legend">Nombre</span>
          <input
            className="input w-full"
            type="text"
            placeholder="Claude Code en el portátil"
            required
            value={nombre}
            onChange={(event) => setNombre(event.target.value)}
          />
        </label>
        <label className="fieldset">
          <span className="fieldset-legend">Caduca en</span>
          <select
            className="select w-full"
            value={dias}
            onChange={(event) => setDias(event.target.value)}
          >
            <option value="30">30 días</option>
            <option value="90">90 días</option>
            <option value="365">365 días</option>
          </select>
        </label>
        <label className="label">
          <input
            className="checkbox"
            type="checkbox"
            checked={puedeCambiar}
            onChange={(event) => setPuedeCambiar(event.target.checked)}
          />
          Puede hacer cambios
        </label>
        <div className="card-actions justify-end">
          <button type="submit" className="btn btn-primary" disabled={enviando}>
            Crear clave
          </button>
        </div>
      </div>
    </form>
  );
}

/** El token recién creado: al salir de la página no se vuelve a ver. */
function ClaveCreada({ token }: { token: string }) {
  return (
    <div role="status" className="alert alert-success block space-y-2">
      <p className="font-semibold">Clave creada. Cópiala ahora: no se vuelve a enseñar.</p>
      <label className="fieldset">
        <span className="fieldset-legend">Para usarla en Claude Code</span>
        <textarea
          className="textarea w-full font-mono text-xs"
          rows={3}
          readOnly
          value={ordenConectar(token)}
          onFocus={(event) => event.target.select()}
        />
      </label>
    </div>
  );
}

/** Lo que se ha hecho con sus claves, lo más reciente primero: solo lo que cambia algo. */
function LoQueHanHecho() {
  const { api } = useDependencias();
  const [ubicacion, navegar] = useLocation();
  const desplazamiento = desplazamientoDeUrl(useSearch(), TAMANO_PAGINA);
  const consulta = { limite: TAMANO_PAGINA, desplazamiento };
  const usos = useCarga(
    () => desenvolver(api.GET("/claves/usos", { params: { query: consulta } })),
    [api, desplazamiento],
  );

  return (
    <div className="space-y-4">
      <div>
        <h2 className="text-xl font-semibold">Lo que han hecho</h2>
        <p className="text-sm opacity-60">Los cambios de los últimos 30 días.</p>
      </div>
      {usos.estado === "cargando" && <span className="loading loading-spinner" />}
      {usos.estado === "error" && <AlertaError error={usos.error} />}
      {usos.estado === "listo" && usos.datos.elementos.length === 0 && (
        <SinElementos mensaje="Nada todavía." />
      )}
      {usos.estado === "listo" && usos.datos.elementos.length > 0 && (
        <ul className="list rounded-box bg-base-100">
          {usos.datos.elementos.map((uso) => (
            <li key={uso.id} className="list-row">
              <div className="list-col-grow">
                <span className="font-semibold">{uso.herramienta}</span>
                <code className="block break-all text-xs">{JSON.stringify(uso.argumentos)}</code>
                <div className="text-xs opacity-60">
                  {uso.nombreClave} · {formatearFechaHora(uso.empezadoEn)}
                </div>
              </div>
              <span className="badge badge-sm">
                {RESULTADOS[uso.resultado ?? ""] ?? "Sin terminar"}
              </span>
            </li>
          ))}
        </ul>
      )}
      {usos.estado === "listo" && (
        <Paginacion
          total={usos.datos.total}
          limite={TAMANO_PAGINA}
          desplazamiento={desplazamiento}
          alCambiarDesplazamiento={(siguiente) =>
            navegar(ubicacion + busquedaPagina(siguiente, TAMANO_PAGINA))
          }
        />
      )}
    </div>
  );
}
