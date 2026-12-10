# Flujo de trabajo Git

Este proyecto sigue **Git Flow** con *Conventional Commits* + **gitmoji** y releases automáticas.

## Ramas

| Rama | Propósito |
|---|---|
| `main` | estable / producción (cada commit es una release etiquetada) |
| `development` | integración; destino por defecto de las features |
| `feature/<nombre>` | una funcionalidad, desde `development` |
| `hotfix/<nombre>` | arreglo urgente, desde `main` → vuelve a `main` y a `development` |

**Nunca** se hace commit directo a `main` ni `development`: todo entra por *Pull Request*.

## Formato de commit

```
<emoji> <tipo>(<scope>): <mensaje en imperativo>
```

| tipo | emoji | efecto |
|---|---|---|
| `feat` | ✨ | nueva funcionalidad (minor) |
| `fix` | 🐛 | corrección (patch) |
| `hotfix` | 🚑️ | corrección urgente (patch) |
| `docs` | 📝 | documentación |
| `refactor` | ♻️ | reestructuración sin cambio de comportamiento |
| `perf` | ⚡ | mejora de rendimiento |
| `style` | 💄 | formato/estilo |
| `test` | ✅ | tests |
| `ci` | 👷 | integración continua |
| `chore` | 🔧 | tareas de mantenimiento |
| `revert` | ⏪️ | reversión |
| `deps` | ⬆️ | dependencias |
| *breaking* | 💥 | cambio incompatible (major) |

Ejemplos:

```
✨ feat(daemon): desacoplar la config del directorio del plugin
🐛 fix(widget): revertir play optimista si el daemon no responde
📝 docs: actualizar el README de instalación
```

## Flujo diario

```bash
git checkout development && git pull origin development
git checkout -b feature/mi-funcionalidad
# ... commits con gitmoji ...
git push -u origin feature/mi-funcionalidad
gh pr create --base development --fill
```

## Hotfix

```bash
git checkout main && git pull origin main
git checkout -b hotfix/critical-fix
# ... fix ...
gh pr create --base main --fill
# tras el merge a main, sincronizar development:
git checkout development && git merge --no-ff main && git push
```

## Releases

1. Actualiza `CHANGELOG.md` (o deja que lo genere CI con `git-cliff`).
2. Crea y empuja el tag:

```bash
git checkout main
git tag -a v0.1.0 -m "dankSubsonic v0.1.0"
git push origin v0.1.0
```

3. El workflow `.github/workflows/release.yml` compila el binario (x86_64), genera el changelog
   con `cliff.toml` y publica la release con el asset `dank-subsonic-daemon-x86_64-unknown-linux-gnu`.

`install.sh --download` descarga ese asset desde la última release.

## CI

`.github/workflows/ci.yml` se ejecuta en `push`/`pull_request` a `main` y `development`:

- **Rust**: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` (bajo `dbus-run-session`).
- **QML**: `qmllint` (informativo) y `qmltestrunner` de `PlaybackOptimism`.
