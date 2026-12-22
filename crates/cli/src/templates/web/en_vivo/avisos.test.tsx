import { describe, expect, test } from "bun:test";
import { act, render, screen, waitForElementToBeRemoved } from "@testing-library/react";
import type { AvisoEnVivo, FuenteEnVivo } from "../../api/en-vivo";
import { ProveedorDependencias } from "../../dependencias";
import type { Dependencias } from "../../generado/dependencias";
import { Avisos } from "./avisos";

/** `<Avisos>` sobre una fuente en vivo que el test hace avisar. */
function pintarAvisos(duracionMs = 5_000) {
  const oyentes = new Set<(aviso: AvisoEnVivo) => void>();
  const enVivo: FuenteEnVivo = {
    suscribir(oyente) {
      oyentes.add(oyente);
      return () => {
        oyentes.delete(oyente);
      };
    },
  };
  const dependencias: Partial<Dependencias> = { enVivo };
  render(
    <ProveedorDependencias valor={dependencias as Dependencias}>
      <Avisos duracionMs={duracionMs} />
    </ProveedorDependencias>,
  );
  return (aviso: AvisoEnVivo) =>
    act(() => {
      for (const oyente of oyentes) oyente(aviso);
    });
}

describe("Avisos", () => {
  test("debería enseñar el mensaje de un aviso", () => {
    // Preparar
    const avisar = pintarAvisos();

    // Actuar
    avisar({ tipo: "exportacion_lista", mensaje: "Tu exportación está lista" });

    // Comprobar
    expect(screen.getByRole("status").textContent).toBe("Tu exportación está lista");
  });

  test("debería quitar el aviso cuando pasa su tiempo", async () => {
    // Preparar
    const avisar = pintarAvisos(10);

    // Actuar
    avisar({ tipo: "exportacion_lista", mensaje: "Tu exportación está lista" });

    // Comprobar
    await waitForElementToBeRemoved(() => screen.queryByRole("status"));
  });

  test("no debería enseñar un aviso sin mensaje", () => {
    // Preparar
    const avisar = pintarAvisos();

    // Actuar
    avisar({ tipo: "producto_actualizado", agregado: "producto", id: "p1" });

    // Comprobar
    expect(screen.queryByRole("status")).toBeNull();
  });
});
