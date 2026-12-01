import { describe, expect, test } from "bun:test";
import { screen } from "@testing-library/react";
import { apiNotificaciones, notificacion } from "../pruebas/api-notificaciones";
import { renderizarPantalla } from "../pruebas/renderizar";
import { Campana } from "./campana";

describe("Campana", () => {
  test("debería decir cuántas notificaciones son nuevas", async () => {
    // Preparar
    const { api } = apiNotificaciones([
      notificacion(),
      notificacion(),
      notificacion({ nueva: false }),
    ]);

    // Actuar
    renderizarPantalla(<Campana />, { api });

    // Comprobar
    expect(await screen.findByRole("link", { name: "Notificaciones: 2 nuevas" })).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();
  });

  test("debería leer 99+ con más de 99 nuevas", async () => {
    // Preparar
    const { api } = apiNotificaciones(Array.from({ length: 120 }, () => notificacion()));

    // Actuar
    renderizarPantalla(<Campana />, { api });

    // Comprobar
    expect(await screen.findByText("99+")).toBeTruthy();
  });

  test("no debería pintarse sin sesión", () => {
    // Preparar
    const { api, peticiones } = apiNotificaciones([notificacion()]);

    // Actuar
    renderizarPantalla(<Campana />, { api }, "/", { usuario: null });

    // Comprobar
    expect(screen.queryByRole("link")).toBeNull();
    expect(peticiones).toEqual([]);
  });
});
