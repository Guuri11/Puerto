import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';

/**
 * Lo que tiene que cumplir toda página del sitio. Cada página nueva se añade a `PAGINAS`: si
 * no está aquí, nadie comprueba que siga viva.
 *
 * El `h1` es el fragmento que **tiene que** decir. Si alguien cambia un titular y esto se cae,
 * esa es la conversación que el test existe para provocar.
 */

const DOMINIO = 'https://puerto-rs.vercel.app';

const PAGINAS = [
  { ruta: '/', h1: 'Genera. Ordena. Zarpa.' },
  { ruta: '/docs/', h1: 'Qué es Puerto' },
  { ruta: '/docs/start/installation/', h1: 'Instalación' },
  { ruta: '/docs/start/quick-start/', h1: 'Inicio rápido' },
  { ruta: '/docs/start/recetas/', h1: '¿Qué quieres hacer?' },
  { ruta: '/docs/start/anatomy/', h1: 'Anatomía de un proyecto' },
  { ruta: '/docs/start/architecture/', h1: 'La arquitectura' },
  { ruta: '/docs/guides/entities/', h1: 'Entidades y campos' },
  { ruta: '/docs/guides/value-objects/', h1: 'Objetos valor' },
  { ruta: '/docs/guides/use-cases/', h1: 'Casos de uso' },
  { ruta: '/docs/guides/database/', h1: 'Base de datos y migraciones' },
  { ruta: '/docs/guides/events/', h1: 'Eventos de dominio' },
  { ruta: '/docs/guides/mail/', h1: 'Correo' },
  { ruta: '/docs/guides/scheduled-tasks/', h1: 'Tareas programadas' },
  { ruta: '/docs/guides/auth/', h1: 'Autenticación' },
  { ruta: '/docs/guides/live/', h1: 'En vivo y notificaciones' },
  { ruta: '/docs/guides/tools/', h1: 'Herramientas para un asistente' },
  { ruta: '/docs/guides/web/', h1: 'El frontend web' },
  { ruta: '/docs/guides/layer-by-layer/', h1: 'Capa a capa' },
  { ruta: '/docs/guides/testing/', h1: 'Tests' },
  { ruta: '/docs/guides/agents/', h1: 'Trabajar con agentes' },
  { ruta: '/docs/guides/configuration/', h1: 'Configuración y arranque' },
  { ruta: '/docs/guides/upgrading/', h1: 'Actualizar un proyecto' },
  { ruta: '/docs/upgrading/0-35/', h1: 'Pasar a la 0.35' },
  { ruta: '/docs/reference/cli/', h1: 'CLI' },
  { ruta: '/docs/reference/puerto-toml/', h1: 'El manifiesto puerto.toml' },
  { ruta: '/docs/reference/field-types/', h1: 'Tipos de campo' },
  { ruta: '/docs/reference/errors/', h1: 'El contrato de errores' },
  { ruta: '/docs/reference/runtime-crates/', h1: 'Crates del runtime' },
  { ruta: '/docs/reference/tareas/', h1: 'Tareas' },
  { ruta: '/docs/decisions/', h1: 'Por qué se escriben las decisiones' },
  { ruta: '/docs/decisions/adr/0018-domain-events-outbox-pluggable-transport/', h1: '0018' },
  { ruta: '/docs/changelog/', h1: 'Changelog' },
  { ruta: '/bloques/', h1: 'Cambia una pieza.' },
  { ruta: '/bloques/panel/resumen/', h1: 'panel/resumen' },
];

test.describe('Todas las páginas', () => {
  for (const { ruta, h1 } of PAGINAS) {
    test(`${ruta} responde y tiene un solo h1`, async ({ page }) => {
      const respuesta = await page.goto(ruta);
      expect(respuesta?.status()).toBe(200);
      const encabezados = page.locator('h1');
      await expect(encabezados).toHaveCount(1);
      // Starlight y la home ponen el titular en mayúsculas por CSS: se compara el texto real.
      const texto = (await encabezados.textContent())!.replace(/\s+/g, ' ').trim();
      expect(texto).toContain(h1);
    });

    test(`${ruta} no desborda en horizontal`, async ({ page }) => {
      await page.goto(ruta);
      const desborda = await page.evaluate(
        () => document.documentElement.scrollWidth > document.documentElement.clientWidth + 1,
      );
      expect(desborda).toBe(false);
    });

    test(`${ruta} tiene canonical con barra final`, async ({ page }) => {
      await page.goto(ruta);
      const canonical = await page.locator('link[rel=canonical]').getAttribute('href');
      expect(canonical).toBe(`${DOMINIO}${ruta}`);
    });
  }
});

