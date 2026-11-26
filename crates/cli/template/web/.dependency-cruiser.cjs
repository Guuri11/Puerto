// El frontend es la capa de presentación (ADR-0025 de Puerto): los contenedores llaman a la API y
// las vistas reciben props. `bun run lint:arch` falla con cualquier import que lo rompa.
module.exports = {
  forbidden: [
    {
      name: "vistas-solo-props",
      comment:
        "Una vista pinta lo que le da su contenedor: ni el cliente de la API, ni las dependencias, ni hooks de datos (los tipos y generado/textos.ts sí).",
      severity: "error",
      from: { path: "^src/contextos/[^/]+/vistas/" },
      to: {
        // generado/textos.ts sí (28.4): son constantes, lo que se lee de cada variante.
        path: "^src/(api/|dependencias\\.tsx$|generado/(?!textos\\.ts$)|compartido/use-carga\\.ts$)",
        dependencyTypesNot: ["type-only"],
      },
    },
    {
      name: "solo-generado-construye-el-cliente",
      comment:
        "Las pantallas llegan a la API con useDependencias(), así un test les da un falso: solo generado/dependencias.ts y pruebas/ la construyen.",
      severity: "error",
      from: {
        path: "^src/",
        pathNot: ["^src/generado/dependencias\\.ts$", "^src/pruebas/"],
      },
      to: { path: "^src/api/cliente\\.ts$", dependencyTypesNot: ["type-only"] },
    },
    {
      name: "solo-los-tests-importan-pruebas",
      comment: "Los falsos y las madres son de los tests; la app nunca los lleva.",
      severity: "error",
      from: { path: "^src/", pathNot: ["^src/pruebas/", "\\.test\\.tsx?$"] },
      to: { path: "^src/pruebas/" },
    },
    {
      name: "sin-ciclos",
      severity: "error",
      from: {},
      to: { circular: true },
    },
  ],
  options: {
    doNotFollow: { path: "node_modules" },
    tsPreCompilationDeps: true,
    tsConfig: { fileName: "tsconfig.json" },
  },
};
