import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, loadEnv } from "vite";

export default defineConfig(({ mode }) => {
  // El .env de la raíz del proyecto, el mismo que lee la API.
  const env = loadEnv(mode, "..", "");
  return {
    plugins: [react(), tailwindcss()],
    server: {
      port: 5173,
      // La API responde bajo /api en SERVICE_PORT (`task run`). Con el proxy, el navegador ve un
      // solo origen: sin CORS en desarrollo. Sin quitar `Origin`, la API responde 403 a cada POST si
      // Vite coge otro puerto que el de CORS_ALLOWED_ORIGINS.
      proxy: {
        "/api": {
          target: `http://localhost:${env.SERVICE_PORT || "8080"}`,
          configure: (proxy) => {
            proxy.on("proxyReq", (peticion) => peticion.removeHeader("origin"));
          },
        },
      },
    },
  };
});
