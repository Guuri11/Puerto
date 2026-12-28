# Las herramientas del proyecto: `devenv shell` las pone en el PATH (o direnv, al entrar en el
# directorio, tras un `direnv allow`). Las tareas que las usan están en Taskfile.yml: `task` las
# lista. Las bases de datos y los demás servicios siguen en docker-compose.yml.
{ pkgs, lib, ... }:

{
  # La toolchain de rust-toolchain.toml, con sus componentes: la versión se fija en un solo sitio.
  languages.rust = {
    enable = true;
    toolchainFile = ./rust-toolchain.toml;
  };

  packages = with pkgs; [
    go-task
    cargo-nextest
    cargo-audit
    # <!-- web -->
    bun
    # <!-- /web -->
  ] ++ lib.optionals stdenv.isDarwin [
    libiconv # el enlazado de Rust en macOS
  ];

  # Los hooks de git del proyecto (.githooks/), si no tienes ya los tuyos: un clon no los trae puestos.
  enterShell = ''
    git config core.hooksPath >/dev/null 2>&1 || git config core.hooksPath .githooks 2>/dev/null || true
  '';
}
