//! Cómo se construye cada caso de uso de `saludo`. Es tuyo: lo escribe una vez `puerto generar
//! bootstrap` (y los comandos que lo llaman), que después solo añade al final la función de un caso
//! de uso nuevo; nunca reescribe las que hay.
//!
//! `cableado::saludo::construir` llama a una función por caso de uso con las `Dependencias` que
//! Puerto sabe construir. Para darle a un caso de uso algo más (otro puerto, un reloj…): un campo
//! en su `Impl`, su adaptador en `infra_saludo`, aquí la línea que lo construye y, en
//! sus tests, la de su `caso_de_uso`.

use std::sync::Arc;

use aplicacion_saludo as aplicacion;

use super::Dependencias;

pub fn obtener_saludo(dependencias: &Dependencias) -> Arc<dyn aplicacion::obtener_saludo::ObtenerSaludo> {
    Arc::new(aplicacion::obtener_saludo::ObtenerSaludoImpl {
        repositorio: Arc::clone(&dependencias.repositorio),
    })
}
