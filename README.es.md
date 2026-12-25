<p align="center"><img src="assets/logo.svg" alt="NovaWin" width="120"></p>

<h1 align="center">NovaWin</h1>

<p align="center"><b>Tu Windows, sin lo que sobra.</b><br>La barra de tareas, el Explorador, la búsqueda de archivos y el Administrador de tareas, rehechos en Rust.</p>

NovaWin es una adaptación de **uso libre y personal** de [WinRust](https://github.com/HuhDept/WinRust), de Lemxy y sus [colaboradores](CONTRIBUTORS.md). Conserva las licencias originales, [MIT](LICENSE-MIT) y [Apache-2.0](LICENSE-APACHE). Arranca en español (Perú) y permite elegir otros 12 idiomas.

> [!WARNING]
> NovaWin desactiva Windows Search, oculta la barra de tareas y puede dejar de usar el Explorador como shell. El ejecutable no está firmado, así que SmartScreen mostrará un aviso. Crea un punto de restauración y pruébalo primero en una máquina virtual.
>
> Si ya usas WinRust en el equipo, desinstálalo antes: los dos reemplazan las mismas partes de Windows.

## Instalar

1. Compila el instalador (abajo) o copia `NovaWin.exe` desde otro equipo.
2. Ejecútalo como administrador, marca los componentes y presiona **Instalar**.
3. Para probar la barra sin instalar nada, usa la prueba de 15 minutos de la misma ventana.

## Quitar

- **Todo:** botón **Quitar NovaWin** del instalador, o Configuración → Aplicaciones instaladas → NovaWin.
- **Todo, con tus ajustes:** `plugin-launcher rollback --yes --delete-settings`. Sin esa opción, tus ajustes se conservan para una próxima instalación.
- **Un componente:** `plugin-launcher uninstall <plugin>`.
- **Si te quedas sin barra ni escritorio:** Ctrl+Alt+Supr → Administrador de tareas → Ejecutar nueva tarea → `explorer.exe`; luego quita NovaWin.

`purge` elimina aplicaciones de Windows **de forma irreversible** y solo se ejecuta desde la línea de comandos.

## Compilar

Necesitas Windows x64 y Rust estable (1.88 o posterior) con MSVC.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1
```

El resultado es `target\release\plugin-launcher.exe`, que lleva dentro todos los programas; puedes renombrarlo a `NovaWin.exe`.

## Actualizaciones

NovaWin busca versiones en [Gorgogito/NovaWin](https://github.com/Gorgogito/NovaWin/releases) y solo acepta las firmadas con la clave de `update-key.pub`. Esa clave es todavía la del proyecto original. Para publicar tus propias versiones, genera tu par de claves con `novawin-sign keygen update-key.pub`, recompila e instala; la clave privada no debe subirse al repositorio.

La documentación completa está en [README.md](README.md) (inglés).
