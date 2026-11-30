/**
 * Las opciones de openapi-fetch que suben `archivo` tal cual a la ruta de un fichero
 * (`/<plural>/{id}/<campo>`, ADR-0034 de Puerto): su nombre en `?nombre=`, su tipo en
 * `Content-Type`.
 */
export function subida(id: string, archivo: File) {
  return {
    params: { path: { id }, query: { nombre: archivo.name } },
    // openapi-typescript escribe un cuerpo binario como `string`: va el fichero, sin serializar.
    body: archivo as unknown as string,
    bodySerializer: (cuerpo: string) => cuerpo,
    headers: { "Content-Type": archivo.type || "application/octet-stream" },
  };
}
