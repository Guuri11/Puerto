import { describe, expect, test } from "bun:test";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import type { AvisoEnVivo, FuenteEnVivo } from "../api/en-vivo";
import { ProveedorDependencias } from "../dependencias";
import type { Dependencias } from "../generado/dependencias";
import { useEnVivo } from "./en-vivo";

/** `useEnVivo(agregado, …, id)` sobre una fuente que el test hace avisar; cuenta las recargas. */
function escuchar(agregado: string, id?: string, conFuente = true) {
  const oyentes = new Set<(aviso: AvisoEnVivo) => void>();
  const enVivo: FuenteEnVivo = {
    suscribir(oyente) {
      oyentes.add(oyente);
      return () => {
        oyentes.delete(oyente);
      };
    },
  };
  const dependencias: Partial<Dependencias> = conFuente ? { enVivo } : {};
  const envoltorio = ({ children }: { children: ReactNode }) => (
    <ProveedorDependencias valor={dependencias as Dependencias}>{children}</ProveedorDependencias>
  );
  let recargas = 0;
  const recargar = () => {
    recargas++;
  };
  renderHook(() => useEnVivo(agregado, recargar, id), { wrapper: envoltorio });
  const avisar = (aviso: AvisoEnVivo) =>
    act(() => {
      for (const oyente of oyentes) oyente(aviso);
    });
  return { avisar, recargas: () => recargas };
}

const actualizado = (id: string): AvisoEnVivo => ({
  tipo: "producto_actualizado",
  agregado: "producto",
  id,
});

describe("useEnVivo", () => {
  test("debería recargar con un aviso de su agregado", () => {
    // Preparar
    const { avisar, recargas } = escuchar("producto");

    // Actuar
    avisar(actualizado("p1"));

    // Comprobar
    expect(recargas()).toBe(1);
  });

  test("no debería recargar con el aviso de otro agregado", () => {
    // Preparar
    const { avisar, recargas } = escuchar("cliente");

    // Actuar
    avisar(actualizado("p1"));

    // Comprobar
    expect(recargas()).toBe(0);
  });

  test("debería recargar solo con los avisos de su id cuando tiene uno", () => {
    // Preparar
    const { avisar, recargas } = escuchar("producto", "p1");

    // Actuar
    avisar(actualizado("p2"));
    avisar(actualizado("p1"));

    // Comprobar
    expect(recargas()).toBe(1);
  });

  test("debería recargar cuando la conexión en vivo vuelve", () => {
    // Preparar
    const { avisar, recargas } = escuchar("producto", "p1");

    // Actuar
    avisar({ tipo: "reconectado" });

    // Comprobar
    expect(recargas()).toBe(1);
  });

  test("no debería hacer nada sin fuente en vivo", () => {
    // Actuar
    const { recargas } = escuchar("producto", undefined, false);

    // Comprobar
    expect(recargas()).toBe(0);
  });
});
