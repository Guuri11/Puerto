import { describe, expect, test } from "bun:test";
import { subida } from "./ficheros";

describe("subida", () => {
  test("debería mandar el fichero tal cual, con su nombre y su tipo", () => {
    // Preparar
    const archivo = new File(["png"], "foto.png", { type: "image/png" });

    // Actuar
    const opciones = subida("d1", archivo);

    // Comprobar
    expect(opciones.params).toEqual({ path: { id: "d1" }, query: { nombre: "foto.png" } });
    expect(opciones.bodySerializer(opciones.body)).toBe(archivo as unknown as string);
    expect(opciones.headers["Content-Type"]).toBe("image/png");
  });

  test("debería mandar un fichero sin tipo como octet-stream", () => {
    // Actuar
    const opciones = subida("d1", new File(["x"], "datos"));

    // Comprobar
    expect(opciones.headers["Content-Type"]).toBe("application/octet-stream");
  });
});