test('el título y la descripción caben en la SERP', async ({ page }) => {
  for (const { ruta } of PAGINAS.filter((p) => !p.ruta.includes('/adr/'))) {
    await page.goto(ruta);
    const titulo = await page.title();
    const descripcion = await page.locator('meta[name=description]').getAttribute('content');
    expect(titulo.length, `título de ${ruta}: "${titulo}"`).toBeLessThanOrEqual(60);
    expect(descripcion!.length, `description de ${ruta}`).toBeGreaterThanOrEqual(110);
    expect(descripcion!.length, `description de ${ruta}`).toBeLessThanOrEqual(160);
  }
});

test('ningún enlace interno de la home ni de las docs está roto', async ({ page }) => {
  const destinos = new Set<string>();
  for (const ruta of ['/', '/docs/', '/docs/start/architecture/', '/docs/guides/events/', '/docs/guides/upgrading/', '/docs/reference/cli/']) {
    await page.goto(ruta);
    const enlaces = await page
      .locator('a[href^="/"]')
      .evaluateAll((as) => as.map((a) => a.getAttribute('href')!.split('#')[0]));
    enlaces.filter(Boolean).forEach((e) => destinos.add(e));
  }
  expect(destinos.size).toBeGreaterThan(20);
  for (const destino of destinos) {
    const respuesta = await page.request.get(destino);
    expect(respuesta.status(), `enlace roto: ${destino}`).toBe(200);
  }
});

test('cada versión con guía de migración en el changelog está en la guía y en la barra lateral', async ({ page }) => {
  // Sin esto, una release con pasos que dar sale y un proyecto que sube no se entera.
  const changelog = readFileSync(new URL('../../../CHANGELOG.md', import.meta.url), 'utf8');
  const conGuia = changelog
    .split(/^## \[/m)
    .filter((s) => /^\d/.test(s) && s.includes('\n### Migration Guide\n'))
    .map((s) => s.match(/^(\d+)\.(\d+)/)!)
    // La 0.21 rehízo la forma de los proyectos: no se sube desde antes.
    .filter(([, major, minor]) => Number(major) > 0 || Number(minor) > 21)
    .map(([, major, minor]) => `/docs/upgrading/${major}-${minor}/`);
  expect(conGuia.length).toBeGreaterThan(8);
  await page.goto('/docs/guides/upgrading/');
  for (const ruta of conGuia) {
    await expect(page.locator(`main table a[href="${ruta}"]`), ruta).toHaveCount(1);
    await expect(page.locator(`nav a[href="${ruta}"]`).first(), ruta).toBeAttached();
    const respuesta = await page.request.get(ruta);
    expect(respuesta.status(), ruta).toBe(200);
    expect(await respuesta.text(), ruta).toContain('Los pasos');
  }
});

test('una ruta que no existe responde 404 con salidas', async ({ page }) => {
  const respuesta = await page.goto('/no-such-berth/');
  expect(respuesta?.status()).toBe(404);
  await expect(page.locator('h1')).toContainText('atracado');
  await expect(page.locator('main a[href="/docs/start/quick-start/"]')).toBeVisible();
});

test('el sitemap no lista los fragmentos de la terminal', async ({ request }) => {
  const indice = await (await request.get('/sitemap-index.xml')).text();
  const mapa = indice.match(/<loc>([^<]+)<\/loc>/)![1].replace(DOMINIO, '');
  const urls = await (await request.get(mapa)).text();
  expect(urls).toContain(`${DOMINIO}/docs/guides/events/`);
  expect(urls).not.toContain('/cargo/');
});
