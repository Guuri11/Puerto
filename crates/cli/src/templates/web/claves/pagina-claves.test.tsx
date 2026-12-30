import { describe, expect, test } from "bun:test";
import { fireEvent, screen, waitForElementToBeRemoved } from "@testing-library/react";
import { apiClaves, clave, TOKEN_CLAVE, uso } from "../pruebas/api-claves";
import { renderizarPantalla } from "../pruebas/renderizar";
import { PaginaClaves } from "./pagina-claves";

const RUTA = "/perfil/claves";

describe("PaginaClaves", () => {
  test("debería enseñar el token al crear la clave, y no al volver", async () => {
    // Preparar
    const { api, peticiones } = apiClaves();
    const { unmount } = renderizarPantalla(<PaginaClaves />, { api }, RUTA);

    // Actuar
    fireEvent.change(await screen.findByLabelText("Nombre"), { target: { value: "Portátil" } });
    fireEvent.click(screen.getByText("Crear clave", { selector: "button" }));

    // Comprobar
    const orden = await screen.findByLabelText<HTMLTextAreaElement>("Para usarla en Claude Code");
    expect(orden.value).toContain(`/api/mcp --header "Authorization: Bearer ${TOKEN_CLAVE}"`);
    expect(peticiones).toContain(
      'POST /claves {"nombre":"Portátil","puedeCambiar":false,"dias":90}',
    );
    unmount();
    renderizarPantalla(<PaginaClaves />, { api }, RUTA);
    expect(await screen.findByText("Portátil")).toBeTruthy();
    expect(screen.queryByDisplayValue(new RegExp(TOKEN_CLAVE))).toBeNull();
  });

  test("debería dejar hacer cambios solo si se marca", async () => {
    // Preparar
    const { api, peticiones } = apiClaves();
    renderizarPantalla(<PaginaClaves />, { api }, RUTA);
    const casilla = await screen.findByLabelText<HTMLInputElement>("Puede hacer cambios");
    expect(casilla.checked).toBe(false);

    // Actuar
    fireEvent.click(casilla);
    fireEvent.change(screen.getByLabelText("Nombre"), { target: { value: "Móvil" } });
    fireEvent.change(screen.getByLabelText("Caduca en"), { target: { value: "365" } });
    fireEvent.click(screen.getByText("Crear clave", { selector: "button" }));

    // Comprobar
    await screen.findByLabelText("Para usarla en Claude Code");
    expect(peticiones).toContain('POST /claves {"nombre":"Móvil","puedeCambiar":true,"dias":365}');
  });

  test("debería revocar una clave solo tras confirmarlo", async () => {
    // Preparar
    const portatil = clave({ nombre: "Portátil" });
    const { api, peticiones } = apiClaves({ claves: [portatil, clave({ nombre: "Móvil" })] });
    renderizarPantalla(<PaginaClaves />, { api }, RUTA);

    // Actuar
    fireEvent.click(await screen.findByLabelText("Revocar «Portátil»"));
    expect(peticiones.some((p) => p.startsWith("DELETE"))).toBe(false);
    fireEvent.click(screen.getByText("Revocar", { selector: ".modal-action button" }));

    // Comprobar
    await waitForElementToBeRemoved(() => screen.queryByText("Portátil"));
    expect(screen.getByText("Móvil")).toBeTruthy();
    expect(peticiones).toContain(`DELETE /claves/${portatil.id}`);
  });

  test("debería contar lo que han hecho, con sus argumentos y cómo acabó", async () => {
    // Preparar
    const { api } = apiClaves({
      usos: [
        uso({ herramienta: "completar_tarea", argumentos: { titulo: "Comprar pan" } }),
        uso({ herramienta: "borrar_lista", resultado: "rechazado" }),
        uso({ herramienta: "mover_tarea", resultado: undefined, terminadoEn: undefined }),
      ],
    });

    // Actuar
    renderizarPantalla(<PaginaClaves />, { api }, RUTA);

    // Comprobar
    const fila = (await screen.findByText("completar_tarea")).closest("li");
    expect(fila?.textContent).toContain('{"titulo":"Comprar pan"}');
    expect(fila?.textContent).toContain("Hecho");
    expect(screen.getByText("borrar_lista").closest("li")?.textContent).toContain("Dijiste que no");
    expect(screen.getByText("mover_tarea").closest("li")?.textContent).toContain("Sin terminar");
  });

  test("debería decirlo cuando no hay claves ni usos", async () => {
    // Preparar
    const { api } = apiClaves();

    // Actuar
    renderizarPantalla(<PaginaClaves />, { api }, RUTA);

    // Comprobar
    expect(await screen.findByText("No tienes claves.")).toBeTruthy();
    expect(await screen.findByText("Nada todavía.")).toBeTruthy();
  });
});
