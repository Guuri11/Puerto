import { describe, expect, test } from "bun:test";
import { fireEvent, screen, waitFor, waitForElementToBeRemoved } from "@testing-library/react";
import { apiNotificaciones, notificacion } from "../pruebas/api-notificaciones";
import { renderizarPantalla } from "../pruebas/renderizar";
import { PaginaNotificaciones } from "./pagina-notificaciones";

describe("PaginaNotificaciones", () => {
  test("debería enseñar las notificaciones, con las nuevas marcadas", async () => {
    // Preparar
    const { api } = apiNotificaciones([
      notificacion({ mensaje: "Tu pedido va de camino" }),
      notificacion({ mensaje: "Tu pedido ha llegado", nueva: false }),
    ]);

    // Actuar
    renderizarPantalla(<PaginaNotificaciones />, { api }, "/notificaciones");

    // Comprobar
    expect(await screen.findByText("Tu pedido va de camino")).toBeTruthy();
    expect(screen.getByText("Tu pedido ha llegado")).toBeTruthy();
    expect(screen.getAllByText("Nueva")).toHaveLength(1);
  });

  test("debería apuntar que las vio hasta la nueva más reciente", async () => {
    // Preparar
    const { api, peticiones } = apiNotificaciones([
      notificacion({ creadaEn: "2026-12-01T12:00:00Z" }),
      notificacion({ creadaEn: "2026-12-01T10:00:00Z" }),
    ]);

    // Actuar
    renderizarPantalla(<PaginaNotificaciones />, { api }, "/notificaciones");

    // Comprobar
    await waitFor(() =>
      expect(peticiones).toContain('POST /notificaciones/vistas {"hasta":"2026-12-01T12:00:00Z"}'),
    );
  });

  test("no debería apuntar nada cuando ninguna es nueva", async () => {
    // Preparar
    const { api, peticiones } = apiNotificaciones([notificacion({ nueva: false })]);

    // Actuar
    renderizarPantalla(<PaginaNotificaciones />, { api }, "/notificaciones");

    // Comprobar
    await screen.findByText("Tu pedido va de camino");
    expect(peticiones.some((p) => p.startsWith("POST"))).toBe(false);
  });

  test("debería borrar una notificación", async () => {
    // Preparar
    const enviado = notificacion({ mensaje: "Tu pedido va de camino" });
    const { api, peticiones } = apiNotificaciones([
      enviado,
      notificacion({ mensaje: "Tu pedido ha llegado" }),
    ]);
    renderizarPantalla(<PaginaNotificaciones />, { api }, "/notificaciones");

    // Actuar
    fireEvent.click(await screen.findByLabelText("Borrar «Tu pedido va de camino»"));

    // Comprobar
    await waitForElementToBeRemoved(() => screen.queryByText("Tu pedido va de camino"));
    expect(screen.getByText("Tu pedido ha llegado")).toBeTruthy();
    expect(peticiones).toContain(`DELETE /notificaciones/${enviado.id}`);
  });

  test("debería borrar todas solo tras confirmarlo", async () => {
    // Preparar
    const { api } = apiNotificaciones([notificacion(), notificacion()]);
    renderizarPantalla(<PaginaNotificaciones />, { api }, "/notificaciones");

    // Actuar
    fireEvent.click(await screen.findByText("Borrar todas", { selector: "section > div button" }));
    fireEvent.click(screen.getByText("Borrar todas", { selector: ".modal-action button" }));

    // Comprobar
    expect(await screen.findByText("No tienes notificaciones.")).toBeTruthy();
  });
});
